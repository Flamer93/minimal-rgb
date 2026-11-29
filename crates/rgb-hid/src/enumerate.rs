use core::ffi::c_void;
use core::mem::{size_of, zeroed};
use core::ptr::{null, null_mut};
use rgb_core::HidDeviceInfo;
use windows_sys::core::GUID;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetHidGuid, HidD_GetManufacturerString,
    HidD_GetPreparsedData, HidD_GetProductString, HidP_GetCaps, HIDD_ATTRIBUTES, HIDP_CAPS,
    HIDP_STATUS_SUCCESS, PHIDP_PREPARSED_DATA,
};
use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};

/// Enumerate all currently present HID device interfaces on Windows.
/// Uses access=0 for metadata inspection so read-only detection never fails on
/// OS-held endpoints and never sends any write traffic to hardware.
pub fn enumerate_hid_devices() -> Vec<HidDeviceInfo> {
    let mut results = Vec::new();
    unsafe {
        let mut hid_guid: GUID = zeroed();
        HidD_GetHidGuid(&mut hid_guid);

        let dev_info = SetupDiGetClassDevsW(
            &hid_guid,
            null(),
            null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        );
        if dev_info == INVALID_HANDLE_VALUE as isize || dev_info == 0 {
            return results;
        }

        let mut index: u32 = 0;
        loop {
            let mut if_data: SP_DEVICE_INTERFACE_DATA = zeroed();
            if_data.cbSize = size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            let ok = SetupDiEnumDeviceInterfaces(
                dev_info,
                null(),
                &hid_guid,
                index,
                &mut if_data,
            );
            if ok == 0 {
                break;
            }
            index += 1;

            let mut required_size: u32 = 0;
            SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &if_data,
                null_mut(),
                0,
                &mut required_size,
                null_mut(),
            );
            if required_size < size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32 {
                continue;
            }

            // Allocate a properly aligned u32 buffer large enough for the variable-length detail struct.
            let word_count = (required_size as usize).div_ceil(size_of::<u32>());
            let mut raw_buf = vec![0u32; word_count];
            let detail_ptr = raw_buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail_ptr).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;

            let got_detail = SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &if_data,
                detail_ptr,
                required_size,
                &mut required_size,
                null_mut(),
            );
            if got_detail == 0 {
                continue;
            }

            let path_ptr = (*detail_ptr).DevicePath.as_ptr();
            let path = wide_ptr_to_string(path_ptr);
            if path.is_empty() {
                continue;
            }

            if let Some(info) = probe_device_metadata(path_ptr, path) {
                results.push(info);
            }
        }

        SetupDiDestroyDeviceInfoList(dev_info);
    }
    results
}

pub fn find_hid_device<F>(predicate: F) -> Option<HidDeviceInfo>
where
    F: Fn(&HidDeviceInfo) -> bool,
{
    enumerate_hid_devices().into_iter().find(predicate)
}

unsafe fn probe_device_metadata(path_w: *const u16, path: String) -> Option<HidDeviceInfo> {
    let handle = CreateFileW(
        path_w,
        0,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        null(),
        OPEN_EXISTING,
        0,
        null_mut(),
    );
    if handle == INVALID_HANDLE_VALUE || handle.is_null() {
        return None;
    }

    let mut attrs: HIDD_ATTRIBUTES = zeroed();
    attrs.Size = size_of::<HIDD_ATTRIBUTES>() as u32;
    let has_attrs = HidD_GetAttributes(handle, &mut attrs) != 0;

    if !has_attrs {
        CloseHandle(handle);
        return None;
    }

    let mut usage_page = 0u16;
    let mut usage = 0u16;
    let mut input_report_len = 0u16;
    let mut output_report_len = 0u16;
    let mut feature_report_len = 0u16;

    let mut preparsed: PHIDP_PREPARSED_DATA = 0;
    if HidD_GetPreparsedData(handle, &mut preparsed) != 0 {
        let mut caps: HIDP_CAPS = zeroed();
        if HidP_GetCaps(preparsed, &mut caps) == HIDP_STATUS_SUCCESS {
            usage_page = caps.UsagePage;
            usage = caps.Usage;
            input_report_len = caps.InputReportByteLength;
            output_report_len = caps.OutputReportByteLength;
            feature_report_len = caps.FeatureReportByteLength;
        }
        HidD_FreePreparsedData(preparsed);
    }

    let manufacturer = read_hid_string(handle, HidD_GetManufacturerString);
    let product = read_hid_string(handle, HidD_GetProductString);
    CloseHandle(handle);

    // Non-invasive check whether user-mode read/write access succeeds (closed immediately).
    let rw_handle = CreateFileW(
        path_w,
        GENERIC_READ | GENERIC_WRITE,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        null(),
        OPEN_EXISTING,
        0,
        null_mut(),
    );
    let can_open_rw = rw_handle != INVALID_HANDLE_VALUE && !rw_handle.is_null();
    if can_open_rw {
        CloseHandle(rw_handle);
    }

    Some(HidDeviceInfo {
        path,
        vid: attrs.VendorID,
        pid: attrs.ProductID,
        version_number: attrs.VersionNumber,
        usage_page,
        usage,
        input_report_len,
        output_report_len,
        feature_report_len,
        manufacturer,
        product,
        can_open_rw,
    })
}

unsafe fn read_hid_string(
    handle: windows_sys::Win32::Foundation::HANDLE,
    getter: unsafe extern "system" fn(
        windows_sys::Win32::Foundation::HANDLE,
        *mut c_void,
        u32,
    ) -> u8,
) -> String {
    let mut buf = [0u16; 128];
    let byte_len = (buf.len() * size_of::<u16>()) as u32;
    if getter(handle, buf.as_mut_ptr() as *mut c_void, byte_len) == 0 {
        return String::new();
    }
    let nul = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..nul]).trim().to_string()
}

unsafe fn wide_ptr_to_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *ptr.add(len) != 0 {
        len += 1;
        if len > 4096 {
            break;
        }
    }
    let slice = core::slice::from_raw_parts(ptr, len);
    String::from_utf16_lossy(slice)
}
