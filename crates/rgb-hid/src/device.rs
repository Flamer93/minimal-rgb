use core::ffi::c_void;
use core::mem::zeroed;
use core::ptr::{null, null_mut};
use rgb_core::{DriverError, HidTransport};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{HidD_GetFeature, HidD_SetFeature};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ACCESS_DENIED, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE,
    HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

/// Safe RAII Win32 HID transport.
/// Opens a short-lived handle only when constructed and always closes it on Drop.
pub struct WinHidDevice {
    path_wide: Vec<u16>,
    sync_handle: Option<HANDLE>,
    overlapped_handle: Option<HANDLE>,
}

impl WinHidDevice {
    pub fn open(device_path: &str) -> Result<Self, DriverError> {
        let mut path_wide: Vec<u16> = device_path.encode_utf16().collect();
        path_wide.push(0);

        let sync_handle = open_handle(&path_wide, 0)?;
        Ok(Self {
            path_wide,
            sync_handle: Some(sync_handle),
            overlapped_handle: None,
        })
    }

    /// Read-only open suitable only for metadata or GetFeature queries.
    pub fn open_read_only(device_path: &str) -> Result<Self, DriverError> {
        let mut path_wide: Vec<u16> = device_path.encode_utf16().collect();
        path_wide.push(0);

        let handle = unsafe {
            CreateFileW(
                path_wide.as_ptr(),
                GENERIC_READ,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                0,
                null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            return Err(last_win32_error("CreateFileW(read-only)"));
        }
        Ok(Self {
            path_wide,
            sync_handle: Some(handle),
            overlapped_handle: None,
        })
    }

    fn ensure_overlapped(&mut self) -> Result<HANDLE, DriverError> {
        if let Some(h) = self.overlapped_handle {
            return Ok(h);
        }
        let h = open_handle(&self.path_wide, FILE_FLAG_OVERLAPPED)?;
        self.overlapped_handle = Some(h);
        Ok(h)
    }

    fn sync_handle(&self) -> Result<HANDLE, DriverError> {
        self.sync_handle
            .ok_or_else(|| DriverError::Io("HID handle already closed".into()))
    }
}

impl Drop for WinHidDevice {
    fn drop(&mut self) {
        unsafe {
            if let Some(h) = self.sync_handle.take() {
                CloseHandle(h);
            }
            if let Some(h) = self.overlapped_handle.take() {
                CloseHandle(h);
            }
        }
    }
}

impl HidTransport for WinHidDevice {
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize, DriverError> {
        if buf.is_empty() {
            return Err(DriverError::Protocol("empty feature report buffer".into()));
        }
        let h = self.sync_handle()?;
        let ok = unsafe { HidD_GetFeature(h, buf.as_mut_ptr() as *mut c_void, buf.len() as u32) };
        if ok == 0 {
            return Err(last_win32_error("HidD_GetFeature"));
        }
        Ok(buf.len())
    }

    fn set_feature(&mut self, data: &[u8]) -> Result<(), DriverError> {
        if data.is_empty() {
            return Err(DriverError::Protocol("empty feature report".into()));
        }
        let h = self.sync_handle()?;
        let ok = unsafe { HidD_SetFeature(h, data.as_ptr() as *const c_void, data.len() as u32) };
        if ok == 0 {
            return Err(last_win32_error("HidD_SetFeature"));
        }
        Ok(())
    }

    fn write_output(&mut self, data: &[u8]) -> Result<usize, DriverError> {
        if data.is_empty() {
            return Err(DriverError::Protocol("empty output report".into()));
        }
        let h = self.ensure_overlapped()?;
        overlapped_write(h, data, 250)
    }

    fn read_input(&mut self, buf: &mut [u8], timeout_ms: u32) -> Result<usize, DriverError> {
        if buf.is_empty() {
            return Err(DriverError::Protocol("empty input report buffer".into()));
        }
        let h = self.ensure_overlapped()?;
        overlapped_read(h, buf, timeout_ms)
    }
}

fn open_handle(path_wide: &[u16], flags: u32) -> Result<HANDLE, DriverError> {
    let h = unsafe {
        CreateFileW(
            path_wide.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            flags,
            null_mut(),
        )
    };
    if h == INVALID_HANDLE_VALUE || h.is_null() {
        return Err(last_win32_error("CreateFileW"));
    }
    Ok(h)
}

fn overlapped_write(handle: HANDLE, data: &[u8], timeout_ms: u32) -> Result<usize, DriverError> {
    unsafe {
        let event = CreateEventW(null(), 1, 0, null());
        if event.is_null() {
            return Err(last_win32_error("CreateEventW"));
        }
        let mut ov: OVERLAPPED = zeroed();
        ov.hEvent = event;

        let mut written: u32 = 0;
        let ok = WriteFile(
            handle,
            data.as_ptr(),
            data.len() as u32,
            &mut written,
            &mut ov,
        );
        if ok != 0 {
            CloseHandle(event);
            return Ok(written as usize);
        }
        let err = GetLastError();
        if err != ERROR_IO_PENDING {
            CloseHandle(event);
            return Err(win32_code_to_error("WriteFile", err));
        }
        let wait = WaitForSingleObject(event, timeout_ms);
        if wait != WAIT_OBJECT_0 {
            CancelIoEx(handle, &ov);
            CloseHandle(event);
            return Err(DriverError::Io(format!(
                "WriteFile timed out after {timeout_ms} ms"
            )));
        }
        let res = GetOverlappedResult(handle, &ov, &mut written, 0);
        CloseHandle(event);
        if res == 0 {
            return Err(last_win32_error("GetOverlappedResult(WriteFile)"));
        }
        Ok(written as usize)
    }
}

fn overlapped_read(handle: HANDLE, buf: &mut [u8], timeout_ms: u32) -> Result<usize, DriverError> {
    unsafe {
        let event = CreateEventW(null(), 1, 0, null());
        if event.is_null() {
            return Err(last_win32_error("CreateEventW"));
        }
        let mut ov: OVERLAPPED = zeroed();
        ov.hEvent = event;

        let mut read_bytes: u32 = 0;
        let ok = ReadFile(
            handle,
            buf.as_mut_ptr(),
            buf.len() as u32,
            &mut read_bytes,
            &mut ov,
        );
        if ok != 0 {
            CloseHandle(event);
            return Ok(read_bytes as usize);
        }
        let err = GetLastError();
        if err != ERROR_IO_PENDING {
            CloseHandle(event);
            return Err(win32_code_to_error("ReadFile", err));
        }
        let wait = WaitForSingleObject(event, timeout_ms);
        if wait != WAIT_OBJECT_0 {
            CancelIoEx(handle, &ov);
            CloseHandle(event);
            return Err(DriverError::Io(format!(
                "ReadFile timed out after {timeout_ms} ms"
            )));
        }
        let res = GetOverlappedResult(handle, &ov, &mut read_bytes, 0);
        CloseHandle(event);
        if res == 0 {
            return Err(last_win32_error("GetOverlappedResult(ReadFile)"));
        }
        Ok(read_bytes as usize)
    }
}

fn last_win32_error(op: &str) -> DriverError {
    let code = unsafe { GetLastError() };
    win32_code_to_error(op, code)
}

fn win32_code_to_error(op: &str, code: u32) -> DriverError {
    if code == ERROR_ACCESS_DENIED {
        DriverError::AccessDenied(format!("{op} failed with ERROR_ACCESS_DENIED (5)"))
    } else {
        DriverError::Io(format!("{op} failed with Win32 error {code}"))
    }
}
