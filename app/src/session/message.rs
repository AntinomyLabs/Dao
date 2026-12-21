//! What the capsule says after a dictation that did not go as planned: which step, what came of
//! it, and why. The capsule words it in the interface language and says where to fix it, so a
//! problem is found by its step ("recognition", "cleanup"), not by a service's name.

use serde::Serialize;

/// Field names match `CapsuleMessage` in ui/shared/api.ts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub step: Step,
    pub cause: Cause,
    /// The service's or our own words in English, for causes the capsule has no words for.
    pub detail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    /// Recognition failed: nothing was typed.
    Recognition,
    /// Dictate's cleanup did not run: the text was typed as recognized.
    Cleanup,
    /// Recognition heard no speech.
    NoSpeech,
    /// No field to type into: the text is on the clipboard.
    Copied,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Cause {
    NoKey,
    KeyRejected,
    /// An OpenRouter key saved for another service.
    OpenrouterKey,
    NoCredits,
    SpendingLimit,
    /// The key may not use the chosen model.
    ModelNotAllowed,
    /// Every provider of the model may train on what it is sent, which Dao refuses.
    MayTrain,
    /// No model chosen, or the service has no such model.
    NoModel,
    /// The note on online services was not read yet.
    Notice,
    Timeout,
    Network,
    /// See `detail`.
    Other,
    /// The step says it all.
    None,
}

impl Message {
    pub fn new(step: Step, detail: &str) -> Self {
        Self { step, cause: cause_of(detail), detail: detail.to_owned() }
    }

    pub fn plain(step: Step) -> Self {
        Self { step, cause: Cause::None, detail: String::new() }
    }
}

/// Reads the cause from the reasons `cloud` and `speech` give (see `cloud::failure`).
fn cause_of(detail: &str) -> Cause {
    let detail = detail.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| detail.contains(word));
    if has(&["openrouter key"]) {
        Cause::OpenrouterKey
    } else if has(&["no api key", "needs an api key"]) {
        Cause::NoKey
    } else if has(&["key rejected"]) {
        Cause::KeyRejected
    } else if has(&["no credits"]) {
        Cause::NoCredits
    } else if has(&["spending limit"]) {
        Cause::SpendingLimit
    } else if has(&["can't use this model"]) {
        Cause::ModelNotAllowed
    } else if has(&["may train"]) {
        Cause::MayTrain
    } else if has(&["no model", "model not found", "has no model"]) {
        Cause::NoModel
    } else if has(&["online services"]) {
        Cause::Notice
    } else if has(&["timed out"]) {
        Cause::Timeout
    } else if has(&["network error"]) {
        Cause::Network
    } else {
        Cause::Other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cause_is_read_from_the_reasons_given() {
        let cause = |detail| Message::new(Step::Cleanup, detail).cause;
        assert_eq!(cause("this is an OpenRouter key; Vercel AI Gateway needs its own"), Cause::OpenrouterKey);
        assert_eq!(cause("no API key"), Cause::NoKey);
        assert_eq!(cause("API key rejected"), Cause::KeyRejected);
        assert_eq!(cause("no credits left"), Cause::NoCredits);
        assert_eq!(cause("key spending limit reached"), Cause::SpendingLimit);
        assert_eq!(cause("key can't use this model"), Cause::ModelNotAllowed);
        assert_eq!(cause("only providers that may train on it serve this model"), Cause::MayTrain);
        assert_eq!(cause("OpenRouter has no model “x/y”"), Cause::NoModel);
        assert_eq!(cause("Read the note on online services in Settings first"), Cause::Notice);
        assert_eq!(cause("timed out"), Cause::Timeout);
        assert_eq!(cause("network error"), Cause::Network);
        assert_eq!(cause("HTTP 503: overloaded"), Cause::Other);
    }

    #[test]
    fn it_reaches_the_capsule_as_named_fields() {
        let json = serde_json::to_value(Message::new(Step::Recognition, "API key rejected")).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"step": "recognition", "cause": "keyRejected", "detail": "API key rejected"})
        );
    }
}
