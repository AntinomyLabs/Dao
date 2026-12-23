//! Keeps links, email addresses, long numbers and secrets out of text that may leave this
//! computer. A key is known by its shape or by the label before it; what is left is judged by
//! whether anyone could have typed it.

use std::borrow::Cow;
use std::sync::LazyLock;

use regex::{Captures, NoExpand, Regex};

/// What private text is replaced with.
const REDACTED: &str = "[redacted]";

/// Everything private that can be told by its shape. `(?-u:\b)` is a boundary between ASCII
/// words only, so a key right after a Chinese character is found as well.
static PRIVATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?x)
        # a private key in a file or a terminal
        -----BEGIN\ [A-Z\ ]*PRIVATE\ KEY-----(?s:.*?)(?:-----END\ [A-Z\ ]*-----|\z)
        # links: with a scheme (databases too), with www, or a site with a path
        | (?-u:\b)(?:[A-Za-z][A-Za-z0-9+.-]*://|www\.)[!-~]*[A-Za-z0-9/_=&\#%~-]
        | (?-u:\b)(?:[A-Za-z0-9-]+\.)+(?:com|cn|net|org|io|dev|ai|app|co|me|so|site|xyz|tech|cloud|gov|edu)(?::\d+)?
          /[!-~]*[A-Za-z0-9/_=&\#%~-]
        # email addresses, but not react@19.2.0
        | [A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}
        # keys that name their service
        | (?-u:\b)(?:
            sk-[A-Za-z0-9_-]{4,} | [prs]k_(?:live|test)_\w+ | (?i:gh[pousr]_\w+) | github_pat_\w+ | glpat-[\w-]+
            | (?:AKIA|ASIA)[0-9A-Z]{8,} | AIza[\w-]{10,} | xox[a-z]-[\w-]+ | xapp-[\w-]+ | (?:hf|npm|gsk|r8|key)_[A-Za-z0-9]{10,}
            | (?:vck|vcp|vca|whsec|ntn|lin_api|dop_v1|sbp|sbp_oauth)_\w+ | (?:pypi|xai|tvly|re|pplx)-[A-Za-z0-9_-]{16,}
            | SG\.[\w-]{10,}\.[\w-]+ | AGE-SECRET-KEY-\w+
            | eyJ[\w-]{8,}\.[\w-]+(?:\.[\w-]*)?
          )
        # identity cards, phone and card numbers
        | (?-u:\b)\d{17}[\dXx](?-u:\b) | (?-u:\b)\d{11,}(?-u:\b)
        # the same in groups. A card starts with 3 to 6, unlike a row of years
        | (?-u:\b)(?: [3-6]\d{3}(?:[\ -]\d{4}){3} | \d{4}(?:-\d{4}){3} )(?:[\ -]?\d{1,3})?(?-u:\b)
        | (?-u:\b)3\d{3}[\ -]\d{6}[\ -]\d{5}(?-u:\b)
        | (?-u:\b)\d{6}[\ -]\d{8}[\ -]\d{3}[\dXx](?-u:\b)
        # phone numbers in groups: mobile and landline in China, North America, with a country code
        | (?-u:\b)(?: 1[3-9]\d[\ -]\d{4}[\ -]\d{4} | 0\d{2,3}[\ -](?:\d{7,8}|\d{3,4}[\ -]\d{4}) )(?-u:\b)
        | (?:\+1[\ -]?)?(?: \(\d{3}\)\ ? | (?-u:\b)\d{3}[\ -] )\d{3}-\d{4}(?-u:\b)
        | \+[1-9]\d{0,2}[\ -]?(?:\(\d{1,4}\)[\ -]?)?(?: \d{2,4}[\ -]?\d{3,4}[\ -]?\d{3,4} | \d(?:[\ -]\d{2}){4} )(?-u:\b)
        | (?-u:\b)[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}(?-u:\b)
        "#,
    )
    .expect("valid pattern")
});

/// A label and the secret after it: `password: hunter2`, `DB_PASSWORD=…`, `密码是 …`.
static LABELLED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?x)
        (?:
            (?i:[A-Za-z0-9_-]*(?:password|passwd|passphrase|pwd|secret|api[_-]?key|access[_-]?key|private[_-]?key|token))
            | [A-Z0-9_]+_(?:KEY|PASS|CREDENTIALS?)
            | 密码 | 口令 | 密钥 | 令牌 | 验证码 | 授权码
        )
        ["'”’]? (?: \s*[:=：＝]\s* | \s+is\s+ | \s*[是为]\s* ) ["'“‘]?
        (?: \[redacted\] | [!-~]*[A-Za-z0-9/+=_!@\#$%^&*-] )
        "#,
    )
    .expect("valid pattern")
});

