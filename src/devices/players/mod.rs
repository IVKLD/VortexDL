pub mod cayin;

use crate::devices::error::DeviceError;

pub async fn scan_device(device_id: &str) -> Result<(), DeviceError> {
    cayin::CayinN3UltraScanner.scan(device_id).await
}
