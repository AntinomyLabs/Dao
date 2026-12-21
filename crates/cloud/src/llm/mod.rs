//! Language models, used to clean up the recognized text. Services that speak OpenAI's format
//! are a [`Provider`] preset; a service with its own format, or its own extras, is one module
//! under `codec` that implements [`Codec`].
//!
//! The model's text comes back as it was sent: checking and tidying it is `dictation`'s job.

mod client;
mod codec;
mod presets;

use std::time::Duration;

pub(crate) use client::is_allowed;
pub use client::{ChatClient, is_on_this_network};
pub use codec::{Codec, OpenAi, OpenRouter};
pub use presets::{PROVIDERS, Provider, provider};

/// One request: a system prompt and the user's text, answered in plain text.
#[derive(Clone, Copy)]
pub struct ChatRequest<'a> {
    pub model: &'a str,
    pub system_prompt: &'a str,
    pub user_text: &'a str,
    /// The most the answer may take, sized by the caller to the text.
    pub max_output_tokens: u32,
    /// How long to wait for the whole answer. Dictate allows 5 seconds.
    pub timeout: Duration,
}

/// The model's answer, untouched.
#[derive(Clone, Debug, PartialEq)]
pub struct Completion {
    pub text: String,
    /// "stop", or "length" when the answer was cut off; None if the service did not say.
    pub finish_reason: Option<String>,
    /// The model that answered, as the service names it.
    pub model: Option<String>,
    /// What the request used, when the service says.
    pub usage: Option<Usage>,
}

/// Tokens of one request, and its price where the service gives one (OpenRouter and Vercel do).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Usage {
    pub input: u32,
    /// The part of `input` read from the service's cache, at a fraction of the price.
    pub cached: u32,
    pub output: u32,
    /// US dollars, as the service charged it.
    pub cost: Option<f64>,
}

impl std::fmt::Display for Usage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} tokens in ({} cached), {} out", self.input, self.cached, self.output)?;
        match self.cost {
            Some(cost) => write!(f, ", ${cost:.6}"),
            None => Ok(()),
        }
    }
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum LlmError {
    /// The user has to fix something in Settings: the key, credits, the model, the address.
    /// Holds a short reason to show, such as "no credits left".
    #[error("{0}")]
    Setup(String),
    /// Worth trying again later: network trouble, a rate limit, a server error, a timeout, an
    /// answer that could not be read.
    #[error("{0}")]
    Transient(String),
}
