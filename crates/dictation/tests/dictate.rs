//! Ported from ElegantWhisper's DictateTests: the check on the model's output, tone, and what a
//! request carries.

use dictation::check::{self, Rejection};
use dictation::{AppCategory, FocusContext, WindowText, prompt};

fn dictate(original: &str, corrected: &str, protected_terms: &[&str]) -> Option<Rejection> {
    check::rejection_reason(original, corrected, Some("stop"), protected_terms, "")
}

// Acceptance rules

#[test]
fn cleanups_that_delete_or_restructure_are_accepted() {
    let cases = [
        // Fillers and a self-correction.
        ("嗯那个我们明天下午三点不对四点开会吧", "我们明天下午四点开会吧。"),
        // A spoken list.
        ("我要买三样东西第一牛奶第二面包第三鸡蛋", "我要买三样东西：\n1. 牛奶\n2. 面包\n3. 鸡蛋"),
        // English fillers, a stutter, and a correction.
        (
            "um so I think we should uh push the the release to Friday no wait Thursday",
            "I think we should push the release to Thursday.",
        ),
        // ASR fixes introduce a couple of new words.
        ("我想用配森解析杰森文件", "我想用 Python 解析 JSON 文件。"),
        // A dictated request stays a request.
        ("帮我写一封邮件给王经理说预算明天发给他", "帮我写一封邮件给王经理，说预算明天发给他。"),
    ];
    for (original, corrected) in cases {
        assert_eq!(dictate(original, corrected, &[]), None, "{original} -> {corrected}");
    }
}

#[test]
fn answers_added_content_and_dropped_terms_are_rejected() {
    assert_eq!(
        dictate("帮我写一封邮件给王经理说预算明天发给他", "好的，以下是邮件：王经理您好，预算明天发给您。", &[]),
        Some(Rejection::Answered)
    );
    assert_eq!(
        dictate("can you check the build", "Sure, I'll check the build for you right away.", &[]),
        Some(Rejection::Answered)
    );
    // Starting with "sure" is fine when that is what was said.
    assert_eq!(dictate("sure let's meet at noon", "Sure, let's meet at noon.", &[]), None);

    assert_eq!(
        dictate("今天天气不错我们出去走走吧", "明天下雨所以大家留在家里看书", &[]),
        Some(Rejection::AddedContent)
    );
    assert_eq!(dictate("明天开会", "明天上午十点在三楼会议室开会讨论预算和人员安排", &[]), Some(Rejection::TooLong));
    assert_eq!(dictate("我们用 Redis 做缓存", "我们用缓存。", &["Redis"]), Some(Rejection::DroppedTerm));
}

#[test]
fn a_name_filled_in_from_the_screen_is_accepted() {
    let original = "跟那个谁说一声";
    let corrected = "跟王建国说一声。";
    assert_eq!(
        dictate(original, corrected, &[]),
        Some(Rejection::AddedContent),
        "without screen text the name counts as added"
    );
    let screen = "王建国：预算明天给你";
    assert_eq!(check::rejection_reason(original, corrected, Some("stop"), &[], screen), None);
}

// Context and tone

#[test]
fn app_categories_and_tone_hint() {
    assert_eq!(AppCategory::from_app_id("com.tencent.xinWeChat"), Some(AppCategory::Chat));
    assert_eq!(AppCategory::from_app_id("com.apple.mail"), Some(AppCategory::Email));
    assert_eq!(AppCategory::from_app_id("com.jetbrains.intellij"), Some(AppCategory::Code));
    assert_eq!(AppCategory::from_app_id("com.apple.Terminal"), Some(AppCategory::Terminal));
    assert_eq!(AppCategory::from_app_id("com.anthropic.claudefordesktop"), Some(AppCategory::AiAssistant));
    assert_eq!(AppCategory::from_app_id("com.example.unknown"), None);
    assert_eq!(AppCategory::from_app_id(""), None);

    let mut context = FocusContext::new(Some("WeChat"), Vec::new());
    context.tone_hint = Some(AppCategory::Chat.tone_hint());
    let section = context.prompt_section().expect("a section");
    assert!(section.contains("Tone for this app: Instant message:"));
    assert_eq!(FocusContext::new(None, Vec::new()).prompt_section(), None);
}

#[test]
fn a_request_carries_tone_and_protected_terms() {
    let text = "我们用 Redis 做缓存然后那个呃部署到 Docker";
    let mut context = FocusContext::new(Some("Slack"), vec!["Redis".into(), "Docker".into(), "Kafka".into()]);
    context.tone_hint = Some(AppCategory::Chat.tone_hint());

    let protected = check::protected_terms(text, &context.terms);
    assert_eq!(protected, ["Redis", "Docker"], "only terms that were actually spoken");
    let system_prompt = prompt::system_prompt("", Some(&context));
    assert!(system_prompt.starts_with(prompt::templates::DICTATE.trim()));
    assert!(system_prompt.contains("Tone for this app: Instant message:"));
}

#[test]
fn dictate_request_carries_the_window_text() {
    let window = WindowText::new(Some("Budget"), &["王建国：预算明天给你".to_owned()]).expect("window text");
    let mut context = FocusContext::new(Some("WeChat"), Vec::new());
    context.fills_in_names = true;
    context.window_text = Some(window);

    let system_prompt = prompt::system_prompt("", Some(&context));
    assert!(system_prompt.contains("<window_text>Window title: Budget\n王建国：预算明天给你</window_text>"));
    assert!(context.screen_text().contains("王建国"));
}

#[test]
fn very_short_dictation_skips_the_model() {
    assert!(check::should_skip_model("好的"), "no request for two characters");
    assert!(check::should_skip_model("ok sure thanks"));
    assert!(!check::should_skip_model("ok sure thanks a lot"));
    assert!(check::should_skip_model("  \n"));
}

// Rewriting the selected text

#[test]
fn a_rewrite_sends_the_selection_whole_beside_the_instruction() {
    let selected = "  <p>见 https://example.com/a?b=1</p>\n<p>第二段</p>\n";
    let message = prompt::rewrite_message(selected, " 翻成英文 ");
    assert!(message.contains(&format!("<selected_text>\n{}\n</selected_text>", selected.trim())));
    assert!(message.contains("<instruction>翻成英文</instruction>"));
}

#[test]
fn what_varies_comes_after_the_rewrite_prompt() {
    // so that services can keep the long part, which is the same each time
    let prompt = |app| prompt::rewrite_prompt(&FocusContext::new(Some(app), Vec::new()));
    let (mail, notes) = (prompt("Mail"), prompt("Notes"));
    assert!(
        mail.starts_with(prompt::templates::REWRITE.trim()) && notes.starts_with(prompt::templates::REWRITE.trim())
    );
    assert!(mail.ends_with("Mail") && notes.ends_with("Notes"));
}
