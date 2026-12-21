//! macOS: the microphone and Accessibility are asked for; the hotkey's event tap runs under
//! Accessibility, so Input Monitoring is not needed. Ported from `PermissionManager.swift`.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

use block2::RcBlock;
use objc2::runtime::Bool;
use objc2_application_services::{AXIsProcessTrusted, AXIsProcessTrustedWithOptions};
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};
use objc2_core_foundation::{CFBoolean, CFDictionary, CFString};

use super::{PermissionKind, PermissionState};

pub(super) fn check(kind: PermissionKind) -> PermissionState {
    match kind {
        PermissionKind::Microphone => match microphone_status() {
            Some(AVAuthorizationStatus::Authorized) => PermissionState::Granted,
            Some(AVAuthorizationStatus::NotDetermined) => PermissionState::NotDetermined,
            _ => PermissionState::Denied,
        },
        PermissionKind::Accessibility => {
            // SAFETY: no arguments; answers from the TCC database.
            if unsafe { AXIsProcessTrusted() } { PermissionState::Granted } else { PermissionState::Denied }
        }
        PermissionKind::InputMonitoring => PermissionState::NotNeeded,
    }
}

pub(super) fn request(kind: PermissionKind) {
    match kind {
        PermissionKind::Microphone => {
            if microphone_status() == Some(AVAuthorizationStatus::NotDetermined) {
                request_microphone();
            } else {
                open_settings("Privacy_Microphone");
            }
        }
        PermissionKind::Accessibility => {
            // Asking puts the app in the list, with a system prompt, when it is not there: the
            // first time, and again after the user removed a stale entry. With the app listed it
            // does nothing, so from the second request on the settings page opens as well.
            static PROMPTED: AtomicBool = AtomicBool::new(false);
            prompt_accessibility();
            if PROMPTED.swap(true, Ordering::Relaxed) {
                open_settings("Privacy_Accessibility");
            }
        }
        PermissionKind::InputMonitoring => {}
    }
}

pub(super) fn hint(_kind: PermissionKind) -> Option<&'static str> {
    None
}

fn microphone_status() -> Option<AVAuthorizationStatus> {
    // SAFETY: AVMediaTypeAudio is a constant NSString exported by AVFoundation, and audio is
    // one of the two media types this method accepts.
    unsafe { AVMediaTypeAudio.map(|audio| AVCaptureDevice::authorizationStatusForMediaType(audio)) }
}

fn request_microphone() {
    // The answer arrives on an arbitrary queue; `check` reads it later.
    let done = RcBlock::new(|_granted: Bool| {});
    // SAFETY: as in `microphone_status`; the block lives as long as AVFoundation needs it.
    unsafe {
        if let Some(audio) = AVMediaTypeAudio {
            AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &done);
        }
    }
}

fn prompt_accessibility() {
    // The documented key, spelled out because the SDK constant is not exported as a symbol.
    let key = CFString::from_static_str("AXTrustedCheckOptionPrompt");
    let options = CFDictionary::from_slices(&[&*key], &[CFBoolean::new(true)]);
    // SAFETY: the dictionary maps a CFString key to a CFBoolean, as the function expects.
    unsafe { AXIsProcessTrustedWithOptions(Some(options.as_opaque())) };
}

fn open_settings(pane: &str) {
    let url = format!("x-apple.systempreferences:com.apple.preference.security?{pane}");
    // `open` hands the URL to System Settings and exits at once.
    if let Err(e) = Command::new("/usr/bin/open").arg(url).status() {
        log::warn!("cannot open System Settings: {e}");
    }
}