/// A one-time code after its name, which needs no colon: `验证码 482913`, `verification code is …`.
static CODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?x)
        (?:
            (?-u:\b)(?: (?i:(?:verification|security|confirmation|login|sign-in|one-time|access)\ code|passcode|otp) )
                (?: \s*[:=：＝]\s* | \s+is:?\s+ | \s+ )
            | (?:验证码|校验码|动态码) \s*[:：是为]?\s*
        )
        (?:[A-Z]-)?\d{3}[\ -]?\d{1,5}(?-u:\b)
        "#,
    )
    .expect("valid pattern")
});

/// Runs of the characters keys are written with, long enough to be one.
static LONG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z0-9_.+/=-]{16,}").expect("valid pattern"));

/// Replaces links, email addresses, long numbers and secrets with `[redacted]`, before anything
/// taken from the screen is sent anywhere.
pub fn redact_private_text(text: &str) -> String {
    let text = with_ascii_digits(text);
    let text = PRIVATE.replace_all(&text, NoExpand(REDACTED));
    let text = CODE.replace_all(&text, NoExpand(REDACTED));
    let text = LABELLED.replace_all(&text, NoExpand(REDACTED));
    let judged = |run: &Captures| if looks_random(&run[0]) { REDACTED.to_owned() } else { run[0].to_owned() };
    match LONG.replace_all(&text, judged) {
        Cow::Borrowed(same) => same.to_owned(),
        Cow::Owned(changed) => changed,
    }
}

/// A full-width digit says the same as a plain one, and is as private.
fn with_ascii_digits(text: &str) -> Cow<'_, str> {
    let plain = |c: char| match c {
        '０'..='９' => char::from_digit(u32::from(c) - u32::from('０'), 10).unwrap_or(c),
        _ => c,
    };
    if text.contains(|c| plain(c) != c) { Cow::Owned(text.chars().map(plain).collect()) } else { Cow::Borrowed(text) }
}

