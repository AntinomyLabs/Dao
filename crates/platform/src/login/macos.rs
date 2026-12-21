//! macOS 13 and later: the app registers itself as a login item, listed under its own name in
//! System Settings › General › Login Items.

use objc2::msg_send;
use objc2::rc::Retained;
use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager};
use objc2_service_management::{SMAppService, SMAppServiceStatus};

use crate::PlatformError;

pub(super) fn is_on() -> Option<bool> {
    match status() {
        SMAppServiceStatus::Enabled => Some(true),
        // registered, but switched off by the user in System Settings
        SMAppServiceStatus::NotRegistered | SMAppServiceStatus::RequiresApproval => Some(false),
        _ => None,
    }
}

pub(super) fn set(on: bool) -> Result<(), PlatformError> {
    if on == (status() == SMAppServiceStatus::Enabled) {
        return Ok(());
    }
    // SAFETY: plain calls on the service object of this app.
    let service = unsafe { SMAppService::mainAppService() };
    let done = unsafe { if on { service.registerAndReturnError() } else { service.unregisterAndReturnError() } };
    if on && status() == SMAppServiceStatus::RequiresApproval {
        // Once switched off there, only the user can switch it on again.
        unsafe { SMAppService::openSystemSettingsLoginItems() };
        return Err(PlatformError::System("Turn 道 on in System Settings › General › Login Items".into()));
    }
    done.map_err(|error| PlatformError::System(error.localizedDescription().to_string()))
}

fn status() -> SMAppServiceStatus {
    // SAFETY: as above.
    unsafe { SMAppService::mainAppService().status() }
}

/// The event that opens an app says when it comes from the login items.
pub(super) fn opened_at_login() -> bool {
    /// `keyAEPropData`: why the app was opened.
    const REASON: u32 = u32::from_be_bytes(*b"prdt");
    /// `keyAELaunchedAsLogInItem`.
    const LOGIN_ITEM: u32 = u32::from_be_bytes(*b"lgit");

    let Some(event) = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent() else {
        return false;
    };
    // SAFETY: takes a four-character code and returns a descriptor or nil.
    let reason: Option<Retained<NSAppleEventDescriptor>> =
        unsafe { msg_send![&event, paramDescriptorForKeyword: REASON] };
    reason.is_some_and(|reason| reason.enumCodeValue() == LOGIN_ITEM)
}
