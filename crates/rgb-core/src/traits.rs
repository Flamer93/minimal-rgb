use crate::model::{ApplyRequest, ControllerInfo};
use core::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DriverError {
    NotFound(String),
    AccessDenied(String),
    Io(String),
    InvalidReportLength { expected: usize, actual: usize },
    UnsupportedDevice(String),
    Protocol(String),
}

impl fmt::Display for DriverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(m) => write!(f, "device not found: {m}"),
            Self::AccessDenied(m) => write!(f, "access denied: {m}"),
            Self::Io(m) => write!(f, "HID I/O error: {m}"),
            Self::InvalidReportLength { expected, actual } => {
                write!(
                    f,
                    "invalid HID report length: expected {expected}, got {actual}"
                )
            }
            Self::UnsupportedDevice(m) => write!(f, "unsupported device: {m}"),
            Self::Protocol(m) => write!(f, "protocol error: {m}"),
        }
    }
}

impl std::error::Error for DriverError {}

/// Metadata describing an enumerated Windows HID interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidDeviceInfo {
    pub path: String,
    pub vid: u16,
    pub pid: u16,
    pub version_number: u16,
    pub usage_page: u16,
    pub usage: u16,
    pub input_report_len: u16,
    pub output_report_len: u16,
    pub feature_report_len: u16,
    pub manufacturer: String,
    pub product: String,
    pub can_open_rw: bool,
}

/// Abstract HID report transport (implemented by Win32 `rgb-hid` and by in-memory mock transports in unit tests).
pub trait HidTransport {
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize, DriverError>;
    fn set_feature(&mut self, data: &[u8]) -> Result<(), DriverError>;
    fn write_output(&mut self, data: &[u8]) -> Result<usize, DriverError>;
    fn read_input(&mut self, buf: &mut [u8], timeout_ms: u32) -> Result<usize, DriverError>;
}

/// Motherboard RGB controller interface implemented by each vendor driver.
pub trait Controller {
    fn info(&self) -> &ControllerInfo;
    fn apply(&mut self, request: &ApplyRequest) -> Result<(), DriverError>;
}
