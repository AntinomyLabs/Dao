//! The master mute of the output device, the one in the volume flyout.

use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};

pub(super) struct Output(IAudioEndpointVolume);

// SAFETY: made in the multithreaded apartment, whose objects any thread may use.
unsafe impl Send for Output {}

/// The output in use, unless it is muted already.
pub(super) fn audible_output() -> Option<Output> {
    crate::com::ensure_mta();
    // SAFETY: plain COM calls; every object is released when it is dropped.
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = devices.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()?;
        let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).ok()?;
        (!volume.GetMute().ok()?.as_bool()).then_some(Output(volume))
    }
}

/// Not noted here, so a crash leaves the sound off until the user turns it on.
pub(super) fn name(_output: &Output) -> Option<String> {
    None
}

pub(super) fn muted_output(_name: &str) -> Option<Output> {
    None
}

pub(super) fn set_muted(output: &Output, muted: bool) -> bool {
    crate::com::ensure_mta();
    // SAFETY: as above; no event context.
    unsafe { output.0.SetMute(muted, std::ptr::null()) }.is_ok()
}
