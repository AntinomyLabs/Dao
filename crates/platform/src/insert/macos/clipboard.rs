//! The general pasteboard: save every item in every format, put text on it, and tell whether
//! it still holds that text.
//!
//! All of it runs on the main thread: reading data another app promised but has not yet
//! provided is only safe there.

use std::sync::atomic::{AtomicU64, Ordering};

use dispatch2::run_on_main;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{NSPasteboard, NSPasteboardItem, NSPasteboardTypeString, NSPasteboardWriting};
use objc2_foundation::{NSArray, NSData, NSString};

/// Marks text this app put on the pasteboard, with a token unique to one insertion.
const SESSION_TYPE: &str = "app.dao.session";

/// What the pasteboard held: each item's data by type, as plain bytes so it can wait on
/// another thread.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::insert) struct SavedClipboard {
    items: Vec<Vec<(String, Vec<u8>)>>,
}

/// Identifies one write of ours.
pub(in crate::insert) struct Mark {
    change_count: isize,
    token: String,
}

pub(in crate::insert) fn save_clipboard() -> SavedClipboard {
    run_on_main(|_| save(&NSPasteboard::generalPasteboard()))
}

pub(in crate::insert) fn put_text(text: &str) -> Result<Mark, String> {
    run_on_main(|_| put(&NSPasteboard::generalPasteboard(), text))
}

/// Nothing was copied since our write, so restoring will not lose the user's copy.
pub(in crate::insert) fn holds(mark: &Mark) -> bool {
    run_on_main(|_| still_holds(&NSPasteboard::generalPasteboard(), mark))
}

impl SavedClipboard {
    pub(in crate::insert) fn restore(self) {
        run_on_main(|_| self.restore_to(&NSPasteboard::generalPasteboard()));
    }

    fn restore_to(&self, board: &NSPasteboard) {
        board.clearContents();
        if self.items.is_empty() {
            return;
        }
        let items: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = self
            .items
            .iter()
            .map(|types| {
                let item = NSPasteboardItem::new();
                for (kind, bytes) in types {
                    item.setData_forType(&NSData::with_bytes(bytes), &NSString::from_str(kind));
                }
                ProtocolObject::from_retained(item)
            })
            .collect();
        if !board.writeObjects(&NSArray::from_retained_slice(&items)) {
            log::warn!("clipboard: could not put back what it held");
        }
    }
}

fn save(board: &NSPasteboard) -> SavedClipboard {
    let items = board.pasteboardItems().map(|items| items.to_vec()).unwrap_or_default();
    let items = items
        .iter()
        .map(|item| {
            item.types().iter().filter_map(|kind| Some((kind.to_string(), item.dataForType(&kind)?.to_vec()))).collect()
        })
        .collect();
    SavedClipboard { items }
}

fn put(board: &NSPasteboard, text: &str) -> Result<Mark, String> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let token = format!("{}-{}", std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed));
    board.clearContents();
    // SAFETY: NSPasteboardTypeString is a constant exported by AppKit.
    let string_type = unsafe { NSPasteboardTypeString };
    let written = board.setString_forType(&NSString::from_str(text), string_type)
        && board.setString_forType(&NSString::from_str(&token), &NSString::from_str(SESSION_TYPE));
    if !written {
        return Err("the clipboard refused the text".into());
    }
    Ok(Mark { change_count: board.changeCount(), token })
}

fn still_holds(board: &NSPasteboard, mark: &Mark) -> bool {
    board.changeCount() == mark.change_count
        && board.stringForType(&NSString::from_str(SESSION_TYPE)).is_some_and(|token| token.to_string() == mark.token)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A private pasteboard, so the tests never touch the user's clipboard.
    fn private_board() -> Retained<NSPasteboard> {
        NSPasteboard::pasteboardWithUniqueName()
    }

    fn item(types: &[(&str, &[u8])]) -> Retained<ProtocolObject<dyn NSPasteboardWriting>> {
        let item = NSPasteboardItem::new();
        for (kind, bytes) in types {
            item.setData_forType(&NSData::with_bytes(bytes), &NSString::from_str(kind));
        }
        ProtocolObject::from_retained(item)
    }

    #[test]
    fn restores_every_item_and_format_after_a_paste() {
        let board = private_board();
        board.clearContents();
        let items = [
            item(&[("public.utf8-plain-text", b"first"), ("public.rtf", b"{\\rtf1 first}")]),
            item(&[("public.png", &[0x89, b'P', b'N', b'G'])]),
        ];
        assert!(board.writeObjects(&NSArray::from_retained_slice(&items)));
        let before = save(&board);
        assert_eq!(before.items.len(), 2);

        let mark = put(&board, "dictated text").unwrap();
        assert!(still_holds(&board, &mark));
        assert_eq!(save(&board).items.len(), 1);

        before.restore_to(&board);
        assert_eq!(save(&board), before);
        assert!(!still_holds(&board, &mark));
    }

    #[test]
    fn a_copy_made_meanwhile_is_not_overwritten() {
        let board = private_board();
        let mark = put(&board, "dictated text").unwrap();
        board.clearContents();
        board.setString_forType(&NSString::from_str("copied by the user"), unsafe { NSPasteboardTypeString });
        assert!(!still_holds(&board, &mark));
    }

    #[test]
    fn an_empty_clipboard_restores_empty() {
        let board = private_board();
        board.clearContents();
        let empty = save(&board);
        put(&board, "dictated text").unwrap();
        empty.restore_to(&board);
        assert!(save(&board).items.is_empty());
    }
}
