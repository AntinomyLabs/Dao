//! The language model chosen in the settings, for the two steps that ask it.

use cloud::llm::ChatClient;

use crate::settings::Settings;

/// Ready to be asked, or what the user has to put right first (see [`super::Why::of`]).
pub(super) fn client(settings: &Settings) -> Result<ChatClient, String> {
    if settings.llm_is_online() && !settings.cloud_notice_accepted {
        return Err("read the note on online services in Settings first".into());
    }
    ChatClient::new(settings.llm_service(), &settings.llm_base_url, &settings.llm_key()?)
        .map_err(|error| error.to_string())
}
