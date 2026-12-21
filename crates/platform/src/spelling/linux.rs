//! Linux: the hunspell `en_US` dictionary that LibreOffice, Firefox and GNOME install, read
//! once on first use. Without one, no word is known.

use std::fs;
use std::sync::OnceLock;

use super::hunspell::Dictionary;

/// Where distributions put it, without the `.dic` / `.aff` extension.
const PLACES: [&str; 3] = ["/usr/share/hunspell/en_US", "/usr/share/myspell/en_US", "/usr/share/myspell/dicts/en_US"];

pub(super) fn is_known_word(word: &str) -> bool {
    static DICTIONARY: OnceLock<Option<Dictionary>> = OnceLock::new();
    DICTIONARY.get_or_init(load).as_ref().is_some_and(|dictionary| dictionary.knows(word))
}

fn load() -> Option<Dictionary> {
    let dictionary = PLACES.iter().find_map(|place| {
        let words = fs::read(format!("{place}.dic")).ok()?;
        let rules = fs::read(format!("{place}.aff")).unwrap_or_default();
        Some(Dictionary::parse(&words, &rules))
    });
    if dictionary.is_none() {
        log::info!("spelling: no hunspell en_US dictionary installed");
    }
    dictionary
}
