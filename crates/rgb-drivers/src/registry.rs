use crate::{
    asrock_polychrome_usb, asus_aura_usb, gigabyte_ite_usb, hid_lamparray, msi_mystic_usb,
};
use rgb_core::{ApplyRequest, Controller, DetectedController, DriverError, HidDeviceInfo, Vendor};
use rgb_hid::{enumerate_hid_devices, WinHidDevice};

/// Read-only hardware detection across all attached Windows HID interfaces.
/// Never sends write/SetFeature packets to any hardware.
pub fn detect_controllers() -> Vec<DetectedController> {
    let devices = enumerate_hid_devices();
    let mut detected = detect_controllers_from_devices(&devices);

    // Enrich any detected HID LampArray with a pure read-only GetFeature(0x01) query.
    for ctrl in &mut detected {
        if ctrl.info.vendor == Vendor::LampArray {
            if let Ok(mut dev) = WinHidDevice::open_read_only(&ctrl.info.device_path) {
                if let Some(attrs) =
                    hid_lamparray::read_attributes(&mut dev, ctrl.feature_report_len as usize)
                {
                    if let Some(src) = devices.iter().find(|d| d.path == ctrl.info.device_path) {
                        ctrl.info = hid_lamparray::controller_info_for_device(src, Some(attrs));
                    }
                }
            }
        }
    }

    detected
}

/// Pure, unit-testable probe pipeline operating over enumerated HID metadata.
/// Orders direct vendor USB HID controllers first (full per-header + MCU mode + flash save),
/// followed by generic HID LampArray (`UsagePage 0x59`) interfaces.
pub fn detect_controllers_from_devices(devices: &[HidDeviceInfo]) -> Vec<DetectedController> {
    let mut vendor_hits = Vec::new();
    let mut lamparray_hits = Vec::new();

    for dev in devices {
        if let Some(chip) = gigabyte_ite_usb::matches_device(dev) {
            let info = gigabyte_ite_usb::controller_info_for_device(dev, chip);
            vendor_hits.push(make_detected(dev, info));
            continue;
        }
        if asus_aura_usb::matches_device(dev) {
            let info = asus_aura_usb::controller_info_for_device(dev);
            vendor_hits.push(make_detected(dev, info));
            continue;
        }
        if msi_mystic_usb::matches_device(dev) {
            let info = msi_mystic_usb::controller_info_for_device(dev);
            vendor_hits.push(make_detected(dev, info));
            continue;
        }
        if asrock_polychrome_usb::matches_device(dev) {
            let info = asrock_polychrome_usb::controller_info_for_device(dev);
            vendor_hits.push(make_detected(dev, info));
            continue;
        }
        if hid_lamparray::matches_device(dev) {
            let info = hid_lamparray::controller_info_for_device(dev, None);
            lamparray_hits.push(make_detected(dev, info));
        }
    }

    vendor_hits.extend(lamparray_hits);
    vendor_hits
}

fn make_detected(dev: &HidDeviceInfo, info: rgb_core::ControllerInfo) -> DetectedController {
    DetectedController {
        info,
        usage_page: dev.usage_page,
        usage: dev.usage,
        feature_report_len: dev.feature_report_len,
        output_report_len: dev.output_report_len,
        input_report_len: dev.input_report_len,
        product_string: dev.product.clone(),
        manufacturer_string: dev.manufacturer.clone(),
    }
}

/// Open a Win32 HID handle and vendor controller for `target`.
///
/// One-shot CLI/`--apply` still drops this immediately. The GUI worker keeps the
/// returned controller alive so animation frames do not `CreateFile`/`CloseHandle`
/// on every tick.
pub fn open_controller(
    target: &DetectedController,
) -> Result<Box<dyn Controller>, DriverError> {
    let transport = WinHidDevice::open(&target.info.device_path)?;
    match target.info.vendor {
        Vendor::Gigabyte => {
            let chip = gigabyte_ite_usb::IteChip::from_pid(target.info.pid)
                .ok_or_else(|| DriverError::UnsupportedDevice("unknown ITE PID".into()))?;
            Ok(Box::new(gigabyte_ite_usb::GigabyteIteController::with_shared_cache(
                chip,
                target.info.clone(),
                transport,
            )))
        }
        Vendor::Asus => Ok(Box::new(asus_aura_usb::AsusAuraController::new(
            target.info.clone(),
            transport,
        ))),
        Vendor::Msi => Ok(Box::new(msi_mystic_usb::MsiMysticController::new(
            target.info.clone(),
            transport,
        ))),
        Vendor::AsRock => Ok(Box::new(
            asrock_polychrome_usb::AsRockPolychromeController::new(
                target.info.clone(),
                transport,
            ),
        )),
        Vendor::LampArray => {
            let lamp_count = target
                .info
                .headers
                .first()
                .map(|h| h.default_led_count)
                .unwrap_or(1);
            Ok(Box::new(hid_lamparray::HidLampArrayController::new(
                target.info.clone(),
                target.feature_report_len as usize,
                lamp_count,
                transport,
            )))
        }
        Vendor::Mock => Err(DriverError::UnsupportedDevice(
            "mock controller has no HID path".into(),
        )),
    }
}

/// Open a short-lived Win32 HID handle for `target`, commit `request`, and close the handle
/// immediately before returning (used by CLI `--apply`).
pub fn apply_to_detected(
    target: &DetectedController,
    request: &ApplyRequest,
) -> Result<(), DriverError> {
    let mut ctrl = open_controller(target)?;
    ctrl.apply(request)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_orders_vendor_hid_ahead_of_lamparray() {
        let devices = vec![
            HidDeviceInfo {
                path: "lamp".into(),
                vid: 0x048D,
                pid: 0x5711,
                version_number: 3,
                usage_page: 0x0059,
                usage: 0x0001,
                input_report_len: 0,
                output_report_len: 0,
                feature_report_len: 51,
                manufacturer: "ITE Tech. Inc.".into(),
                product: "GIGABYTE Device".into(),
                can_open_rw: true,
            },
            HidDeviceInfo {
                path: "ite_cc".into(),
                vid: 0x048D,
                pid: 0x5711,
                version_number: 3,
                usage_page: 0xFF89,
                usage: 0x00CC,
                input_report_len: 0,
                output_report_len: 0,
                feature_report_len: 64,
                manufacturer: "ITE Tech. Inc.".into(),
                product: "GIGABYTE Device".into(),
                can_open_rw: true,
            },
        ];

        let detected = detect_controllers_from_devices(&devices);
        assert_eq!(detected.len(), 2);
        assert_eq!(detected[0].info.vendor, Vendor::Gigabyte);
        assert_eq!(detected[1].info.vendor, Vendor::LampArray);
    }
}
