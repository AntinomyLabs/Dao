//! Wire formats. Most services take OpenAI's chat completions as they are; OpenRouter adds its
//! own switches. A service with another format is one more module here.

mod openai;
mod openrouter;

use serde_json::Value;

pub use openai::{OpenAi, OpenAiItself};
pub use openrouter::OpenRouter;

use super::{ChatRequest, Completion};

/// How requests to a service are written and its answers read.
pub trait Codec: Send + Sync {
    /// The JSON body of a request.
    fn body(&self, request: &ChatRequest<'_>) -> Value;

    /// The answer in the body of a successful response; None if it is not in the expected shape.
    fn completion(&self, body: &[u8]) -> Option<Completion>;

    /// Headers besides the API key and the content type.
    fn headers(&self) -> &'static [(&'static str, &'static str)] {
        &[]
    }
}
