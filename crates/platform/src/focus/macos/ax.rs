//! A small safe wrapper over AXUIElement: copy an attribute, check its type, and give it back
//! as a Rust value. Every call is one IPC round trip into the element's app, bounded by the
//! messaging timeout.

use std::ffi::c_void;
use std::ops::Range;
use std::ptr::{self, NonNull};
use std::sync::Once;
use std::time::Duration;

use objc2_application_services::{AXCopyMultipleAttributeOptions, AXError, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFBoolean, CFIndex, CFNumber, CFRange, CFRetained, CFString, CFType};

/// Attribute names, as the SDK's `kAX…` macros spell them.
pub(crate) mod attr {
    pub const ROLE: &str = "AXRole";
    pub const SUBROLE: &str = "AXSubrole";
    pub const ROLE_DESCRIPTION: &str = "AXRoleDescription";
    pub const TITLE: &str = "AXTitle";
    pub const DESCRIPTION: &str = "AXDescription";
    pub const VALUE: &str = "AXValue";
    pub const CHILDREN: &str = "AXChildren";
    pub const ENABLED: &str = "AXEnabled";
    pub const FOCUSED: &str = "AXFocused";
    pub const READ_ONLY: &str = "AXReadOnly";
    pub const WINDOW: &str = "AXWindow";
    pub const FOCUSED_WINDOW: &str = "AXFocusedWindow";
    pub const FOCUSED_APPLICATION: &str = "AXFocusedApplication";
    pub const FOCUSED_ELEMENT: &str = "AXFocusedUIElement";
    pub const SELECTED_TEXT: &str = "AXSelectedText";
    pub const SELECTED_TEXT_RANGE: &str = "AXSelectedTextRange";
    pub const VISIBLE_CHARACTER_RANGE: &str = "AXVisibleCharacterRange";
    pub const NUMBER_OF_CHARACTERS: &str = "AXNumberOfCharacters";
    pub const STRING_FOR_RANGE: &str = "AXStringForRange";
    pub const DOM_CLASS_LIST: &str = "AXDOMClassList";
}

/// Roles and subroles this crate looks for.
pub(crate) mod role {
    pub const SECURE_TEXT_FIELD: &str = "AXSecureTextField";
    pub const STATIC_TEXT: &str = "AXStaticText";
}

/// AX calls are synchronous IPC into the other app and wait about 6 s by default. A busy app
/// should cost a missing hint, not a frozen dictation, so every call waits at most this long.
const MESSAGING_TIMEOUT: Duration = Duration::from_millis(500);

/// An accessibility element of some app.
#[derive(Clone)]
pub(crate) struct Element(CFRetained<AXUIElement>);

// SAFETY: an AXUIElementRef is an immutable handle (an app's pid and an element id), and the
// AX client functions may be called from any thread; ElegantWhisper read them off the main
// thread too.
unsafe impl Send for Element {}
// SAFETY: as above; no method mutates the handle.
unsafe impl Sync for Element {}

impl Element {
    /// The element that stands for the whole system (focused app, focused element).
    pub fn system_wide() -> Element {
        set_global_timeout();
        // SAFETY: creates a new reference; no arguments.
        Element(unsafe { AXUIElement::new_system_wide() })
    }

    /// The application element of process `pid`.
    pub fn application(pid: u32) -> Element {
        set_global_timeout();
        // SAFETY: creates a new reference for any pid; a wrong pid only makes calls fail.
        Element(unsafe { AXUIElement::new_application(pid as Pid) })
    }

    /// Caps how long calls on this element wait, e.g. to the rest of a time budget.
    pub fn set_timeout(&self, timeout: Duration) {
        // SAFETY: plain call on a valid element.
        unsafe { self.0.set_messaging_timeout(timeout.as_secs_f32()) };
    }

    /// The process that owns this element.
    pub fn pid(&self) -> Option<u32> {
        let mut pid: Pid = 0;
        // SAFETY: `pid` is a valid place to write the result.
        let error = unsafe { self.0.pid(NonNull::from(&mut pid)) };
        (error == AXError::Success && pid > 0).then_some(pid as u32)
    }

    /// The raw value of `name`, or `None` when the element does not have it.
    pub fn copy(&self, name: &str) -> Option<CFRetained<CFType>> {
        let name = CFString::from_str(name);
        let mut value: *const CFType = ptr::null();
        // SAFETY: `value` is a valid place for the result, which is returned retained (+1).
        let error = unsafe { self.0.copy_attribute_value(&name, NonNull::from(&mut value)) };
        if error != AXError::Success {
            return None;
        }
        // SAFETY: on success `value` is null or an owned reference that we now take over.
        NonNull::new(value.cast_mut()).map(|value| unsafe { CFRetained::from_raw(value) })
    }

    /// Sets a yes/no attribute; says whether the app took it. `None` when it gave no answer: it
    /// is busy or still starting, or Accessibility is not allowed yet.
    pub fn set_flag(&self, name: &str, on: bool) -> Option<bool> {
        let name = CFString::from_str(name);
        // SAFETY: plain call on a valid element with valid CF references; a CFBoolean is what
        // Boolean attributes such as AXFocused take.
        match unsafe { self.0.set_attribute_value(&name, CFBoolean::new(on)) } {
            AXError::Success => Some(true),
            AXError::CannotComplete | AXError::APIDisabled | AXError::InvalidUIElement => None,
            _ => Some(false),
        }
    }

