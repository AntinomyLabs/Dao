//! What the capsule says after a dictation that did not go as planned: which step, what came of
//! it, why, and the button that puts it right. The capsule words it in the interface language
//! and says where to fix it, so a problem is found by its step ("recognition", "cleanup"), not
//! by a service's name. It also says when the tray's menu copied a text, which nothing else shows.

use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Field names match `CapsuleMessage` in ui/shared/api.ts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub step: Step,
    #[serde(flatten)]
    pub why: Why,
    pub button: Option<Button>,
    /// The recording is in History, where it can be recognized again at any time.
    pub saved: bool,
}

/// Why a step failed. Kept with a failed dictation in History too.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Why {
    pub cause: Cause,
    /// The service's or our own words in English, for causes the capsule has no words for.
    pub detail: String,
}

/// The button next to the message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Button {
    /// Brings back what was just cancelled.
    Undo,
    /// Recognizes the same recording again.
    Retry,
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
    /// It was sent to something that does not look like a text field, so it was copied as well.
    MaybeTyped,
    /// The text could be neither typed nor copied.
    NotTyped,
    /// The user cancelled.
    Cancelled,
    /// The microphone could not be opened: nothing was recorded.
    Microphone,
    /// The microphone was open and gave no sound at all.
    Silent,
    /// It went away in the middle, so words may be missing from the text.
    Interrupted,
    /// A rewrite was asked for with no text selected.
    NothingSelected,
    /// More text is selected than is rewritten at once.
    SelectionTooLong,
    /// A rewrite was asked for while a dictation is still to be typed, which could go over the
    /// selection.
    StillTyping,
    /// The language model did not rewrite the selection, which is as it was.
    Rewrite,
    /// It saw nothing to change, or no way to do what was said.
    Unchanged,
    /// The rewritten text could not take the selection's place: it is on the clipboard.
    NotReplaced,
    /// The user copied an earlier text from the tray's menu, and it worked.
    CopiedAgain,
    /// It did not.
    NotCopied,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Nothing the app can talk to at the address typed in Settings.
    Address,
    Timeout,
    Network,
    /// Something answered, but not the service: a Wi-Fi sign-in page, most likely.
    BadAnswer,
    /// The language model's answer was not a cleaned-up version of what was said.
    NotUsed,
    /// The recording is larger than the service takes.
    TooLong,
    /// The system's keychain is locked, or the user did not let Dao read it.
    Keychain,
    NoMicrophone,
    /// The on-device model chosen is not on this computer yet.
    NotDownloaded,
    /// The system does not let Dao use the microphone.
    MicrophoneNotAllowed,
    /// Dao quit before it was recognized.
    Quit,
    /// The step says it all.
    None,
    /// See `detail`. Also any cause a later version may have saved in History.
    #[serde(other)]
    Other,
}

impl Message {
    pub fn new(step: Step, detail: &str) -> Self {
        Self::because(step, Why::of(detail))
    }

    pub fn plain(step: Step) -> Self {
        Self::because(step, Why { cause: Cause::None, detail: String::new() })
    }

    pub fn because(step: Step, why: Why) -> Self {
        Self { step, why, button: None, saved: false }
    }

    pub fn cancelled() -> Self {
        Self::plain(Step::Cancelled).with(Button::Undo)
    }

    pub fn with(self, button: Button) -> Self {
        Self { button: Some(button), ..self }
    }

    /// The recording it offers to try again is kept nowhere else. A few words on what to do with
    /// a selection are soon said again.
    pub fn is_last_chance(&self) -> bool {
        self.button == Some(Button::Retry) && !self.saved && self.step != Step::Rewrite
    }

    /// How long the capsule shows it: enough for a glance, or to reach for its button. It covers
    /// what is below.
    pub fn lasts(&self) -> Duration {
        Duration::from_millis(match self.button {
            // one word, and what the user expected
            None if self.step == Step::CopiedAgain => 800,
            None => 1_600,
            Some(Button::Undo) => 2_500,
            // the only chance there is, perhaps after a look at Settings
            Some(Button::Retry) if self.is_last_chance() => 30_000,
            Some(Button::Retry) => 4_000,
        })
    }
}

impl Why {
    /// Reads the cause from the reasons our crates give, in English.
    pub fn of(detail: &str) -> Self {
        Self { cause: cause_of(detail), detail: detail.to_owned() }
    }

    /// For the log: the cause, and the status a service answered with. Never its own words, which
    /// may repeat what it was sent.
    pub fn in_log(&self) -> String {
        let status = self.detail.split_once("HTTP ").and_then(|(_, rest)| rest.get(..3));
        match status.filter(|status| status.bytes().all(|byte| byte.is_ascii_digit())) {
            Some(status) => format!("{:?}, HTTP {status}", self.cause),
            None => format!("{:?}", self.cause),
        }
    }

    /// The user has to change something before trying again can help.
    pub fn needs_a_fix(&self) -> bool {
        use Cause::*;
        !matches!(self.cause, Timeout | Network | BadAnswer | NotUsed | Keychain | Other | None)
    }
}

