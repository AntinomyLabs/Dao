//! Families of models to suggest, and picking the newest model of each.

use super::{Catalog, CatalogModel};

/// Models that differ only in their version: `pattern` has one `*` where the version goes,
/// and matches when only digits, dots, dashes and `v` stand there (`qwen/qwen*-flash` matches
/// `qwen/qwen3.8-flash` but not `qwen/qwen3.8-max-flash`). A pattern without `*` is one model.
#[derive(Clone, Copy, Debug)]
pub struct Family {
    pub pattern: &'static str,
    /// What holds for every version, in English; the window may have its own words for it.
    pub note: &'static str,
}

impl Family {
    pub const fn new(pattern: &'static str, note: &'static str) -> Self {
        Self { pattern, note }
    }

    /// The version numbers of `id` when it belongs to this family.
    fn version(&self, id: &str) -> Option<Vec<u32>> {
        let (prefix, suffix) = self.pattern.split_once('*').unwrap_or((self.pattern, ""));
        let middle = id.strip_prefix(prefix)?.strip_suffix(suffix)?;
        if !self.pattern.contains('*') && !middle.is_empty() {
            return None;
        }
        if !middle.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | 'v')) {
            return None;
        }
        Some(middle.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect())
    }
}

/// Sorts `models` newest first and suggests the newest of each family, in the families' order.
pub(super) fn suggest(mut models: Vec<CatalogModel>, families: &[Family]) -> Catalog {
    models.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| a.id.cmp(&b.id)));
    let mut suggested = Vec::new();
    for family in families {
        let newest = models
            .iter()
            .enumerate()
            .filter_map(|(at, model)| Some((family.version(&model.id)?, model.created, at)))
            .max_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let Some((_, _, at)) = newest else { continue };
        let model = &mut models[at];
        if model.family.is_none() {
            model.family = Some(family.pattern.to_owned());
            model.note = family.note.to_owned();
            suggested.push(model.id.clone());
        }
    }
    Catalog { suggested, models }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(id: &str, created: i64) -> CatalogModel {
        CatalogModel {
            id: id.into(),
            name: id.into(),
            price_in: None,
            price_out: None,
            price_per_minute: None,
            no_training: false,
            family: None,
            note: String::new(),
            created,
            word_hints: None,
        }
    }

    #[test]
    fn the_newest_version_of_each_family_is_suggested_in_order() {
        let models = vec![
            model("qwen/qwen3.7-flash", 30),
            model("qwen/qwen3.10-flash", 10),
            model("qwen/qwen3.8-max-flash", 40),
            model("openai/gpt-5.4-nano", 20),
            model("openai/gpt-5.4-nano:batch", 50),
        ];
        let families = [Family::new("openai/gpt-*-nano", ""), Family::new("qwen/qwen*-flash", "fast")];
        let catalog = suggest(models, &families);
        assert_eq!(catalog.suggested, ["openai/gpt-5.4-nano", "qwen/qwen3.10-flash"], "3.10 is newer than 3.7");
        assert_eq!(catalog.models[0].id, "openai/gpt-5.4-nano:batch", "newest added first");
        let qwen = catalog.models.iter().find(|m| m.id == "qwen/qwen3.10-flash").unwrap();
        assert_eq!((qwen.family.as_deref(), qwen.note.as_str()), (Some("qwen/qwen*-flash"), "fast"));
    }

    #[test]
    fn a_pattern_without_a_star_is_one_model() {
        let family = Family::new("openai/gpt-transcribe", "");
        assert!(family.version("openai/gpt-transcribe").is_some());
        assert!(family.version("openai/gpt-transcribe-2").is_none());
        assert_eq!(
            Family::new("deepseek/deepseek-v*-flash", "").version("deepseek/deepseek-v4.1-flash"),
            Some(vec![4, 1])
        );
    }

    #[test]
    fn a_family_missing_from_the_list_is_skipped() {
        let catalog = suggest(vec![model("a/b", 1)], &[Family::new("x/y-*", "")]);
        assert!(catalog.suggested.is_empty());
        assert_eq!(catalog.models.len(), 1);
    }
}
