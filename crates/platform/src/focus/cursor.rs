//! Which part of a field counts as "around the cursor", in the field's own offsets.
//!
//! Ported from `AXFocusedTextContextReader.cursorText`. Offsets are whatever unit the system's
//! text API counts in (UTF-16 units on macOS, characters on Linux). Windows moves text-range
//! endpoints instead and does not need this.

use std::ops::Range;

use super::Reach;

/// The ranges before and after `selection` to read, given the field's length when known.
/// Without a length nothing after the cursor is read, as reading past the end fails in some
/// apps.
pub(crate) fn ranges_around(
    selection: Range<usize>,
    length: Option<usize>,
    reach: Reach,
) -> (Range<usize>, Range<usize>) {
    let before = selection.start.saturating_sub(reach.before)..selection.start;
    let after_end = length.map_or(selection.end, |length| length.min(selection.end + reach.after).max(selection.end));
    (before, selection.end..after_end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_limits_on_each_side() {
        let (before, after) = ranges_around(1_000..1_005, Some(5_000), super::super::CURSOR_CONTEXT);
        assert_eq!(before, 600..1_000);
        assert_eq!(after, 1_005..1_125);
    }

    #[test]
    fn stops_at_both_ends_of_the_field() {
        let (before, after) = ranges_around(10..10, Some(30), super::super::CURSOR_CONTEXT);
        assert_eq!(before, 0..10);
        assert_eq!(after, 10..30);
    }

    #[test]
    fn reads_nothing_after_without_a_length() {
        let (_, after) = ranges_around(10..12, None, super::super::CURSOR_CONTEXT);
        assert!(after.is_empty());
    }

    #[test]
    fn a_length_shorter_than_the_selection_gives_nothing_after() {
        let (_, after) = ranges_around(10..12, Some(5), super::super::CURSOR_CONTEXT);
        assert!(after.is_empty());
    }
}
