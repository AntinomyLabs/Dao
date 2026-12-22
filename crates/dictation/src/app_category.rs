//! What kind of app the user is dictating into, so Dictate can match its tone. Decided on this
//! computer from the app's id; only the category's instruction and the app's name reach the model.

use AppCategory::{AiAssistant, Chat, Code, Document, Email, Terminal};

/// The kinds of app whose tone Dictate adapts to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AppCategory {
    Chat,
    Email,
    Code,
    /// What is on screen there is output: a selection cannot be typed over.
    Terminal,
    Document,
    AiAssistant,
}

impl AppCategory {
    /// The category of a known app. `app_id` is a macOS bundle id, a Windows executable name or
    /// path, or a Linux desktop id or WM_CLASS; case and a `.exe` or `.desktop` ending are ignored.
    pub fn from_app_id(app_id: &str) -> Option<Self> {
        let file_name = app_id.rsplit(['/', '\\']).next().unwrap_or(app_id);
        let id = file_name.trim().to_lowercase();
        // The id as given is tried first: Telegram's desktop id, "org.telegram.desktop", itself
        // ends in ".desktop".
        let without_ending = id.strip_suffix(".exe").or_else(|| id.strip_suffix(".desktop"));
        Self::of_known_app(&id).or_else(|| Self::of_known_app(without_ending?))
    }

    fn of_known_app(id: &str) -> Option<Self> {
        let by_prefix = PREFIXES.iter().find(|(prefix, _)| id.starts_with(prefix));
        let by_id = || APPS.iter().find(|(_, ids)| ids.contains(&id));
        by_prefix.map(|&(_, category)| category).or_else(|| by_id().map(|&(category, _)| category))
    }

    /// The instruction for the language model on how to write for this kind of app.
    pub fn tone_hint(self) -> &'static str {
        match self {
            Chat => "Instant message: casual punctuation, as typed in chat, and no period at the end of the message.",
            Email => "Email: complete sentences and paragraphs.",
            Code | Terminal => {
                "Code editor or terminal: change as little as possible, and never turn sentences into a list."
            }
            Document => "Document or notes: clear sentences and paragraphs; spoken enumerations become lists.",
            AiAssistant => {
                "Message to an AI assistant: clear sentences; several separate requests become a numbered list."
            }
        }
    }
}

/// Families of apps that share the start of their id.
const PREFIXES: &[(&str, AppCategory)] = &[
    ("com.jetbrains.", Code),       // JetBrains IDEs on macOS and as Flatpaks
    ("jetbrains-", Code),           // JetBrains IDEs' WM_CLASS on Linux: jetbrains-idea, …
    ("com.microsoft.vscode", Code), // VS Code and VS Code Insiders on macOS
];

