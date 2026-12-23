//! Which field a text goes into: the user may have moved on while speaking, or since.

use std::cell::LazyCell;

use platform::focus::{self, FocusTarget};
use platform::insert;

use super::take::Take;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    /// The field focused when recording started.
    AtStart,
    /// The one focused when they finished speaking.
    AtEnd,
    /// What is in front now, whether or not it takes text.
    Now,
}

/// Where the text of `take` goes; `None` when no place is left. `overlaps`: another dictation was
/// under way meanwhile.
pub(super) fn place_for(take: &Take, overlaps: bool) -> Option<FocusTarget> {
    let (start, end) = (take.capture.target.as_ref(), take.at_end());
    let now = LazyCell::new(|| insert::settled_focus().filter(|now| !now.is_own_app()));
    let place = choose(overlaps, |place| match place {
        Place::AtStart => start.is_some_and(focus::is_editable),
        Place::AtEnd => end.is_some_and(focus::is_editable),
        Place::Now => now.as_ref().is_some_and(|now| now.editable),
    });
    match place {
        Place::AtStart => start.cloned(),
        Place::AtEnd => end.cloned(),
        Place::Now => {
            let spoken_in = end.or(start).map(|spoken_in| spoken_in.pid);
            now.clone().filter(|now| may_go_to_front(overlaps, spoken_in, now.pid))
        }
    }
}

/// The field focused now if it takes text, else the one from the start if it still does. With
/// other dictations under way the field focused now may be meant for one of those, so the two
/// this one was spoken in come first. Asks `takes_text` only as far as needed: the answer comes
/// from another app.
fn choose(overlaps: bool, takes_text: impl Fn(Place) -> bool) -> Place {
    let order: &[Place] =
        if overlaps { &[Place::AtEnd, Place::AtStart, Place::Now] } else { &[Place::Now, Place::AtStart] };
    order.iter().copied().find(|&place| takes_text(place)).unwrap_or(Place::Now)
}

/// With both fields of an overlapping dictation gone, what is in front will do only in the app it
/// was spoken in, which may have drawn the same field anew. Two replies must not end up in one chat.
fn may_go_to_front(overlaps: bool, spoken_in: Option<u32>, front: u32) -> bool {
    !overlaps || spoken_in.is_none_or(|app| app == front)
}

#[cfg(test)]
mod tests {
    use super::Place::*;
    use super::*;

    fn with(overlaps: bool, take_text: &[Place]) -> Place {
        choose(overlaps, |place| take_text.contains(&place))
    }

    #[test]
    fn a_text_goes_where_the_user_is() {
        assert_eq!(with(false, &[AtStart, AtEnd, Now]), Now);
        assert_eq!(with(false, &[AtStart, AtEnd]), AtStart);
        assert_eq!(with(false, &[]), Now, "some fields do not say that they take text");
    }

    #[test]
    fn with_another_dictation_under_way_it_goes_where_it_was_spoken() {
        assert_eq!(with(true, &[AtStart, AtEnd, Now]), AtEnd);
        assert_eq!(with(true, &[AtStart, Now]), AtStart, "the field focused now may be meant for the other one");
        assert_eq!(with(true, &[Now]), Now);
        assert_eq!(with(true, &[]), Now);
    }

    #[test]
    fn it_does_not_follow_the_user_into_the_app_of_another_dictation() {
        assert!(!may_go_to_front(true, Some(1), 2));
        assert!(may_go_to_front(true, Some(1), 1) && may_go_to_front(true, None, 2));
        assert!(may_go_to_front(false, Some(1), 2));
    }
}
