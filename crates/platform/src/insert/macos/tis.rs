//! Text Input Sources (Carbon), which have no objc2 bindings: the input method and keyboard
//! layout in use, and switching between them.
//!
//! Every function here must run on the main thread; since macOS 14 the system stops a process
//! that uses TIS elsewhere. Callers go through `dispatch2::run_on_main`.

use std::ffi::c_void;
use std::ptr::NonNull;

use objc2_core_foundation::{CFArray, CFData, CFDictionary, CFRetained, CFString, CFType};

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    static kTISPropertyInputSourceID: &'static CFString;
    static kTISPropertyInputSourceLanguages: &'static CFString;
    static kTISPropertyUnicodeKeyLayoutData: &'static CFString;

    fn TISCopyCurrentKeyboardInputSource() -> *mut CFType;
    fn TISCopyCurrentKeyboardLayoutInputSource() -> *mut CFType;
    fn TISCreateInputSourceList(properties: &CFDictionary, include_all_installed: u8) -> *mut CFArray;
    fn TISGetInputSourceProperty(source: &CFType, key: &CFString) -> *const CFType;
    fn TISSelectInputSource(source: &CFType) -> i32;
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(
        layout: *const c_void,
        virtual_key_code: u16,
        key_action: u16,
        modifier_key_state: u32,
        keyboard_type: u32,
        key_translate_options: u32,
        dead_key_state: *mut u32,
        max_string_length: usize,
        actual_string_length: *mut usize,
        unicode_string: *mut u16,
    ) -> i32;
}

const KEY_ACTION_DOWN: u16 = 0;
const NO_DEAD_KEYS: u32 = 1;

/// An input source: a keyboard layout or an input method.
pub(super) struct Source(CFRetained<CFType>);

impl Source {
    /// What the user types with now (an input method, or a plain layout).
    pub fn current() -> Option<Source> {
        // SAFETY: returns a retained reference (Copy rule) or null.
        owned(unsafe { TISCopyCurrentKeyboardInputSource() })
    }

    /// The keyboard layout under the current input method (ABC under Pinyin, say).
    pub fn current_layout() -> Option<Source> {
        // SAFETY: as above.
        owned(unsafe { TISCopyCurrentKeyboardLayoutInputSource() })
    }

    /// The enabled source with this id, e.g. `com.apple.keylayout.ABC`.
    pub fn with_id(id: &str) -> Option<Source> {
        let id = CFString::from_str(id);
        // SAFETY: the key is the exported TIS constant.
        let key: &CFString = unsafe { kTISPropertyInputSourceID };
        let filter = CFDictionary::from_slices(&[key], &[&*id]);
        // SAFETY: the dictionary maps a TIS property to a CFString; returns a retained array.
        let list = unsafe { TISCreateInputSourceList(filter.as_opaque(), 0) };
        // SAFETY: the Create rule: we own the array.
        let list = unsafe { CFRetained::from_raw(NonNull::new(list)?) };
        // SAFETY: the array holds input sources, which are CF objects.
        let list = unsafe { list.cast_unchecked::<CFType>() };
        list.get(0).map(Source)
    }

    pub fn id(&self) -> String {
        // SAFETY: the key is the exported TIS constant.
        self.property(unsafe { kTISPropertyInputSourceID })
            .and_then(|value| value.downcast_ref::<CFString>().map(ToString::to_string))
            .unwrap_or_default()
    }

    /// The languages it types, e.g. `["zh-Hans"]`.
    pub fn languages(&self) -> Vec<String> {
        // SAFETY: the key is the exported TIS constant.
        let Some(value) = self.property(unsafe { kTISPropertyInputSourceLanguages }) else {
            return Vec::new();
        };
        let Some(array) = value.downcast_ref::<CFArray>() else {
            return Vec::new();
        };
        // SAFETY: an array of CF objects; each is type-checked.
        let array = unsafe { array.cast_unchecked::<CFType>() };
        array.iter().filter_map(|item| item.downcast_ref::<CFString>().map(ToString::to_string)).collect()
    }

    pub fn select(&self) -> bool {
        // SAFETY: a valid input source.
        unsafe { TISSelectInputSource(&self.0) == 0 }
    }

    /// The virtual key code that types `character` in this layout, if any.
    pub fn key_code_for(&self, character: char) -> Option<u16> {
        // SAFETY: the key is the exported TIS constant.
        let data = self.property(unsafe { kTISPropertyUnicodeKeyLayoutData })?;
        let data = data.downcast_ref::<CFData>()?;
        let layout = data.byte_ptr().cast::<c_void>();
        // SAFETY: no arguments.
        let keyboard_type = u32::from(unsafe { LMGetKbdType() });
        (0..128u16).find(|&code| {
            let mut dead_keys = 0u32;
            let mut length = 0usize;
            let mut chars = [0u16; 4];
            // SAFETY: `layout` points to the layout data, which `data` keeps alive; the output
            // buffer holds `chars.len()` units.
            let status = unsafe {
                UCKeyTranslate(
                    layout,
                    code,
                    KEY_ACTION_DOWN,
                    0,
                    keyboard_type,
                    NO_DEAD_KEYS,
                    &mut dead_keys,
                    chars.len(),
                    &mut length,
                    chars.as_mut_ptr(),
                )
            };
            status == 0
                && char::decode_utf16(chars[..length.min(chars.len())].iter().copied())
                    .flatten()
                    .flat_map(char::to_lowercase)
                    .eq([character])
        })
    }

    fn property(&self, key: &CFString) -> Option<CFRetained<CFType>> {
        // SAFETY: valid source and key; the result is borrowed (Get rule), so retain it.
        let value = unsafe { TISGetInputSourceProperty(&self.0, key) };
        // SAFETY: a valid CF object owned by the source.
        NonNull::new(value.cast_mut()).map(|value| unsafe { CFRetained::retain(value) })
    }
}

fn owned(source: *mut CFType) -> Option<Source> {
    // SAFETY: callers pass results of TIS Copy functions, which we now own.
    NonNull::new(source).map(|source| Source(unsafe { CFRetained::from_raw(source) }))
}
