use cpal::traits::{DeviceTrait, HostTrait};

/// Names of the microphones the system offers, for the settings.
pub fn input_devices() -> Vec<String> {
    let host = cpal::default_host();
    let Ok(devices) = host.input_devices() else {
        return Vec::new();
    };
    devices.filter(|d| d.supports_input()).map(|d| d.to_string()).collect()
}

/// The named microphone, or the system default when it is gone or none was chosen.
pub(crate) fn find_input(name: Option<&str>) -> Option<cpal::Device> {
    let host = cpal::default_host();
    if let Some(name) = name
        && let Ok(mut devices) = host.input_devices()
        && let Some(device) = devices.find(|d| d.to_string() == name)
    {
        return Some(device);
    }
    host.default_input_device()
}
