//! Core Audio's mute switch of the output device, the one the mute key turns.

use std::ffi::c_void;
use std::ptr::{NonNull, null, null_mut};

use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectID, AudioObjectPropertyAddress, AudioObjectPropertyScope,
    AudioObjectPropertySelector, AudioObjectSetPropertyData, kAudioDevicePropertyDeviceUID, kAudioDevicePropertyMute,
    kAudioHardwarePropertyDefaultOutputDevice, kAudioHardwarePropertyTranslateUIDToDevice,
    kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal, kAudioObjectPropertyScopeOutput,
    kAudioObjectSystemObject,
};
use objc2_core_foundation::{CFRetained, CFString};

pub(super) type Output = AudioObjectID;

const SYSTEM: AudioObjectID = kAudioObjectSystemObject as AudioObjectID;

/// The output in use, unless it is muted already or has no such switch.
pub(super) fn audible_output() -> Option<Output> {
    let output = read(SYSTEM, kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyScopeGlobal)?;
    (read(output, kAudioDevicePropertyMute, kAudioObjectPropertyScopeOutput)? == 0).then_some(output)
}

/// The device's UID, the same in every run; its id is not.
pub(super) fn name(&output: &Output) -> Option<String> {
    let mut address = address(kAudioDevicePropertyDeviceUID, kAudioObjectPropertyScopeGlobal);
    let mut uid: *mut CFString = null_mut();
    let mut size = size_of::<*mut CFString>() as u32;
    // SAFETY: the address lives through the call, and the value of this property is one CFString
    // reference, which `uid` has room for.
    let status = unsafe {
        AudioObjectGetPropertyData(
            output,
            NonNull::from(&mut address),
            0,
            null(),
            NonNull::from(&mut size),
            NonNull::from(&mut uid).cast::<c_void>(),
        )
    };
    let uid = NonNull::new(uid).filter(|_| status == 0)?;
    // SAFETY: the caller of this property owns the string.
    Some(unsafe { CFRetained::from_raw(uid) }.to_string())
}

/// The device with this UID, if it is there and muted.
pub(super) fn muted_output(uid: &str) -> Option<Output> {
    let output = device(uid)?;
    (read(output, kAudioDevicePropertyMute, kAudioObjectPropertyScopeOutput)? != 0).then_some(output)
}

fn device(uid: &str) -> Option<Output> {
    let uid = CFString::from_str(uid);
    let mut address = address(kAudioHardwarePropertyTranslateUIDToDevice, kAudioObjectPropertyScopeGlobal);
    let uid: *const CFString = &*uid;
    let mut output: AudioObjectID = 0;
    let mut size = size_of::<AudioObjectID>() as u32;
    // SAFETY: as in `name`; this property asks with a CFString reference, which `uid` is and the
    // string outlives, and answers with a device id.
    let status = unsafe {
        AudioObjectGetPropertyData(
            SYSTEM,
            NonNull::from(&mut address),
            size_of::<*const CFString>() as u32,
            (&raw const uid).cast::<c_void>(),
            NonNull::from(&mut size),
            NonNull::from(&mut output).cast::<c_void>(),
        )
    };
    (status == 0 && output != 0).then_some(output)
}

pub(super) fn set_muted(&output: &Output, muted: bool) -> bool {
    let mut address = address(kAudioDevicePropertyMute, kAudioObjectPropertyScopeOutput);
    let mut value = u32::from(muted);
    // SAFETY: the address and the value live through the call, and the size is the value's.
    let status = unsafe {
        AudioObjectSetPropertyData(
            output,
            NonNull::from(&mut address),
            0,
            null(),
            size_of::<u32>() as u32,
            NonNull::from(&mut value).cast::<c_void>(),
        )
    };
    status == 0
}

/// A property that is one number. `None` when the object does not have it.
fn read(object: AudioObjectID, selector: AudioObjectPropertySelector, scope: AudioObjectPropertyScope) -> Option<u32> {
    let mut address = address(selector, scope);
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: as above; no more than `size` bytes are written.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut address),
            0,
            null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast::<c_void>(),
        )
    };
    (status == 0).then_some(value)
}

fn address(selector: AudioObjectPropertySelector, scope: AudioObjectPropertyScope) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress { mSelector: selector, mScope: scope, mElement: kAudioObjectPropertyElementMain }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only reads: the sound stays as it is. A computer without an output has nothing to tell.
    #[test]
    fn an_output_is_found_again_by_its_name() {
        let Some(output) = read(SYSTEM, kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyScopeGlobal)
        else {
            return;
        };
        let uid = name(&output).expect("every device has a UID");
        assert_eq!(device(&uid), Some(output));
        assert_eq!(device("no such device"), None);
    }
}
