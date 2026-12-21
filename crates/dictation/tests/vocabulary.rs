//! Ported from ElegantWhisper's VocabularyCorrectorTests: the local spelling pass.

use dictation::vocabulary::{Corrected, correct};

const TERMS: &[&str] = &["Redis", "TypeScript", "GitHub", "Docker", "Python", "Cursor", "SQL"];
const ENGLISH_WORDS: &[&str] =
    &["radios", "python", "cursor", "ready", "red", "get", "up", "type", "script", "typescript"];

fn correct_with_english(text: &str) -> Corrected {
    correct(text, &[], TERMS, |word| ENGLISH_WORDS.contains(&word))
}

fn knows(words: &'static [&'static str]) -> impl Fn(&str) -> bool {
    move |word| words.contains(&word)
}

#[test]
fn fixes_real_newer_model_mistakes() {
    // Output from Apple's SpeechTranscriber for "...restart the Redis container, and then push the TypeScript changes".
    assert_eq!(
        correct_with_english("restart the redisk container, and then push the typescript changes to GitHub").text,
        "restart the Redis container, and then push the TypeScript changes to GitHub"
    );
    assert_eq!(
        correct_with_english("我想用ison解析这个 JSON文件，然后把结果写入 readios缓存最后提交到 Githop。").text,
        "我想用ison解析这个 JSON文件，然后把结果写入 Redis缓存最后提交到 GitHub。"
    );
}

#[test]
fn joins_split_compound_and_fixes_casing() {
    let result = correct_with_english("push the type script changes from docker and run sql");
    assert_eq!(result.text, "push the TypeScript changes from Docker and run SQL");
    assert_eq!(result.corrections, 3);
}

#[test]
fn leaves_real_words_and_weak_matches_alone() {
    let text = "I listened to the radios while the python slept, then moved the cursor to the red ready box";
    assert_eq!(correct_with_english(text), Corrected { text: text.to_owned(), corrections: 0 });
    // "ison" was a garbled "Python"; a different first letter keeps it from becoming "JSON".
    assert_eq!(correct("用ison解析", &[], &["JSON"], |_| false).text, "用ison解析");
}

#[test]
fn joins_name_split_across_a_han_character() {
    // Real output for "ElegantWhisper" dictated in Chinese mode.
    let result = correct(
        "Electron App Elegan的 Visper Man",
        &[],
        &["ElegantWhisper", "Electron"],
        knows(&["electron", "app", "man"]),
    );
    assert_eq!(result.text, "Electron App ElegantWhisper Man");
    assert_eq!(result.corrections, 1);
}

#[test]
fn does_not_join_real_words_or_weak_matches() {
    // Real words on either side never merge, even with a matching long term on screen.
    let known = knows(&["red", "iris", "and", "elegant", "whisker"]);
    assert_eq!(
        correct("red的 iris and elegant whisker", &[], &["Rediris", "ElegantWhisper"], known).text,
        "red的 iris and elegant whisker"
    );
    // Two unknown fragments that are not close to any long term stay as they are.
    assert_eq!(correct("Zorp的 Quax", &[], &["ElegantWhisper"], |_| false).text, "Zorp的 Quax");
}

#[test]
fn dictionary_terms_fix_casing_of_english_words_but_screen_terms_do_not() {
    let known = knows(&["slack", "check"]);
    assert_eq!(correct("check slack later", &["Slack"], &[], &known).text, "check Slack later");
    assert_eq!(correct("check slack later", &[], &["Slack"], &known).text, "check slack later");
    // The user's spelling wins over the screen's when both are present.
    assert_eq!(correct("open github", &["Github"], &["GitHub"], |_| false).text, "open Github");
}

#[test]
fn plural_and_ties_and_no_terms() {
    assert_eq!(correct_with_english("restart both dockers").text, "restart both Dockers");
    // Equally close to two terms: leave it.
    assert_eq!(correct("crate", &[], &["Crane", "Crave"], |_| false).text, "crate");
    assert_eq!(correct("redisk", &[], &[], |_| false).corrections, 0);
}

#[test]
fn only_latin_script_terms_are_used() {
    assert_eq!(correct("pei sen", &[], &["配森", "  "], |_| false).corrections, 0);
}

#[test]
fn the_spell_checker_is_asked_only_about_words_with_a_close_term() {
    let asked = std::cell::RefCell::new(Vec::new());
    let result = correct("please restart the redisk server now", &[], &["Redis"], |word| {
        asked.borrow_mut().push(word.to_owned());
        false
    });
    assert_eq!(result.text, "please restart the Redis server now");
    assert_eq!(asked.into_inner(), ["redisk"]);
}

#[test]
fn heard_forms_are_replaced_exactly_and_only_as_whole_words() {
    let pairs = [("polerceco", "PostgreSQL"), ("配森", "Python"), ("red is", "Redis")];
    let replaced = |text| dictation::vocabulary::replace_heard(text, &pairs).text;
    assert_eq!(replaced("用 Polerceco 和 red is，配森脚本"), "用 PostgreSQL 和 Redis，Python脚本");
    assert_eq!(replaced("polercecos and bred is"), "polercecos and bred is", "inside longer words");
    assert_eq!(dictation::vocabulary::replace_heard("polerceco", &[]).corrections, 0);
}
