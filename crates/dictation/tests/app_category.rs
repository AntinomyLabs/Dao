//! Apps are recognized by their id on macOS, Windows and Linux.

use dictation::AppCategory::{self, AiAssistant, Chat, Code, Document, Email, Terminal};

fn category(app_id: &str) -> Option<AppCategory> {
    AppCategory::from_app_id(app_id)
}

#[test]
fn windows_executables_are_recognized_by_name() {
    let cases = [
        ("WeChat.exe", Chat),
        ("Weixin.exe", Chat),
        ("slack.exe", Chat),
        ("Discord.exe", Chat),
        ("Telegram.exe", Chat),
        ("ms-teams.exe", Chat),
        ("Feishu.exe", Chat),
        ("Lark.exe", Chat),
        ("DingTalk.exe", Chat),
        ("QQ.exe", Chat),
        ("LINE.exe", Chat),
        ("WhatsApp.exe", Chat),
        ("OUTLOOK.EXE", Email),
        ("olk.exe", Email),
        ("thunderbird.exe", Email),
        ("Code.exe", Code),
        ("Cursor.exe", Code),
        ("Windsurf.exe", Code),
        ("zed.exe", Code),
        ("idea64.exe", Code),
        ("pycharm64.exe", Code),
        ("WindowsTerminal.exe", Terminal),
        ("powershell.exe", Terminal),
        ("pwsh.exe", Terminal),
        ("cmd.exe", Terminal),
        ("notepad++.exe", Code),
        ("WINWORD.EXE", Document),
        ("Notion.exe", Document),
        ("Obsidian.exe", Document),
        ("Claude.exe", AiAssistant),
        ("ChatGPT.exe", AiAssistant),
    ];
    for (app_id, expected) in cases {
        assert_eq!(category(app_id), Some(expected), "{app_id}");
    }
}

#[test]
fn linux_desktop_ids_and_window_classes_are_recognized() {
    let cases = [
        ("slack", Chat),
        ("com.slack.Slack", Chat),
        ("discord", Chat),
        ("org.telegram.desktop", Chat),
        ("TelegramDesktop", Chat),
        ("teams-for-linux", Chat),
        ("thunderbird", Email),
        ("org.mozilla.Thunderbird", Email),
        ("code", Code),
        ("Code", Code),
        ("code.desktop", Code),
        ("cursor", Code),
        ("dev.zed.Zed", Code),
        ("jetbrains-idea", Code),
        ("com.jetbrains.PyCharm-Community", Code),
        ("gnome-terminal-server", Terminal),
        ("org.gnome.Terminal.desktop", Terminal),
        ("org.kde.konsole", Terminal),
        ("konsole", Terminal),
        ("kitty", Terminal),
        ("Alacritty", Terminal),
        ("org.wezfurlong.wezterm", Terminal),
        ("com.mitchellh.ghostty", Terminal),
        ("libreoffice-writer", Document),
        ("obsidian", Document),
        ("md.obsidian.Obsidian", Document),
    ];
    for (app_id, expected) in cases {
        assert_eq!(category(app_id), Some(expected), "{app_id}");
    }
}

#[test]
fn mac_bundle_ids_are_recognized() {
    assert_eq!(category("com.tinyspeck.slackmacgap"), Some(Chat));
    assert_eq!(category("com.microsoft.VSCodeInsiders"), Some(Code));
    assert_eq!(category("com.todesktop.230313mzl4w4u92"), Some(Code));
    assert_eq!(category("com.apple.iWork.Pages"), Some(Document));
    assert_eq!(category("com.openai.chat"), Some(AiAssistant));
}

#[test]
fn paths_and_spacing_around_the_id_are_ignored() {
    assert_eq!(category(r"C:\Users\me\AppData\Local\Programs\cursor\Cursor.exe"), Some(Code));
    assert_eq!(category("/usr/share/applications/code.desktop"), Some(Code));
    assert_eq!(category("  Slack.exe "), Some(Chat));
}

#[test]
fn unknown_and_empty_ids_have_no_category() {
    assert_eq!(category("firefox"), None);
    assert_eq!(category("explorer.exe"), None);
    assert_eq!(category(".exe"), None);
    assert_eq!(category(""), None);
}