    pub fn string(&self, name: &str) -> Option<String> {
        self.copy(name).as_deref().and_then(string)
    }

    pub fn element(&self, name: &str) -> Option<Element> {
        self.copy(name).and_then(element)
    }

    pub fn count(&self, name: &str) -> Option<usize> {
        self.copy(name).as_deref().and_then(count)
    }

    pub fn range(&self, name: &str) -> Option<Range<usize>> {
        self.copy(name).as_deref().and_then(range)
    }

    pub fn is_settable(&self, name: &str) -> bool {
        let name = CFString::from_str(name);
        let mut settable: u8 = 0;
        // SAFETY: `settable` is a valid place for the Boolean result.
        let error = unsafe { self.0.is_attribute_settable(&name, NonNull::from(&mut settable).cast()) };
        error == AXError::Success && settable != 0
    }

    /// The text in `range` (UTF-16 offsets), for fields that support `AXStringForRange`.
    pub fn string_for_range(&self, range: Range<usize>) -> Option<String> {
        let mut cf_range = CFRange::new(range.start as CFIndex, range.len() as CFIndex);
        // SAFETY: `cf_range` is a CFRange, matching the type passed.
        let parameter = unsafe { AXValue::new(AXValueType::CFRange, NonNull::from(&mut cf_range).cast::<c_void>()) }?;
        let name = CFString::from_static_str(attr::STRING_FOR_RANGE);
        let mut value: *const CFType = ptr::null();
        // SAFETY: as in `copy`; the parameter is a CFRange AXValue as this attribute expects.
        let error = unsafe { self.0.copy_parameterized_attribute_value(&name, &parameter, NonNull::from(&mut value)) };
        if error != AXError::Success {
            return None;
        }
        // SAFETY: as in `copy`.
        let value = NonNull::new(value.cast_mut()).map(|value| unsafe { CFRetained::from_raw(value) })?;
        string(&value)
    }

    /// Several attributes in one round trip. Each slot is `None` when the element lacks it.
    pub fn batch(&self, names: &[&str]) -> Option<Vec<Option<CFRetained<CFType>>>> {
        let names: Vec<CFRetained<CFString>> = names.iter().map(|name| CFString::from_str(name)).collect();
        let names = CFArray::from_retained_objects(&names);
        let mut values: *const CFArray = ptr::null();
        // SAFETY: `names` holds CFStrings; `values` is a valid place for the retained result.
        let error = unsafe {
            self.0.copy_multiple_attribute_values(
                names.as_opaque(),
                AXCopyMultipleAttributeOptions(0),
                NonNull::from(&mut values),
            )
        };
        if error != AXError::Success {
            return None;
        }
        // SAFETY: on success `values` is an owned array of CF objects.
        let values = unsafe { CFRetained::from_raw(NonNull::new(values.cast_mut())?) };
        // SAFETY: the array holds CF objects (values, or AXValues wrapping errors).
        let values = unsafe { values.cast_unchecked::<CFType>() };
        // Missing attributes come back as AXValues of type "error".
        Some(values.iter().map(|value| (!is_error(&value)).then_some(value)).collect())
    }
}

/// `pid_t`.
type Pid = i32;

/// Setting the timeout on the system-wide element sets it for every element, once per process.
fn set_global_timeout() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        // SAFETY: creates a new reference and sets a plain value on it.
        unsafe { AXUIElement::new_system_wide().set_messaging_timeout(MESSAGING_TIMEOUT.as_secs_f32()) };
    });
}

pub(crate) fn string(value: &CFType) -> Option<String> {
    value.downcast_ref::<CFString>().map(ToString::to_string)
}

pub(crate) fn boolean(value: &CFType) -> Option<bool> {
    value.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool)
}

pub(crate) fn element(value: CFRetained<CFType>) -> Option<Element> {
    value.downcast::<AXUIElement>().ok().map(Element)
}

pub(crate) fn count(value: &CFType) -> Option<usize> {
    value.downcast_ref::<CFNumber>()?.as_i64().and_then(|n| usize::try_from(n).ok())
}

pub(crate) fn elements(value: &CFType) -> Vec<Element> {
    let Some(array) = value.downcast_ref::<CFArray>() else {
        return Vec::new();
    };
    // SAFETY: an array of CF objects; each is type-checked below.
    let array = unsafe { array.cast_unchecked::<CFType>() };
    array.iter().filter_map(element).collect()
}

fn range(value: &CFType) -> Option<Range<usize>> {
    let value = value.downcast_ref::<AXValue>()?;
    let mut range = CFRange::new(0, 0);
    // SAFETY: `range` is a CFRange, matching the requested type; the call checks the type.
    let ok = unsafe { value.value(AXValueType::CFRange, NonNull::from(&mut range).cast()) };
    let start = usize::try_from(range.location).ok()?;
    let len = usize::try_from(range.length).ok()?;
    ok.then_some(start..start + len)
}

fn is_error(value: &CFType) -> bool {
    // SAFETY: reading the type of a valid AXValue.
    value.downcast_ref::<AXValue>().is_some_and(|value| unsafe { value.r#type() } == AXValueType::AXError)
}
