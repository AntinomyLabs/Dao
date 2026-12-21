//! Just enough of hunspell to tell whether a word is in a dictionary: the `.dic` word list
//! with its flags, and the `.aff` prefix and suffix rules those flags allow ("try" with flag
//! D also gives "tried"). No compounding and no suggestions.

use std::collections::HashMap;

/// A loaded dictionary. Words are kept lowercase, so "paris" is known as well as "Paris".
#[derive(Debug, Default)]
pub(crate) struct Dictionary {
    words: HashMap<String, Vec<String>>,
    prefixes: Vec<Affix>,
    suffixes: Vec<Affix>,
}

/// One rule: remove `strip` from the stem and add `add`, when the stem matches `condition`.
#[derive(Debug)]
struct Affix {
    flag: String,
    strip: String,
    add: String,
    condition: Vec<CharClass>,
    /// May combine with a rule of the other kind ("un" + "do" + "ing").
    combines: bool,
}

#[derive(Debug)]
enum CharClass {
    Any,
    OneOf(Vec<char>),
    NoneOf(Vec<char>),
}

impl CharClass {
    fn matches(&self, c: char) -> bool {
        match self {
            CharClass::Any => true,
            CharClass::OneOf(set) => set.contains(&c),
            CharClass::NoneOf(set) => !set.contains(&c),
        }
    }
}

#[derive(Clone, Copy)]
enum FlagStyle {
    Char,
    Long,
    Number,
}

impl Dictionary {
    /// Reads `dic` and `aff` file contents, in the encoding the `.aff` names.
    pub fn parse(dic: &[u8], aff: &[u8]) -> Dictionary {
        let aff_text = decode(aff, true);
        let latin1 =
            aff_text.lines().any(|line| line.starts_with("SET ") && line[4..].trim().to_uppercase().contains("8859-1"));
        let dic_text = decode(dic, !latin1);
        let style = flag_style(&aff_text);
        let mut dictionary = Dictionary::default();
        dictionary.read_affixes(&aff_text, style);
        // The first line is the word count.
        for line in dic_text.lines().skip(1) {
            let entry = line.split(['\t', ' ']).next().unwrap_or_default();
            let (word, flags) = entry.split_once('/').unwrap_or((entry, ""));
            if !word.is_empty() {
                dictionary.words.insert(word.to_lowercase(), split_flags(flags, style));
            }
        }
        dictionary
    }

    pub fn knows(&self, word: &str) -> bool {
        let word = word.to_lowercase();
        if self.words.contains_key(&word) {
            return true;
        }
        self.suffixes.iter().any(|rule| stem_of_suffix(rule, &word).is_some_and(|stem| self.has(&stem, &rule.flag)))
            || self.prefixes.iter().any(|prefix| {
                let Some(stem) = stem_of_prefix(prefix, &word) else {
                    return false;
                };
                self.has(&stem, &prefix.flag)
                    || (prefix.combines
                        && self.suffixes.iter().filter(|suffix| suffix.combines).any(|suffix| {
                            stem_of_suffix(suffix, &stem)
                                .is_some_and(|root| self.has(&root, &suffix.flag) && self.has(&root, &prefix.flag))
                        }))
            })
    }

    fn has(&self, stem: &str, flag: &str) -> bool {
        self.words.get(stem).is_some_and(|flags| flags.iter().any(|f| f == flag))
    }

    fn read_affixes(&mut self, aff: &str, style: FlagStyle) {
        // Each group of rules starts with a header, `SFX D Y 4`: flag, combines (Y/N), count.
        let mut combines = HashMap::new();
        for line in aff.lines() {
            let fields: Vec<&str> = line.split_whitespace().collect();
            match fields[..] {
                [kind @ ("PFX" | "SFX"), flag, cross @ ("Y" | "N"), count] if count.parse::<usize>().is_ok() => {
                    combines.insert((kind, flag), cross == "Y");
                }
                [kind @ ("PFX" | "SFX"), flag, strip, add, condition, ..] => {
                    // `add` may carry flags of its own ("ing/S"); they are not followed.
                    let add = add.split('/').next().unwrap_or_default();
                    let rule = Affix {
                        flag: split_flags(flag, style).into_iter().next().unwrap_or_default(),
                        strip: if strip == "0" { String::new() } else { strip.to_owned() },
                        add: if add == "0" { String::new() } else { add.to_owned() },
                        condition: parse_condition(condition),
                        combines: combines.get(&(kind, flag)).copied().unwrap_or(false),
                    };
                    if kind == "PFX" { self.prefixes.push(rule) } else { self.suffixes.push(rule) }
                }
                _ => {}
            }
        }
    }
}

