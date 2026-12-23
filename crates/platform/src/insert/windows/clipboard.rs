//! The Windows clipboard through Win32: save every format that is plain memory, put text on
//! it, and tell from the sequence number whether anything was copied since.

use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardSequenceNumber, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::core::{PCWSTR, w};

use crate::insert::Purpose;

/// With anything in this format on it, the clipboard goes neither into the history (Win+V) nor to
/// the user's other devices.
const NOT_FOR_HISTORY: PCWSTR = w!("ExcludeClipboardContentFromMonitorProcessing");

/// What the clipboard held: (format, bytes) pairs.
pub(in crate::insert) struct SavedClipboard {
    formats: Vec<(u32, Vec<u8>)>,
    /// The sequence number that went with it.
    number: u32,
}

/// The clipboard's sequence number right after our write.
pub(in crate::insert) struct Mark(u32);

/// `None` when another app keeps the clipboard to itself.
pub(in crate::insert) fn save_clipboard() -> Option<SavedClipboard> {
    let mut formats = Vec::new();
    let _open = Open::new()?;
    let mut format = 0;
    loop {
        // SAFETY: the clipboard is open on this thread.
        format = unsafe { EnumClipboardFormats(format) };
        if format == 0 {
            break;
        }
        if !is_memory_format(format) {
            continue;
        }
        // SAFETY: the clipboard is open; the handle of a memory format is an HGLOBAL.
        if let Ok(handle) = unsafe { GetClipboardData(format) }
            && let Some(bytes) = copy_out(HGLOBAL(handle.0))
        {
            formats.push((format, bytes));
        }
    }
    // SAFETY: no arguments.
    Some(SavedClipboard { formats, number: unsafe { GetClipboardSequenceNumber() } })
}

impl SavedClipboard {
    /// Nothing was copied since.
    pub(in crate::insert) fn is_current(&self) -> bool {
        holds(&Mark(self.number))
    }

    pub(in crate::insert) fn restore(self) {
        let Some(_open) = Open::new() else {
            log::warn!("clipboard: busy, could not put back what it held");
            return;
        };
        // SAFETY: the clipboard is open on this thread.
        let _ = unsafe { EmptyClipboard() };
        for (format, bytes) in &self.formats {
            set(*format, bytes);
        }
    }
}

pub(in crate::insert) fn put_text(text: &str, purpose: Purpose) -> Result<Mark, String> {
    let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let bytes: Vec<u8> = units.iter().flat_map(|unit| unit.to_ne_bytes()).collect();
    {
        let _open = Open::new().ok_or("the clipboard is busy")?;
        // SAFETY: the clipboard is open on this thread.
        unsafe { EmptyClipboard() }.map_err(|e| format!("cannot empty the clipboard: {e}"))?;
        if !set(u32::from(CF_UNICODETEXT.0), &bytes) {
            return Err("the clipboard refused the text".into());
        }
        if purpose == Purpose::Paste {
            // SAFETY: the name is a valid wide string.
            let format = unsafe { RegisterClipboardFormatW(NOT_FOR_HISTORY) };
            if format == 0 || !set(format, &[0]) {
                log::warn!("clipboard: the text may be listed in the clipboard history");
            }
        }
    }
    // SAFETY: no arguments.
    Ok(Mark(unsafe { GetClipboardSequenceNumber() }))
}

/// Nothing was copied since our write.
pub(in crate::insert) fn holds(mark: &Mark) -> bool {
    // SAFETY: no arguments.
    unsafe { GetClipboardSequenceNumber() == mark.0 }
}

/// Bitmaps, metafiles, palettes, owner-drawn and private formats hold handles that are not
/// plain memory; they are skipped. A bitmap still comes back through its DIB format.
fn is_memory_format(format: u32) -> bool {
    const HANDLE_FORMATS: [u32; 8] = [2, 3, 9, 14, 0x80, 0x82, 0x83, 0x8E];
    !HANDLE_FORMATS.contains(&format) && !(0x200..=0x3FF).contains(&format)
}

fn copy_out(memory: HGLOBAL) -> Option<Vec<u8>> {
    // SAFETY: `memory` is a clipboard HGLOBAL; it is locked while read and unlocked after.
    unsafe {
        let size = GlobalSize(memory);
        let data = GlobalLock(memory);
        if data.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(data.cast::<u8>(), size).to_vec();
        let _ = GlobalUnlock(memory);
        Some(bytes)
    }
}

/// Puts `bytes` on the open clipboard as `format`; the clipboard then owns the memory.
fn set(format: u32, bytes: &[u8]) -> bool {
    // SAFETY: the memory is allocated, filled while locked, and handed to the clipboard, or
    // freed if the clipboard refuses it.
    unsafe {
        let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)) else {
            return false;
        };
        let data = GlobalLock(memory);
        if data.is_null() {
            let _ = GlobalFree(Some(memory));
            return false;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), data.cast::<u8>(), bytes.len());
        let _ = GlobalUnlock(memory);
        if SetClipboardData(format, Some(HANDLE(memory.0))).is_err() {
            let _ = GlobalFree(Some(memory));
            return false;
        }
        true
    }
}

/// The clipboard, open on this thread until dropped. Another app may hold it for a moment,
/// so opening retries briefly.
struct Open;

impl Open {
    fn new() -> Option<Open> {
        for _ in 0..10 {
            // SAFETY: no owner window; closed in Drop.
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Some(Open);
            }
            thread::sleep(Duration::from_millis(10));
        }
        None
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: opened by this thread in `new`.
        let _ = unsafe { CloseClipboard() };
    }
}