/// Known apps, one per line, lowercased: the macOS bundle id, the Windows executable without
/// `.exe`, and the Linux desktop id or WM_CLASS, where the app has them.
#[rustfmt::skip]
const APPS: &[(AppCategory, &[&str])] = &[
    // Chat
    (Chat, &["com.tencent.xinwechat", "wechat", "weixin", "com.tencent.wechat"]),
    (Chat, &["com.tinyspeck.slackmacgap", "slack", "com.slack.slack"]),
    (Chat, &["com.hnc.discord", "discord", "com.discordapp.discord"]),
    (Chat, &["ru.keepcoder.telegram", "com.tdesktop.telegram", "telegram", "telegramdesktop", "org.telegram.desktop"]),
    (Chat, &["com.apple.mobilesms"]),                                    // Messages
    (Chat, &["net.whatsapp.whatsapp", "desktop.whatsapp", "whatsapp"]),
    (Chat, &["com.microsoft.teams2", "com.microsoft.teams", "ms-teams", "teams", "teams-for-linux"]),
    (Chat, &["com.electron.lark", "com.bytedance.lark", "feishu", "lark", "bytedance-feishu"]),
    (Chat, &["com.alibaba.dingtalkmac", "dingtalk", "com.alibabainc.dingtalk"]),
    (Chat, &["com.tencent.qq", "qq", "com.qq.qq"]),
    (Chat, &["jp.naver.line.mac", "line"]),
    (Chat, &["org.whispersystems.signal-desktop", "signal", "org.signal.signal"]),
    // Email
    (Email, &["com.apple.mail"]),
    (Email, &["com.microsoft.outlook", "outlook", "olk"]),
    (Email, &["org.mozilla.thunderbird", "thunderbird", "net.thunderbird.thunderbird"]),
    (Email, &["com.readdle.smartemail-mac"]),                            // Spark
    (Email, &["com.mimestream.mimestream"]),
    (Email, &["com.superhuman.electron", "superhuman"]),
    (Email, &["org.gnome.evolution", "evolution", "org.gnome.geary", "org.kde.kmail2"]),
    // Code editors
    (Code, &["com.apple.dt.xcode"]),
    (Code, &["code", "code - insiders", "code-insiders", "code-oss", "com.visualstudio.code"]), // VS Code
    (Code, &["com.vscodium", "codium", "com.vscodium.codium"]),
    (Code, &["com.todesktop.230313mzl4w4u92", "cursor"]),                // Cursor
    (Code, &["com.exafunction.windsurf", "windsurf"]),
    (Code, &["dev.zed.zed", "zed"]),
    (Code, &["com.sublimetext.4", "com.sublimetext.3", "sublime_text"]),
    (Code, &["com.panic.nova"]),
    (Code, &["notepad++"]),
    (Code, &["idea64", "pycharm64", "webstorm64", "goland64", "clion64", "rider64",
             "rustrover64", "phpstorm64", "datagrip64", "rubymine64"]),  // JetBrains on Windows
    (Code, &["com.google.android.studio", "studio64"]),                  // Android Studio
    // Terminals
    (Terminal, &["com.apple.terminal", "com.googlecode.iterm2"]),
    (Terminal, &["windowsterminal", "wt", "powershell", "pwsh", "cmd", "conhost"]),
    (Terminal, &["org.gnome.terminal", "gnome-terminal", "gnome-terminal-server", "org.gnome.console",
             "kgx", "org.gnome.ptyxis", "org.kde.konsole", "konsole", "xfce4-terminal",
             "com.gexperts.tilix", "tilix", "terminator", "xterm", "foot"]),
    (Terminal, &["dev.warp.warp-stable", "dev.warp.warp", "warp"]),
    (Terminal, &["com.mitchellh.ghostty", "ghostty"]),
    (Terminal, &["net.kovidgoyal.kitty", "kitty"]),
    (Terminal, &["org.alacritty", "alacritty"]),
    (Terminal, &["com.github.wez.wezterm", "org.wezfurlong.wezterm", "wezterm", "wezterm-gui"]),
    // Documents and notes
    (Document, &["com.apple.notes", "com.apple.iwork.pages", "com.apple.textedit"]),
    (Document, &["com.microsoft.word", "winword"]),
    (Document, &["com.microsoft.onenote.mac", "onenote"]),
    (Document, &["notion.id", "notion", "notion-app"]),
    (Document, &["md.obsidian", "obsidian", "md.obsidian.obsidian"]),
    (Document, &["net.shinyfrog.bear"]),
    (Document, &["com.evernote.evernote", "evernote"]),
    (Document, &["abnerworks.typora", "typora"]),
    (Document, &["libreoffice-writer", "org.libreoffice.libreoffice.writer", "swriter"]),
    (Document, &["notepad", "org.gnome.texteditor", "org.gnome.gedit", "gedit"]),
    // AI assistants
    (AiAssistant, &["com.anthropic.claudefordesktop", "claude"]),
    (AiAssistant, &["com.openai.chat", "chatgpt"]),
    (AiAssistant, &["ai.perplexity.mac", "perplexity"]),
];