/// Whether `run` holds a stretch nobody types: long, without a break, and mixing letters and
/// digits, or longer still without any. Names of files, models and packages have shorter pieces.
fn looks_random(run: &str) -> bool {
    run.split(['-', '_', '.', '/']).any(|piece| {
        let count = |test: fn(&u8) -> bool| piece.bytes().filter(test).count();
        let digits = count(u8::is_ascii_digit);
        let mixed = digits > 0 && digits < piece.len();
        (piece.len() >= 16 && mixed && (digits >= 4 || count(u8::is_ascii_uppercase) >= 2)) || piece.len() >= 32
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made up, in the shapes the services use.
    const SECRETS: &[&str] = &[
        "sk-abc123",
        "sk-proj-FAKE0fake1FAKE2",
        "ghp_abc",
        "GHP_x",
        "gho_FAKE0fake1",
        "github_pat_11FAKE0fake_FAKE1fake",
        "glpat-FAKE-fake_123",
        "AKIAFAKE0FAKE1FAKE2F",
        "AIzaSyFAKE-fake_0123456789",
        "sk_live_FAKE0000fake",
        "xoxb-1",
        "xoxp-123-456-fake",
        "xapp-1-FAKE-fake",
        "hf_FAKEfakeFAKEfake",
        "npm_FAKEfakeFAKE0123",
        "vck_FAKE0fake1FAKE2",
        "eyJhbGciOiJI.eyJzdWIiOiIx.FAKE-fake_sig",
        "11010519491231002X",
        "13800138000",
        "123e4567-e89b-12d3-a456-426614174000",
        "dbf5d503dbf5d503dbf5d503",
        "QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVo=",
        "prod-aB3dE5fG7hJ9kL1mN3",
        "postgres://admin:hunter2@db.internal:5432/app",
        "4111 1111 1111 1111",
        "4111-1111-1111-1111",
        "6222 0212 3456 7890 123",
        "3782 822463 10005",
        "110105 19491231 002X",
        "138-0013-8000",
        "138 0013 8000",
        "１３８００１３８０００",
        "010-88886666",
        "0755-8888-6666",
        "415-555-2671",
        "docs.google.com/document/d/1AbC",
        "acme.feishu.cn/docx/AbCd",
        "dev@example.com",
    ];

    #[test]
    fn secrets_are_found_anywhere_in_the_text() {
        for secret in SECRETS {
            assert_eq!(redact_private_text(secret), REDACTED, "{secret}");
            assert_eq!(redact_private_text(&format!("看 {secret}，然后")), "看 [redacted]，然后", "{secret}");
            assert_eq!(redact_private_text(&format!("用{secret}。")), "用[redacted]。", "{secret}");
            assert_eq!(redact_private_text(&format!("(\"{secret}\")")), "(\"[redacted]\")", "{secret}");
        }
    }

    #[test]
    fn a_secret_goes_with_its_label() {
        for text in [
            "password: Hunter2!Fake",
            "DB_PASSWORD=Hunter2!Fake",
            "OPENAI_KEY=sk-FAKE0fake",
            "密钥：sk-FAKE0fake",
            "key:sk-FAKE0fake".trim_start_matches("key:"),
            "密码是 hunter2",
            "\"api_key\": \"abc".trim_start_matches('"'),
            "验证码：482913",
        ] {
            assert_eq!(redact_private_text(text), REDACTED, "{text}");
        }
        assert_eq!(redact_private_text("my password is hunter2"), "my [redacted]");
    }

    #[test]
    fn numbers_with_a_country_code_go_whole() {
        for number in [
            "+1 (415) 555-2671",
            "(415) 555-2671",
            "+1-415-555-2671",
            "+86 138 0013 8000",
            "+8613800138000",
            "+44 20 7946 0958",
            "+33 6 12 34 56 78",
            "+852 5123 4567",
        ] {
            assert_eq!(redact_private_text(number), REDACTED, "{number}");
            assert_eq!(redact_private_text(&format!("打{number}。")), "打[redacted]。", "{number}");
        }
    }

    #[test]
    fn a_one_time_code_goes_with_its_name() {
        for text in [
            "验证码482913",
            "验证码 482913",
            "验证码是482913",
            "验证码：４８２９１３",
            "verification code: 482913",
            "Verification code is 482913",
            "verification code 482 913",
            "Security code: G-482913",
            "OTP 4829",
        ] {
            assert_eq!(redact_private_text(text), REDACTED, "{text}");
        }
        assert_eq!(redact_private_text("您的验证码 482913，请勿泄露"), "您的[redacted]，请勿泄露");
    }

    #[test]
    fn dates_times_and_plain_numbers_stay() {
        for text in [
            "2026-12-23 14:30:00 +0800，2026-12-23 14",
            "v2.13.0，1,234,567 行，¥4,999.00，8080 端口",
            "2023 2024 2025 2026，100 200 300 400，1024 2048 4096 8192",
            "C++11 14 17 20，3-4 天，10-20-30，555-2671",
            "ISBN 978-7-115-42802-8，10.0.0.12，20261223 143000",
            "验证码登录，验证码的有效期是 5 分钟，error code 482913, Erlang/OTP 27",
            "the verification code expires in 10 minutes",
        ] {
            assert_eq!(redact_private_text(text), text);
        }
    }

    #[test]
    fn words_of_the_trade_stay() {
        for text in [
            "tokenizer TokenStream max_tokens secretary SK-II react@19.2.0",
            "app/src/session/pipeline.rs deepseek/deepseek-v4.1-flash-1214 claude-opus-5-6",
            "com.aetherallan.dao SFSpeechRecognitionRequest 2026-07-05 dbf5d503 Node.js",
            "这个 token 是用来计费的，密码要改",
            "我们明天下午四点在三楼会议室开会讨论预算和人员安排然后再决定下一步怎么做",
        ] {
            assert_eq!(redact_private_text(text), text);
        }
    }

    #[test]
    fn only_the_address_goes_from_a_sentence_without_spaces() {
        assert_eq!(redact_private_text("把文件发到dev@example.com给我看看"), "把文件发到[redacted]给我看看");
        assert_eq!(redact_private_text("见https://x.dev/p?q=1，谢谢"), "见[redacted]，谢谢");
    }

    #[test]
    fn a_private_key_goes_whole() {
        let key = "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNz\naC1rZXk\n-----END OPENSSH PRIVATE KEY-----";
        assert_eq!(redact_private_text(&format!("cat id\n{key}\n$")), "cat id\n[redacted]\n$");
    }
}