/// Reads the cause from the reasons `cloud` and `speech` give (see `cloud::failure`).
fn cause_of(detail: &str) -> Cause {
    let detail = detail.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| detail.contains(word));
    if has(&["download "]) {
        Cause::NotDownloaded
    } else if has(&["openrouter key"]) {
        Cause::OpenrouterKey
    } else if has(&["no api key", "needs an api key", "nokey"]) {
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
    } else if has(&["keychain"]) {
        Cause::Keychain
    } else if has(&["answer not used"]) {
        Cause::NotUsed
    } else if has(&["too long for this service"]) {
        Cause::TooLong
    } else if has(&["the address ", "at this address"]) {
        Cause::Address
    } else if has(&["invalid response"]) {
        Cause::BadAnswer
    } else if has(&["no model", "model not found", "has no model"]) {
        Cause::NoModel
    } else if has(&["online services"]) {
        Cause::Notice
    } else if has(&["timed out"]) {
        Cause::Timeout
    } else if has(&["network error"]) {
        Cause::Network
    } else if has(&["no microphone"]) {
        Cause::NoMicrophone
    } else {
        Cause::Other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cause_is_read_from_the_reasons_given() {
        let cause = |detail| Message::new(Step::Cleanup, detail).why.cause;
        assert_eq!(cause("this is an OpenRouter key; Vercel AI Gateway needs its own"), Cause::OpenrouterKey);
        assert_eq!(cause("no API key"), Cause::NoKey);
        assert_eq!(cause("API key rejected"), Cause::KeyRejected);
        for address in [
            "no service at this address",
            "the address leads to another server",
            "the address must start with https:// (http:// only on this network)",
        ] {
            assert_eq!(cause(address), Cause::Address, "{address}");
        }
        assert_eq!(cause("no credits left"), Cause::NoCredits);
        assert_eq!(cause("key spending limit reached"), Cause::SpendingLimit);
        assert_eq!(cause("key can't use this model"), Cause::ModelNotAllowed);
        assert_eq!(cause("only providers that may train on it serve this model"), Cause::MayTrain);
        assert_eq!(cause("OpenRouter has no model “x/y”"), Cause::NoModel);
        assert_eq!(cause("Read the note on online services in Settings first"), Cause::Notice);
        assert_eq!(cause("timed out"), Cause::Timeout);
        assert_eq!(cause("network error"), Cause::Network);
        assert_eq!(cause("no microphone found"), Cause::NoMicrophone);
        assert_eq!(cause("Download SenseVoice Small in Settings → Recognition"), Cause::NotDownloaded);
        assert_eq!(cause("noKey"), Cause::NoKey);
        assert_eq!(cause("the keychain gave no key: denied"), Cause::Keychain);
        assert_eq!(cause("answer not used: droppedTerm"), Cause::NotUsed);
        assert_eq!(cause("invalid response"), Cause::BadAnswer);
        assert_eq!(cause("too long for this service (26 MB)"), Cause::TooLong);
        assert_eq!(cause("HTTP 503: overloaded"), Cause::Other);
    }

    #[test]
    fn the_log_gets_no_words_of_a_service() {
        let in_log = |detail| Why::of(detail).in_log();
        assert_eq!(in_log("HTTP 400: cannot transcribe “my secret”"), "Other, HTTP 400");
        assert_eq!(in_log("HTTP 503"), "Other, HTTP 503");
        assert_eq!(in_log("HTTP 错误：我的秘密"), "Other");
        assert_eq!(in_log("timed out"), "Timeout");
        assert_eq!(in_log("the engine failed at “my secret”"), "Other");
    }

    #[test]
    fn it_reaches_the_capsule_as_named_fields() {
        let json = serde_json::to_value(Message::new(Step::Recognition, "API key rejected")).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "step": "recognition", "cause": "keyRejected", "detail": "API key rejected",
                "button": null, "saved": false,
            })
        );
        assert_eq!(serde_json::to_value(Message::cancelled()).unwrap()["button"], "undo");
    }

    #[test]
    fn history_from_a_later_version_can_still_be_read() {
        let why = |json| serde_json::from_str::<Why>(json).unwrap().cause;
        assert_eq!(why(r#"{"cause": "timeout", "detail": "timed out"}"#), Cause::Timeout);
        assert_eq!(why(r#"{"cause": "somethingNew", "detail": "words"}"#), Cause::Other);
    }

    #[test]
    fn a_recording_kept_nowhere_else_is_offered_longer() {
        let failed = |step| Message::new(step, "timed out").with(Button::Retry);
        assert!(failed(Step::Recognition).is_last_chance());
        assert!(!Message { saved: true, ..failed(Step::Recognition) }.is_last_chance());
        assert!(!failed(Step::Rewrite).is_last_chance(), "a few words, soon said again");
        assert!(failed(Step::Rewrite).lasts() < failed(Step::Recognition).lasts());
    }

    #[test]
    fn only_trouble_that_passes_is_worth_another_try() {
        let needs_a_fix = |detail| Message::new(Step::Recognition, detail).why.needs_a_fix();
        assert!(needs_a_fix("API key rejected") && needs_a_fix("no credits left"));
        assert!(!needs_a_fix("timed out") && !needs_a_fix("network error") && !needs_a_fix("HTTP 503: overloaded"));
    }
}
