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
fn the_spell_checker_is_asked_only_about_words_with_a_close_term_and_that_term() {
    let asked = std::cell::RefCell::new(Vec::new());
    let result = correct("please restart the redisk server now", &[], &["Redis"], |word| {
        asked.borrow_mut().push(word.to_owned());
        false
    });
    assert_eq!(result.text, "please restart the Redis server now");
    assert_eq!(asked.into_inner(), ["redisk", "redis"]);
}

#[test]
fn heard_forms_are_replaced_exactly_and_only_as_whole_words() {
    let pairs = [("polerceco", "PostgreSQL"), ("配森", "Python"), ("red is", "Redis")];
    let replaced = |text| dictation::vocabulary::replace_heard(text, &pairs).text;
    assert_eq!(replaced("用 Polerceco 和 red is，配森脚本"), "用 PostgreSQL 和 Redis，Python脚本");
    assert_eq!(replaced("polercecos and bred is"), "polercecos and bred is", "inside longer words");
    assert_eq!(dictation::vocabulary::replace_heard("polerceco", &[]).corrections, 0);
}

/// Ordinary words of the cases below; every product name is unknown to a spell checker.
const ORDINARY: &[&str] = &[
    "cloud", "google", "console", "next", "demo", "error", "new", "it", "what", "to", "do", "follow", "up", "code",
    "review", "branch", "works", "think", "set", "i", "start", "button", "this",
];

#[test]
fn a_name_said_right_is_not_changed_into_another_on_screen() {
    let cases: &[(&[&str], &str)] = &[
        (&["Qwen3.8"], "Qwen3.8 的价格，Qwen3.5 的价格"),
        (&["GPT5"], "GPT4 的价格"),
        (&["DeepSeek-V4"], "DeepSeek 的价格"),
        (&["Google", "Cloud", "Console"], "我在用 Claude 写"),
        (&["OpenAPI"], "OpenAI 的接口"),
        (&["Vitest", "Next", "Demo", "Groq"], "Vite 和 Nuxt，Deno 和 Grok"),
        (&["Vite"], "用 Vitest 跑测试"),
        (&["Nuxt.js"], "用 Nuxt.js 写的"),
        // a name in lowercase or capitals somewhere on screen says nothing about how it is written
        (&["claude", "openrouter", "Github"], "Claude 和 OpenRouter，还有 GitHub"),
        (&["claude-code", "claude.ai"], "Claude Code 和 Claude AI"),
        (&["ERROR", "NEW", "IT", "TODO"], "this error in the new branch, I think it works, what to do next"),
        (&["follow-up", "code-review", "openai-sdk"], "follow up 一下 code review，看看 OpenAI的SDK"),
        (&["setUp"], "how to set up this"),
        (&["HTTP", "CS"], "用 HTTPS 访问，改 CSS，还有 https 和 css"),
    ];
    for (screen, text) in cases {
        assert_eq!(correct(text, &[], screen, knows(ORDINARY)).text, *text, "with {screen:?} on screen");
    }
}

#[test]
fn a_dictionary_term_is_not_put_where_only_its_beginning_was_said() {
    let dictionary = &["Tauri 2", "Vercel AI", "ElegantWhisper"];
    let same = |text: &str| assert_eq!(correct(text, dictionary, &[], |_| false).text, text);
    same("Tauri 2 的插件，Tauri 的窗口");
    same("Vercel 的部署");
    // but a long name nearly right is that name, however it is cased
    assert_eq!(correct("打开 ElegantVisper", dictionary, &[], |_| false).text, "打开 ElegantWhisper");
}

#[test]
fn misheard_names_on_screen_are_still_fixed() {
    let screen = &["PostgreSQL", "Qdrant", "TypeScript", "OpenRouter"];
    let fixed = |text: &str| correct(text, &[], screen, knows(&["type", "script"])).text;
    assert_eq!(fixed("用 postgrasql 和 qdrent 存"), "用 PostgreSQL 和 Qdrant 存");
    assert_eq!(fixed("写 type script，走 openrouter"), "写 TypeScript，走 OpenRouter");
}

#[test]
fn two_ordinary_words_are_not_an_identifier_on_screen() {
    let known = knows(&["update", "the", "user", "profile", "page", "set", "up", "type", "script", "git", "hub"]);
    let screen = &["UserProfile", "Setup", "TypeScript", "GitHub"];
    let corrected = |text: &str| correct(text, &[], screen, &known).text;
    assert_eq!(corrected("update the user profile page"), "update the user profile page");
    assert_eq!(corrected("set up the page"), "set up the page");
    // Names everybody knows are still put together,
    assert_eq!(corrected("the type script page on git hub"), "the TypeScript page on GitHub");
    // and so is one with a piece that is no word, or that the user has in their dictionary.
    assert_eq!(correct("the user profyle page", &[], &["UserProfyle"], &known).text, "the UserProfyle page");
    assert_eq!(correct("the user profile page", &["UserProfile"], &[], &known).text, "the UserProfile page");
}

#[test]
fn a_dictionary_term_does_not_overwrite_a_correct_word() {
    let known = knows(&["does", "it", "work", "let", "us", "know", "who", "the", "api", "sql", "docks"]);
    let dictionary = &["Doe", "US", "WHO", "IT", "API", "SQL", "Chen", "Docker"];
    let corrected = |text: &str| correct(text, dictionary, &[], &known).text;
    assert_eq!(corrected("does it work, let us know who"), "does it work, let us know who");
    assert_eq!(corrected("It does, Us too"), "It does, Us too");
    assert_eq!(corrected("ask Cheng and Chan and Chens"), "ask Cheng and Chan and Chens");
    // Its casing still counts, also where a spell checker knows the word ("api").
    assert_eq!(corrected("the doe and the US and chen"), "the Doe and the US and Chen");
    assert_eq!(corrected("the api with sql, two dockers"), "the API with SQL, two Dockers");
    // A long name nearly right is still that name.
    assert_eq!(corrected("ask Dockar"), "ask Docker");
}

#[test]
fn without_a_spell_checker_ordinary_words_keep_their_casing() {
    let screen = &["Open", "File", "Edit", "This", "UserProfile", "TypeScript", "Redis"];
    let corrected = |text: &str| correct(text, &["Slack"], screen, |_| false).text;
    assert_eq!(corrected("open the file and edit this"), "open the file and edit this");
    assert_eq!(corrected("update the user profile page"), "update the user profile page");
    // What can only be a name is still fixed.
    assert_eq!(corrected("type script and typescript, slack, redisk"), "TypeScript and TypeScript, Slack, Redis");
}
