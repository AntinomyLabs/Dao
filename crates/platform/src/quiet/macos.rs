//! Core Audio's mute switch of the output device, the one the mute key turns.

use std::ffi::c_void;
use std::ptr::{NonNull, null};

use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectID, AudioObjectPropertyAddress, AudioObjectPropertyScope,
    AudioObjectPropertySelector, AudioObjectSetPropertyData, kAudioDevicePropertyMute,
    kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal,
    kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject,
};

pub(super) type Output = AudioObjectID;

/// The output in use, unless it is muted already or has no such switch.
pub(super) fn audible_output() -> Option<Output> {
    let system = kAudioObjectSystemObject as AudioObjectID;
    let output = read(system, kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyScopeGlobal)?;
    (read(output, kAudioDevicePropertyMute, kAudioObjectPropertyScopeOutput)? == 0).then_some(output)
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
