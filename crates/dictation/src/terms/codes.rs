//! Passwords, licence keys and one-time codes among the words on screen. They are too short for
//! [`super::redact_private_text`] to tell in a text, but as a hint each is a word by itself, and
//! leaving out a name now and then costs nothing. Names mix letters and digits as well (iPhone17,
//! RTX4090, Llama-3.3-70B), only not as often.

/// Whether nobody would say `token`, ASCII letters and digits joined by `.`, `_`, `-` or `/`.
pub(super) fn looks_like_a_code(token: &str) -> bool {
    token.split(['.', '_', '/']).any(|part| {
        let pieces: Vec<&str> = part.split('-').collect();
        pieces.iter().any(|piece| is_long_number(piece) || is_mixed_up(piece)) || is_in_groups(&pieces)
    })
}

/// "482913" in "G-482913", but not a date as in "claude-sonnet-4-5-20250929".
fn is_long_number(piece: &str) -> bool {
    let is_date = piece.len() == 8 && (piece.starts_with("19") || piece.starts_with("20"));
    piece.len() >= 6 && piece.bytes().all(|b| b.is_ascii_digit()) && !is_date
}

/// Letters and digits take turns: "Hunter2Fake99", "7k2p". Short names do that too (utf8mb4,
/// R2D2), and so does the short form of a commit (dbf5d503).
fn is_mixed_up(piece: &str) -> bool {
    let turns = piece.as_bytes().windows(2).filter(|pair| pair[0].is_ascii_digit() != pair[1].is_ascii_digit()).count();
    let is_commit = piece.len() <= 12 && piece.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    turns >= 3 && !is_commit && (piece.len() >= 8 || piece.starts_with(|c: char| c.is_ascii_digit()))
}

/// Groups of one length, as keys are printed: "ABCD-EFGH-IJKL-MNOP", "x7k2-m9qd".
fn is_in_groups(pieces: &[&str]) -> bool {
    let length = pieces[0].len();
    if pieces.len() < 2 || length < 4 || pieces.iter().any(|piece| piece.len() != length) {
        return false;
    }
    let has_digit = |piece: &str| piece.bytes().any(|b| b.is_ascii_digit());
    let has_letter = |piece: &str| piece.bytes().any(|b| b.is_ascii_alphabetic());
    let in_capitals = pieces.iter().all(|piece| !piece.bytes().any(|b| b.is_ascii_lowercase()));
    pieces.iter().all(|piece| has_digit(piece) && has_letter(piece))
        || (pieces.len() >= 3 && in_capitals)
        || pieces.len() >= 4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_and_passwords_are_told_from_names() {
        for code in [
            "Hunter2Fake99",
            "G-482913",
            "7k2p-9xqd",
            "ABCD-EFGH-IJKL-MNOP",
            "abcd-efgh-ijkl-mnop",
            "FAKE1-FAKE2-FAKE3",
            "x7f9k2m4",
            "login/482913",
        ] {
            assert!(looks_like_a_code(code), "{code}");
        }
    }

    #[test]
    fn names_people_say_are_no_codes() {
        for name in [
            "GPT-5.5",
            "Qwen3.8",
            "iPhone17",
            "PostgreSQL16",
            "H100",
            "M5",
            "RTX4090",
            "B2B",
            "UTF-8",
            "sha256",
            "i18n",
            "k8s",
            "Llama-3.3-70B",
            "v2.13.0",
            "ES2024",
            "gpt-4o-mini",
            "utf8mb4",
            "R2D2",
            "x86_64",
            "arm64",
            "H.264",
            "WH-1000XM5",
            "i7-13700K",
            "DDR5-6000",
            "Qwen3-30B-A3B",
            "Q4_K_M",
            "claude-sonnet-4-5-20250929",
            "deepseek-v4.1-flash-1214",
            "dbf5d503",
            "DAO-1234",
            "read-only-mode",
            "read-only",
            "code-review",
            "1080p",
            "MP4",
            "web3",
            "P95",
            "OAuth2",
            "useEffect",
            "Next.js",
            "CVE-2026-12345",
            "openai/gpt-oss-120b",
        ] {
            assert!(!looks_like_a_code(name), "{name}");
        }
    }
}
