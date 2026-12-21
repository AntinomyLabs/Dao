use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::files;

/// A word spelled the way it should come out. Field names match `Term` in ui/shared/api.ts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Term {
    pub id: String,
    pub text: String,
    /// How recognition got it wrong before, as the user corrected it ("polerceco"); each is
    /// written as `text` whenever it is heard again.
    #[serde(default)]
    pub heard: Vec<String>,
}

/// The user's dictionary: recognition hints first in line, and the spellings to fix toward.
pub struct Dictionary {
    path: PathBuf,
    terms: Vec<Term>,
}

impl Dictionary {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("dictionary.json");
        let terms = files::read_json(&path).ok().flatten().unwrap_or_default();
        Self { path, terms }
    }

    pub fn terms(&self) -> &[Term] {
        &self.terms
    }

    pub fn texts(&self) -> Vec<String> {
        self.terms.iter().map(|term| term.text.clone()).collect()
    }

    /// Every (heard, written) pair the user taught it.
    pub fn heard(&self) -> Vec<(String, String)> {
        self.terms.iter().flat_map(|term| term.heard.iter().map(|heard| (heard.clone(), term.text.clone()))).collect()
    }

    /// The dictionary already writes `heard` as `written`.
    pub fn knows(&self, heard: &str, written: &str) -> bool {
        self.terms
            .iter()
            .any(|term| term.text == written && term.heard.iter().any(|known| known.eq_ignore_ascii_case(heard)))
    }

    /// Adds `written` if it is new, and remembers that it was heard as `heard`.
    pub fn learn(&mut self, heard: &str, written: &str) {
        let term = self.add(written);
        let Some(term) = self.terms.iter_mut().find(|t| t.id == term.id) else {
            return;
        };
        if !term.heard.iter().any(|known| known.eq_ignore_ascii_case(heard)) {
            term.heard.push(heard.trim().to_owned());
            self.save();
        }
    }

    /// Adds a term, or returns the existing one when it differs only in case (and then takes
    /// the new spelling, since that is the one the user just typed).
    pub fn add(&mut self, text: &str) -> Term {
        let text = text.trim().to_owned();
        let term = match self.terms.iter_mut().find(|t| t.text.eq_ignore_ascii_case(&text)) {
            Some(existing) => {
                existing.text = text;
                existing.clone()
            }
            None => {
                let term = Term { id: uuid::Uuid::new_v4().to_string(), text, heard: Vec::new() };
                self.terms.push(term.clone());
                term
            }
        };
        self.save();
        term
    }

    pub fn remove(&mut self, id: &str) {
        self.terms.retain(|term| term.id != id);
        self.save();
    }

    fn save(&self) {
        if let Err(error) = files::write_json(&self.path, &self.terms) {
            log::warn!("dictionary not saved: {error}");
        }
    }
}
