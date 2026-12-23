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
/// Command held, as `UCKeyTranslate` wants it: Carbon's `cmdKey`, shifted right by eight.
const COMMAND: u32 = 1;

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

    /// The virtual key code that means Command and `character` in this layout, if any.
    pub fn key_code_with_command(&self, character: char) -> Option<u16> {
        // SAFETY: the key is the exported TIS constant.
        let data = self.property(unsafe { kTISPropertyUnicodeKeyLayoutData })?;
        let data = data.downcast_ref::<CFData>()?;
        // SAFETY: no arguments.
        let keyboard_type = u32::from(unsafe { LMGetKbdType() });
        // SAFETY: `data` is a keyboard layout and stays alive.
        unsafe { key_code(data.byte_ptr().cast(), keyboard_type, character) }
    }

    fn property(&self, key: &CFString) -> Option<CFRetained<CFType>> {
        // SAFETY: valid source and key; the result is borrowed (Get rule), so retain it.
        let value = unsafe { TISGetInputSourceProperty(&self.0, key) };
        // SAFETY: a valid CF object owned by the source.
        NonNull::new(value.cast_mut()).map(|value| unsafe { CFRetained::retain(value) })
    }
}

/// The key that types `character` with Command held: some layouts move the letters then, such as
/// "Dvorak – QWERTY ⌘". Else the one that types it alone.
///
/// # Safety
/// `layout` points to a keyboard layout (`UCKeyboardLayout`).
unsafe fn key_code(layout: *const c_void, keyboard_type: u32, character: char) -> Option<u16> {
    // SAFETY: the caller's promise.
    let types_it = |code, held| unsafe { typed(layout, keyboard_type, code, held) } == [character];
    [COMMAND, 0].into_iter().find_map(|held| (0..128).find(|&code| types_it(code, held)))
}

/// What a key types with the modifiers `held`, in lower case.
///
/// # Safety
/// As for [`key_code`].
unsafe fn typed(layout: *const c_void, keyboard_type: u32, code: u16, held: u32) -> Vec<char> {
    let mut dead_keys = 0u32;
    let mut length = 0usize;
    let mut chars = [0u16; 4];
    // SAFETY: `layout` is the caller's promise; the output buffer holds `chars.len()` units.
    let status = unsafe {
        UCKeyTranslate(
            layout,
            code,
            KEY_ACTION_DOWN,
            held,
            keyboard_type,
            NO_DEAD_KEYS,
            &mut dead_keys,
            chars.len(),
            &mut length,
            chars.as_mut_ptr(),
        )
    };
    let length = if status == 0 { length.min(chars.len()) } else { 0 };
    char::decode_utf16(chars[..length].iter().copied()).flatten().flat_map(char::to_lowercase).collect()
}

fn owned(source: *mut CFType) -> Option<Source> {
    // SAFETY: callers pass results of TIS Copy functions, which we now own.
    NonNull::new(source).map(|source| Source(unsafe { CFRetained::from_raw(source) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A layout in the system's own format (`UCKeyboardLayout` in UnicodeUtilities.h) with two
    /// tables of what each key types: one with Command held, one without.
    fn layout(alone: &[(usize, char)], with_command: &[(usize, char)]) -> Vec<u32> {
        const KEYS: usize = 128;
        const HEADER: usize = 40;
        const MODIFIERS: usize = HEADER;
        const INDEX: usize = MODIFIERS + 12;
        const TABLES: usize = INDEX + 16;
        let mut bytes: Vec<u8> = Vec::new();
        let put16 = |bytes: &mut Vec<u8>, value: u16| bytes.extend(value.to_ne_bytes());
        let put32 = |bytes: &mut Vec<u8>, value: usize| bytes.extend((value as u32).to_ne_bytes());
        // the header, with one entry for every keyboard type
        put16(&mut bytes, 0x1002);
        put16(&mut bytes, 0);
        put32(&mut bytes, 0); // no feature info
        put32(&mut bytes, 1);
        for value in [0, 1_000, MODIFIERS, INDEX, 0, 0, 0] {
            put32(&mut bytes, value);
        }
        // which table goes with which modifiers: the second with Command, the first without
        put16(&mut bytes, 0x3001);
        put16(&mut bytes, 0);
        put32(&mut bytes, 2);
        bytes.extend([0, 1, 0, 0]);
        // where the tables are
        put16(&mut bytes, 0x4001);
        put16(&mut bytes, KEYS as u16);
        put32(&mut bytes, 2);
        put32(&mut bytes, TABLES);
        put32(&mut bytes, TABLES + KEYS * 2);
        for typed in [alone, with_command] {
            for key in 0..KEYS {
                let character = typed.iter().find(|(code, _)| *code == key).map_or(0xFFFF, |(_, c)| *c as u16);
                put16(&mut bytes, character);
            }
        }
        // whole words, for the alignment the format asks for
        bytes.as_chunks().0.iter().map(|word| u32::from_ne_bytes(*word)).collect()
    }

    fn key_for(layout: &[u32], character: char) -> Option<u16> {
        // SAFETY: made in the format above, and alive.
        unsafe { key_code(layout.as_ptr().cast(), 0, character) }
    }

    #[test]
    fn a_layout_that_changes_with_command_is_asked_with_command() {
        // "Dvorak – QWERTY ⌘": key 9 types k, and is V of ⌘V; key 47 types v
        let dvorak_qwerty = layout(&[(9, 'k'), (47, 'v')], &[(9, 'v'), (47, '.')]);
        assert_eq!(key_for(&dvorak_qwerty, 'v'), Some(9));
        let dvorak = layout(&[(9, 'k'), (47, 'v')], &[(9, 'k'), (47, 'v')]);
        assert_eq!(key_for(&dvorak, 'v'), Some(47));
    }

    #[test]
    fn a_layout_that_says_nothing_about_command_is_asked_without() {
        let silent = layout(&[(9, 'V')], &[]);
        assert_eq!(key_for(&silent, 'v'), Some(9));
        assert_eq!(key_for(&silent, 'c'), None);
    }
}
