//! Ported from ElegantWhisper's DictionaryAndCorrectionTests and WindowTextReaderTests: words
//! taken from the screen, and how hint lists are merged.

use dictation::terms::{self, WINDOW_TERM_LIMIT, focused_terms, redact_private_text, window_terms};
use dictation::{RECOGNITION_HINT_LIMIT, VOCABULARY_HINT_LIMIT, recognition_hints, vocabulary_hints};

fn strings(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

// Terms from the screen

#[test]
fn focused_term_extractor_keeps_technical_terms_only() {
    let terms = focused_terms(&strings(&[
        "the button 然后 SwiftUI AppKit AXObserver OpenRouter GPT-5.5 dbf5d503 2026-07-05 3.14 1/2 https://example.com/path sk-test ghp_secret user",
    ]));

    for kept in ["SwiftUI", "AppKit", "AXObserver", "OpenRouter", "GPT-5.5", "dbf5d503"] {
        assert!(terms.iter().any(|term| term == kept), "{kept}");
    }
    for dropped in ["the", "button", "user", "example.com/path", "2026-07-05", "3.14", "1/2"] {
        assert!(!terms.iter().any(|term| term == dropped), "{dropped}");
    }
    assert!(!terms.iter().any(|term| term.starts_with("sk-")));
    assert!(!terms.iter().any(|term| term.starts_with("ghp_")));
}

#[test]
fn window_terms_add_capitalized_names_after_technical_terms() {
    let texts = strings(&["Deploy the useEffect hook to staging", "Restart Redis after the K8s rollout"]);
    assert_eq!(focused_terms(&texts), ["useEffect", "K8s"]);

    let mut with_more = texts.clone();
    with_more.push("Ask Redis team".to_owned());
    // "Redis" appears twice, so it comes before the names seen once.
    assert_eq!(window_terms(&with_more, WINDOW_TERM_LIMIT), ["useEffect", "K8s", "Redis", "Deploy", "Restart"]);
    assert_eq!(window_terms(&with_more, 3), ["useEffect", "K8s", "Redis"]);
}

#[test]
fn focused_terms_are_capped_and_kept_once() {
    let text = (0..50).map(|i| format!("Term{i} term{i}")).collect::<Vec<_>>().join(" ");
    let terms = focused_terms(&[text]);
    assert_eq!(terms.len(), terms::FOCUSED_TERM_LIMIT);
    assert_eq!(terms[0], "Term0");
    assert_eq!(terms[1], "Term1");
}

#[test]
fn private_text_is_redacted() {
    assert_eq!(
        redact_private_text("mail dev@example.com or see https://x.dev/p and www.example.com, key sk-abc123."),
        "mail [redacted] or see [redacted] and [redacted] key [redacted]"
    );
    assert_eq!(redact_private_text("my password is hunter2"), "my [redacted] is hunter2");
    assert_eq!(redact_private_text("nothing to hide"), "nothing to hide");
}

// Hints for the language model

#[test]
fn vocabulary_hints_put_the_dictionary_before_focused_terms() {
    let hints = vocabulary_hints(&strings(&["PostgreSQL", "swiftui"]), &strings(&["SwiftUI", "AXObserver"]));

    assert_eq!(hints, ["PostgreSQL", "swiftui", "AXObserver"], "the user's spelling wins");
    assert!(hints.len() <= VOCABULARY_HINT_LIMIT);
}

// Hints for recognition: the dictionary first, then the focused field, then the window.

#[test]
fn recognition_hints_follow_the_order_of_their_sources() {
    let hints = recognition_hints(&strings(&["Mine"]), &strings(&["Focused", " "]), &strings(&["Window", "mine"]), 80);
    assert_eq!(hints, ["Mine", "Focused", "Window"]);
    assert!(hints.len() <= RECOGNITION_HINT_LIMIT);
}

#[test]
fn recognition_hint_limit_keeps_the_dictionary_first() {
    let hints = recognition_hints(&strings(&["UserOnly", "Second"]), &strings(&["Focused"]), &[], 2);
    assert_eq!(hints, ["UserOnly", "Second"]);
}