fn stem_of_suffix(rule: &Affix, word: &str) -> Option<String> {
    let base = word.strip_suffix(rule.add.as_str())?;
    if base.is_empty() {
        return None;
    }
    let stem = format!("{base}{}", rule.strip);
    let tail: Vec<char> = stem.chars().rev().take(rule.condition.len()).collect();
    let matches = tail.len() == rule.condition.len()
        && rule.condition.iter().rev().zip(&tail).all(|(class, &c)| class.matches(c));
    matches.then_some(stem)
}

fn stem_of_prefix(rule: &Affix, word: &str) -> Option<String> {
    let rest = word.strip_prefix(rule.add.as_str())?;
    if rest.is_empty() {
        return None;
    }
    let stem = format!("{}{rest}", rule.strip);
    let head: Vec<char> = stem.chars().take(rule.condition.len()).collect();
    let matches =
        head.len() == rule.condition.len() && rule.condition.iter().zip(&head).all(|(class, &c)| class.matches(c));
    matches.then_some(stem)
}

/// "[^aeiou]y" → [none of a,e,i,o,u], [y]. "." matches anything and means no condition.
fn parse_condition(condition: &str) -> Vec<CharClass> {
    if condition == "." {
        return Vec::new();
    }
    let mut classes = Vec::new();
    let mut chars = condition.chars();
    while let Some(c) = chars.next() {
        classes.push(match c {
            '.' => CharClass::Any,
            '[' => {
                let set: String = chars.by_ref().take_while(|&c| c != ']').collect();
                match set.strip_prefix('^') {
                    Some(set) => CharClass::NoneOf(set.chars().collect()),
                    None => CharClass::OneOf(set.chars().collect()),
                }
            }
            c => CharClass::OneOf(vec![c]),
        });
    }
    classes
}

fn flag_style(aff: &str) -> FlagStyle {
    let style = aff.lines().find_map(|line| line.strip_prefix("FLAG ")).map(str::trim);
    match style {
        Some("long") => FlagStyle::Long,
        Some("num") => FlagStyle::Number,
        _ => FlagStyle::Char,
    }
}

fn split_flags(flags: &str, style: FlagStyle) -> Vec<String> {
    match style {
        FlagStyle::Char => flags.chars().map(String::from).collect(),
        FlagStyle::Long => {
            let chars: Vec<char> = flags.chars().collect();
            chars.chunks(2).map(|pair| pair.iter().collect()).collect()
        }
        FlagStyle::Number => flags.split(',').map(|flag| flag.trim().to_owned()).collect(),
    }
}

fn decode(bytes: &[u8], utf8: bool) -> String {
    if utf8 {
        String::from_utf8_lossy(bytes).into_owned()
    } else {
        bytes.iter().map(|&byte| char::from(byte)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AFF: &str = "SET UTF-8\n\
        PFX U Y 1\n\
        PFX U 0 un .\n\
        SFX D Y 4\n\
        SFX D 0 d e\n\
        SFX D y ied [^aeiou]y\n\
        SFX D 0 ed [^ey]\n\
        SFX D 0 ed [aeiou]y\n\
        SFX G Y 2\n\
        SFX G e ing e\n\
        SFX G 0 ing [^e]\n\
        SFX S N 1\n\
        SFX S 0 s .\n";
    const DIC: &str = "5\ntry/D\nwalk/DGSU\nmake/G\nParis\ndo/GU\n";

    fn dictionary() -> Dictionary {
        Dictionary::parse(DIC.as_bytes(), AFF.as_bytes())
    }

    #[test]
    fn knows_listed_words_in_any_case() {
        let dictionary = dictionary();
        assert!(dictionary.knows("walk"));
        assert!(dictionary.knows("Paris"));
        assert!(dictionary.knows("paris"));
        assert!(!dictionary.knows("wlak"));
    }

    #[test]
    fn applies_suffix_rules_with_their_conditions() {
        let dictionary = dictionary();
        assert!(dictionary.knows("tried"));
        assert!(dictionary.knows("walked"));
        assert!(dictionary.knows("walks"));
        assert!(dictionary.knows("making"));
        assert!(!dictionary.knows("tryed"), "y after a consonant becomes ied");
        assert!(!dictionary.knows("maked"), "make has no D flag");
    }

    #[test]
    fn applies_prefix_rules_and_their_combinations() {
        let dictionary = dictionary();
        assert!(dictionary.knows("undo"));
        assert!(dictionary.knows("undoing"));
        assert!(!dictionary.knows("unmake"));
        assert!(!dictionary.knows("unwalks"), "S does not combine");
    }

    #[test]
    fn reads_latin1_dictionaries() {
        let aff = b"SET ISO8859-1\n";
        let dic = [b"1\nna".as_slice(), &[0xEF], b"ve\n"].concat();
        assert!(Dictionary::parse(&dic, aff).knows("naïve"));
    }
}
