//! The bounded walks over a window's elements: the one that collects its text, and the one that
//! looks for the focused element where the system cannot be asked for it.
//!
//! Ported from `AXWindowTextReader.collectTexts`. Generic over the element type and the
//! function that reads one element, so every system shares it and tests use fake trees.
//! Breadth-first, so the outer layout (usually the most visible content) comes first.

use std::collections::VecDeque;
use std::time::Duration;

/// How much of a window one read may take.
#[derive(Clone, Debug)]
pub(crate) struct Limits {
    pub max_elements: usize,
    pub max_chars: usize,
    pub max_element_chars: usize,
    pub max_depth: usize,
    pub time_budget: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_elements: 2_500,
            max_chars: 60_000,
            max_element_chars: 4_000,
            max_depth: 40,
            time_budget: Duration::from_millis(300),
        }
    }
}

/// What one element holds, as the system's reader reports it.
#[derive(Debug)]
pub(crate) struct Node<E> {
    /// A password field: neither its text nor its children are read.
    pub secure: bool,
    /// Toolbars, menus, menu bars, tab groups: skipped with their children.
    pub chrome: bool,
    pub texts: Vec<String>,
    pub children: Vec<E>,
}

impl<E> Default for Node<E> {
    fn default() -> Self {
        Node { secure: false, chrome: false, texts: Vec::new(), children: Vec::new() }
    }
}

/// The text found, in reading order, with counts for logs.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Collected {
    pub texts: Vec<String>,
    pub visited: usize,
    pub chars: usize,
    /// A limit cut the walk short.
    pub stopped_early: bool,
}

/// Walks from `root`, reading each element with `node` (`None` when it cannot be read) until
/// the tree or a limit runs out. `elapsed` is the time since the walk started.
pub(crate) fn collect_texts<E>(
    root: E,
    limits: &Limits,
    mut elapsed: impl FnMut() -> Duration,
    mut node: impl FnMut(&E) -> Option<Node<E>>,
) -> Collected {
    let mut result = Collected::default();
    let mut queue = VecDeque::from([(root, 0)]);
    while let Some((element, depth)) = queue.pop_front() {
        if result.visited >= limits.max_elements || result.chars >= limits.max_chars || elapsed() >= limits.time_budget
        {
            result.stopped_early = true;
            break;
        }
        result.visited += 1;
        let Some(info) = node(&element) else { continue };
        if info.secure || info.chrome {
            continue;
        }
        for text in &info.texts {
            let room = limits.max_element_chars.min(limits.max_chars - result.chars);
            let clipped = clip(text.trim(), room);
            if clipped.is_empty() {
                continue;
            }
            result.chars += clipped.chars().count();
            result.texts.push(clipped.to_owned());
        }
        if depth < limits.max_depth {
            // Queue no more than could still be visited.
            let room = limits.max_elements.saturating_sub(result.visited + queue.len());
            if info.children.len() > room {
                result.stopped_early = true;
            }
            queue.extend(info.children.into_iter().take(room).map(|child| (child, depth + 1)));
        }
    }
    result
}

/// What [`find`] is told about an element.
#[cfg(any(target_os = "linux", test))]
pub(crate) enum Look<E> {
    Found,
    /// Not this one; these are inside it.
    Inside(Vec<E>),
}

/// The first element inside `root` that `look` says is the one, within the same limits. Depth
/// first: what is looked for is far down, and the first way down that is open mostly leads there.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn find<E>(
    root: E,
    limits: &Limits,
    mut elapsed: impl FnMut() -> Duration,
    mut look: impl FnMut(&E) -> Look<E>,
) -> Option<E> {
    let mut stack = vec![(root, 0)];
    let mut visited = 0;
    while let Some((element, depth)) = stack.pop() {
        if visited >= limits.max_elements || elapsed() >= limits.time_budget {
            return None;
        }
        visited += 1;
        match look(&element) {
            Look::Found => return Some(element),
            Look::Inside(children) if depth < limits.max_depth => {
                stack.extend(children.into_iter().rev().map(|child| (child, depth + 1)));
            }
            Look::Inside(_) => {}
        }
    }
    None
}

