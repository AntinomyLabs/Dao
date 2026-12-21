//! Vocabulary hints: which words to send, and which models refuse them. A refused request costs
//! a round trip, so a model that refused hints gets none for a week.

use std::collections::{BTreeMap, HashSet};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::failure::Failure;

/// Hints, not required words: OpenAI warns that too many make unspoken terms appear.
const MAX_HINTS: usize = 50;
/// Longer terms are rarely words anyone says.
const MAX_HINT_CHARS: usize = 64;
/// After this long a model that refused hints is offered them again, in case it now takes them.
const RETRY_AFTER_SECONDS: u64 = 7 * 24 * 60 * 60;

/// The refusals of every online recognizer in this process. To keep them across launches, save
/// [`HintRefusals::snapshot`] when the app quits and [`HintRefusals::restore`] it at start.
pub static HINT_REFUSALS: HintRefusals = HintRefusals::new();

/// Models that refused hints, as "service/model", with when they did in Unix seconds.
pub struct HintRefusals(Mutex<BTreeMap<String, u64>>);

impl HintRefusals {
    pub(crate) const fn new() -> Self {
        Self(Mutex::new(BTreeMap::new()))
    }

    /// What to save between launches.
    pub fn snapshot(&self) -> BTreeMap<String, u64> {
        self.lock().clone()
    }

    /// Puts back what [`snapshot`](Self::snapshot) gave before.
    pub fn restore(&self, saved: BTreeMap<String, u64>) {
        *self.lock() = saved;
    }

    fn accepts(&self, model: &str, now: u64) -> bool {
        self.lock().get(model).is_none_or(|&at| now.saturating_sub(at) > RETRY_AFTER_SECONDS)
    }

    fn refuse(&self, model: &str, now: u64) {
        self.lock().insert(model.to_owned(), now);
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, u64>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The hints worth sending, most important first: trimmed, without duplicates (ignoring case),
/// without the `<`, `>` and line breaks the services reject, and at most 50.
pub(super) fn select(hints: &[String]) -> Vec<&str> {
    let mut seen = HashSet::new();
    hints
        .iter()
        .map(|hint| hint.trim())
        .filter(|term| {
            !term.is_empty()
                && term.chars().count() <= MAX_HINT_CHARS
                && !term.contains(['<', '>', '\n', '\r'])
                && seen.insert(term.to_lowercase())
        })
        .take(MAX_HINTS)
        .collect()
}

/// Sends with hints, unless there are none or `model` refused them before. When a request with
/// hints is rejected as invalid (HTTP 400), sends it once more without them; if that works, the
/// hints were the problem, and `model` is remembered as refusing them.
pub(super) fn send(
    refusals: &HintRefusals,
    model: &str,
    offered: bool,
    mut send: impl FnMut(bool) -> Result<String, Failure>,
) -> Result<String, Failure> {
    let now = unix_now();
    if !offered || !refusals.accepts(model, now) {
        return send(false);
    }
    match send(true) {
        Err(Failure::Status(400, _)) => {
            log::info!("{model} rejected a request with hints; sending it again without them");
            let text = send(false)?;
            refusals.refuse(model, now);
            log::info!("{model} refuses hints; sending none for a week");
            Ok(text)
        }
        result => result,
    }
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODEL: &str = "openrouter/openai/gpt-transcribe";

    /// Sends with hints offered, answering each attempt with the next of `answers`. Returns the
    /// result and, for each attempt, whether it carried hints.
    fn run(refusals: &HintRefusals, answers: Vec<Result<&str, Failure>>) -> (Result<String, Failure>, Vec<bool>) {
        let mut answers = answers.into_iter();
        let mut attempts = Vec::new();
        let result = send(refusals, MODEL, true, |hints| {
            attempts.push(hints);
            answers.next().expect("an answer for each attempt").map(str::to_owned)
        });
        (result, attempts)
    }

    fn rejected() -> Failure {
        Failure::Status(400, "keyterms not supported for this model".into())
    }

    #[test]
    fn hints_are_cleaned_deduplicated_and_capped() {
        let long = "x".repeat(MAX_HINT_CHARS + 1);
        let mut raw: Vec<String> =
            ["Redis", "redis", "  GitHub ", "<script>", "two\nlines", "", long.as_str()].map(String::from).into();
        raw.extend((0..80).map(|i| format!("Term{i}")));
        let hints = select(&raw);
        assert_eq!(hints[..3], ["Redis", "GitHub", "Term0"]);
        assert_eq!(hints.len(), MAX_HINTS);
    }

    #[test]
    fn rejected_hints_are_retried_without_them_and_remembered() {
        let refusals = HintRefusals::new();
        let (result, attempts) = run(&refusals, vec![Err(rejected()), Ok("first")]);
        assert_eq!((result, attempts), (Ok("first".into()), vec![true, false]));
        assert!(!refusals.accepts(MODEL, unix_now()));
        assert!(refusals.accepts("openrouter/qwen/qwen3-asr-1.7b", unix_now()), "only that model");

        let (result, attempts) = run(&refusals, vec![Ok("second")]);
        assert_eq!((result, attempts), (Ok("second".into()), vec![false]), "one request from then on");
    }

    #[test]
    fn other_failures_are_not_retried() {
        let refusals = HintRefusals::new();
        let (result, attempts) = run(&refusals, vec![Err(Failure::Status(401, String::new()))]);
        assert_eq!((result, attempts), (Err(Failure::Status(401, String::new())), vec![true]));
        assert!(refusals.accepts(MODEL, unix_now()));
    }

    #[test]
    fn a_model_is_not_blamed_when_the_retry_fails_too() {
        let refusals = HintRefusals::new();
        let (result, attempts) = run(&refusals, vec![Err(rejected()), Err(rejected())]);
        assert_eq!((result, attempts), (Err(rejected()), vec![true, false]));
        assert!(refusals.accepts(MODEL, unix_now()));
    }

    #[test]
    fn without_hints_there_is_nothing_to_retry() {
        let refusals = HintRefusals::new();
        let mut attempts = Vec::new();
        let result = send(&refusals, MODEL, false, |hints| {
            attempts.push(hints);
            Err(rejected())
        });
        assert_eq!((result, attempts), (Err(rejected()), vec![false]));
    }

    #[test]
    fn refusals_expire_and_survive_a_restart() {
        let refusals = HintRefusals::new();
        let at = 1_000_000;
        refusals.refuse(MODEL, at);
        assert!(!refusals.accepts(MODEL, at + 60));
        assert!(refusals.accepts(MODEL, at + RETRY_AFTER_SECONDS + 1));

        let restarted = HintRefusals::new();
        restarted.restore(refusals.snapshot());
        assert!(!restarted.accepts(MODEL, at + 60));
    }
}
