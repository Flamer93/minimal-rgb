use core::ptr::null;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows_sys::Win32::System::Threading::CreateMutexW;

/// Lightweight named mutex to prevent concurrent HID writes from overlapping instances.
pub struct InstanceGuard {
    handle: HANDLE,
    pub already_running: bool,
}

impl InstanceGuard {
    pub fn acquire(name: &str) -> Option<Self> {
        let wname: Vec<u16> = name.encode_utf16().chain(core::iter::once(0)).collect();
        let handle = unsafe { CreateMutexW(null(), 0, wname.as_ptr()) };
        if handle.is_null() {
            return None;
        }
        let already_running = unsafe { GetLastError() == ERROR_ALREADY_EXISTS };
        Some(Self {
            handle,
            already_running,
        })
    }
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                CloseHandle(self.handle);
            }
        }
    }
}