/// The first `max` characters of `text`.
pub(crate) fn clip(text: &str, max: usize) -> &str {
    match text.char_indices().nth(max) {
        Some((end, _)) => &text[..end],
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Default)]
    struct Fake {
        role: &'static str,
        texts: Vec<&'static str>,
        children: Vec<Fake>,
    }

    fn text(value: &'static str) -> Fake {
        Fake { role: "text", texts: vec![value], children: vec![] }
    }

    fn group(children: Vec<Fake>) -> Fake {
        Fake { role: "group", texts: vec![], children }
    }

    fn read(element: &Fake) -> Option<Node<Fake>> {
        Some(Node {
            secure: element.role == "secure",
            chrome: element.role == "toolbar",
            texts: element.texts.iter().map(|t| t.to_string()).collect(),
            children: element.children.clone(),
        })
    }

    fn collect(root: Fake, limits: &Limits) -> Collected {
        collect_texts(root, limits, || Duration::ZERO, read)
    }

    #[test]
    fn reads_breadth_first_and_skips_secure_fields_and_chrome() {
        let window = group(vec![
            Fake { role: "toolbar", texts: vec![], children: vec![text("File Edit View")] },
            group(vec![text("Restart Redis after the K8s rollout")]),
            text("Deploy the useEffect hook to staging"),
            Fake { role: "secure", texts: vec!["hunter2-secret"], children: vec![] },
        ]);
        let collected = collect(window, &Limits::default());
        assert_eq!(collected.texts, ["Deploy the useEffect hook to staging", "Restart Redis after the K8s rollout"]);
        assert!(!collected.stopped_early);
    }

    #[test]
    fn stops_at_the_element_limit() {
        let wide = group((0..50).map(|_| text("row text")).collect());
        let limits = Limits { max_elements: 10, ..Limits::default() };
        let collected = collect(wide, &limits);
        assert_eq!(collected.visited, 10);
        assert!(collected.stopped_early);
    }

    #[test]
    fn stops_at_the_character_limit() {
        let wide = group((0..50).map(|_| text("row 12 text")).collect());
        let limits = Limits { max_chars: 25, ..Limits::default() };
        let collected = collect(wide, &limits);
        assert_eq!(collected.chars, 25);
        assert_eq!(collected.texts.concat().chars().count(), 25);
        assert!(collected.stopped_early);
    }

    #[test]
    fn stops_when_time_runs_out() {
        let wide = group((0..50).map(|_| text("row")).collect());
        let mut clock = Duration::ZERO;
        let collected = collect_texts(
            wide,
            &Limits::default(),
            || {
                clock += Duration::from_millis(50);
                clock
            },
            read,
        );
        assert!(collected.stopped_early);
        assert!(collected.visited < 10);
    }

    #[test]
    fn clips_long_elements_and_drops_blank_ones() {
        let root = group(vec![text("  "), text("abcdefgh")]);
        let limits = Limits { max_element_chars: 3, ..Limits::default() };
        assert_eq!(collect(root, &limits).texts, ["abc"]);
    }

    #[test]
    fn does_not_go_deeper_than_the_depth_limit() {
        let deep = group(vec![group(vec![group(vec![text("too deep")])]), text("shallow")]);
        let limits = Limits { max_depth: 2, ..Limits::default() };
        assert_eq!(collect(deep, &limits).texts, ["shallow"]);
    }

    #[test]
    fn unreadable_elements_are_skipped() {
        let root = group(vec![text("kept"), Fake { role: "gone", ..Fake::default() }]);
        let collected = collect_texts(
            root,
            &Limits::default(),
            || Duration::ZERO,
            |element| {
                if element.role == "gone" { None } else { read(element) }
            },
        );
        assert_eq!(collected.texts, ["kept"]);
        assert_eq!(collected.visited, 3);
    }

    fn find_in(root: Fake, limits: &Limits) -> (Option<Fake>, usize) {
        let mut looked = 0;
        let found = find(
            root,
            limits,
            || Duration::ZERO,
            |element| {
                looked += 1;
                if element.role == "focused" { Look::Found } else { Look::Inside(element.children.clone()) }
            },
        );
        (found, looked)
    }

    #[test]
    fn finds_the_one_element_and_stops_there() {
        let focused = Fake { role: "focused", texts: vec!["here"], children: vec![] };
        let window = group(vec![text("title"), group(vec![text("list"), group(vec![focused])]), text("status")]);
        let (found, looked) = find_in(window, &Limits::default());
        assert_eq!(found.unwrap().texts, ["here"]);
        assert_eq!(looked, 6, "everything before it, and nothing after");
    }

    #[test]
    fn gives_up_looking_at_the_limits() {
        let focused = || Fake { role: "focused", ..Fake::default() };
        let wide = group((0..50).map(|_| text("row")).chain([focused()]).collect());
        let (found, looked) = find_in(wide, &Limits { max_elements: 10, ..Limits::default() });
        assert!(found.is_none() && looked == 10);
        let deep = group(vec![group(vec![focused()])]);
        assert!(find_in(deep.clone(), &Limits { max_depth: 1, ..Limits::default() }).0.is_none());
        assert!(find_in(deep.clone(), &Limits { max_depth: 2, ..Limits::default() }).0.is_some());
        let late = find(deep, &Limits::default(), || Duration::from_secs(1), |_| Look::Found);
        assert!(late.is_none());
    }

    #[test]
    fn clip_counts_characters_not_bytes() {
        assert_eq!(clip("道可道非常道", 2), "道可");
        assert_eq!(clip("ab", 5), "ab");
    }
}
