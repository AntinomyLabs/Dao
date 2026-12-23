//! A small safe wrapper over AXUIElement: copy an attribute, check its type, and give it back
//! as a Rust value. Every call is one IPC round trip into the element's app, bounded by the
//! messaging timeout. For 道's own windows there is no IPC: they answer on the thread that asks,
//! so that has to be the main one.

use std::ffi::c_void;
use std::ops::Range;
use std::ptr::{self, NonNull};
use std::sync::{Once, mpsc};
use std::time::Duration;

use dispatch2::DispatchQueue;
use objc2::MainThreadMarker;
use objc2_application_services::{AXCopyMultipleAttributeOptions, AXError, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{CFArray, CFBoolean, CFIndex, CFNumber, CFRange, CFRetained, CFString, CFType, Type};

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
    pub const FRONTMOST: &str = "AXFrontmost";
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

/// An accessibility element of some app. Two are equal when they stand for the same thing there.
#[derive(Clone, PartialEq)]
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

    /// An element of one of 道's own windows.
    pub fn is_own(&self) -> bool {
        self.pid() == Some(std::process::id())
    }

    /// Makes `call`, on the main thread if the element is our own: AppKit's side of it runs right
    /// there. `None` when that thread had no time.
    fn ask<R: 'static>(&self, call: impl FnOnce(&AXUIElement) -> R + 'static) -> Option<R> {
        if !self.is_own() || MainThreadMarker::new().is_some() {
            return Some(call(&self.0));
        }
        let element = self.0.clone();
        on_main_within(MESSAGING_TIMEOUT, move || call(&element))
    }

    /// The raw value of `name`, or `None` when the element does not have it.
    pub fn copy(&self, name: &str) -> Option<CFRetained<CFType>> {
        let name = CFString::from_str(name);
        self.ask(move |element| {
            let mut value: *const CFType = ptr::null();
            // SAFETY: `value` is a valid place for the result, which is returned retained (+1).
            let error = unsafe { element.copy_attribute_value(&name, NonNull::from(&mut value)) };
            // SAFETY: as said.
            unsafe { owned(error, value) }
        })?
    }

    /// Sets a yes/no attribute; says whether the app took it. `None` when it gave no answer: it
    /// is busy or still starting, or Accessibility is not allowed yet.
    pub fn set_flag(&self, name: &str, on: bool) -> Option<bool> {
        let name = CFString::from_str(name);
        // SAFETY: plain call on a valid element with valid CF references; a CFBoolean is what
        // Boolean attributes such as AXFocused take.
        match self.ask(move |element| unsafe { element.set_attribute_value(&name, CFBoolean::new(on)) })? {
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
        let settable = self.ask(move |element| {
            let mut settable: u8 = 0;
            // SAFETY: `settable` is a valid place for the Boolean result.
            let error = unsafe { element.is_attribute_settable(&name, NonNull::from(&mut settable).cast()) };
            error == AXError::Success && settable != 0
        });
        settable == Some(true)
    }

    /// The text in `range` (UTF-16 offsets), for fields that support `AXStringForRange`.
    pub fn string_for_range(&self, range: Range<usize>) -> Option<String> {
        let mut cf_range = CFRange::new(range.start as CFIndex, range.len() as CFIndex);
        // SAFETY: `cf_range` is a CFRange, matching the type passed.
        let parameter = unsafe { AXValue::new(AXValueType::CFRange, NonNull::from(&mut cf_range).cast::<c_void>()) }?;
        let name = CFString::from_static_str(attr::STRING_FOR_RANGE);
        let value = self.ask(move |element| {
            let mut value: *const CFType = ptr::null();
            // SAFETY: as in `copy`; the parameter is a CFRange AXValue as this attribute expects.
            let error =
                unsafe { element.copy_parameterized_attribute_value(&name, &parameter, NonNull::from(&mut value)) };
            // SAFETY: as in `copy`.
            unsafe { owned(error, value) }
        })??;
        string(&value)
    }

    /// Several attributes in one round trip. Each slot is `None` when the element lacks it.
    pub fn batch(&self, names: &[&str]) -> Option<Vec<Option<CFRetained<CFType>>>> {
        let names: Vec<CFRetained<CFString>> = names.iter().map(|name| CFString::from_str(name)).collect();
        let names = CFArray::from_retained_objects(&names);
        let values = self.ask(move |element| {
            let mut values: *const CFArray = ptr::null();
            // SAFETY: `names` holds CFStrings; `values` is a valid place for the retained result.
            let error = unsafe {
                element.copy_multiple_attribute_values(
                    names.as_opaque(),
                    AXCopyMultipleAttributeOptions(0),
                    NonNull::from(&mut values),
                )
            };
            // SAFETY: as in `copy`.
            unsafe { owned(error, values) }
        })??;
        // SAFETY: the array holds CF objects (values, or AXValues wrapping errors).
        let values = unsafe { values.cast_unchecked::<CFType>() };
        // Missing attributes come back as AXValues of type "error".
        Some(values.iter().map(|value| (!is_error(&value)).then_some(value)).collect())
    }
}

/// `pid_t`.
type Pid = i32;

/// What a Copy function gave.
///
/// # Safety
/// After `Success`, `value` is null or an owned reference, which this takes over.
unsafe fn owned<T: Type>(error: AXError, value: *const T) -> Option<CFRetained<T>> {
    let value = NonNull::new(value.cast_mut()).filter(|_| error == AXError::Success)?;
    // SAFETY: the caller's promise.
    Some(unsafe { CFRetained::from_raw(value) })
}

/// Has the main thread do `work`, and waits for it only so long: the main thread may itself be
/// waiting for this one, and neither would ever go on.
fn on_main_within<R: 'static>(limit: Duration, work: impl FnOnce() -> R + 'static) -> Option<R> {
    let work = Passed(work);
    let (answer, answered) = mpsc::sync_channel(1);
    DispatchQueue::main().exec_async(move || {
        let _ = answer.send(Passed(work.get()()));
    });
    answered.recv_timeout(limit).ok().map(Passed::get)
}

/// An AX call on its way to the main thread, or its answer on the way back.
struct Passed<T>(T);

// SAFETY: only `Element::ask` passes anything, and that is elements, strings, arrays, numbers and
// AXValues: CF objects nobody changes, used by one thread at a time.
unsafe impl<T> Send for Passed<T> {}

impl<T> Passed<T> {
    fn get(self) -> T {
        self.0
    }
}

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

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn elements_are_equal_when_they_stand_for_the_same_thing() {
        assert!(Element::application(1) == Element::application(1));
        assert!(Element::application(1) != Element::application(2));
    }

    #[test]
    fn our_own_windows_are_asked_on_the_main_thread_and_not_waited_for_without_end() {
        // The main thread of a test run does nothing for others, like one that waits for us.
        std::thread::spawn(|| {
            let ours = Element::application(std::process::id());
            assert!(ours.is_own());
            let asked = Instant::now();
            assert_eq!(ours.string(attr::ROLE), None);
            assert!(asked.elapsed() >= MESSAGING_TIMEOUT, "answered on this thread");
            assert!(asked.elapsed() < MESSAGING_TIMEOUT * 4);
        })
        .join()
        .unwrap();
    }
}
