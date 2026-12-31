use crate::devices::{DeviceError, adb};

pub async fn list_devices_sorted() -> Result<Vec<String>, DeviceError> {
    let mut devices: Vec<String> = adb::list_devices().await?.into_iter().collect();
    devices.sort();
    Ok(devices)
}
