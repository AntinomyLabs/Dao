//! Linux: a desktop entry in the user's autostart folder, which every desktop reads at login.

use std::path::PathBuf;
use std::{env, fs, io};

use super::AT_LOGIN;
use crate::PlatformError;

const FILE: &str = "com.aetherallan.dao.desktop";

pub(super) fn is_on() -> Option<bool> {
    Some(file()?.exists())
}

pub(super) fn set(on: bool) -> Result<(), PlatformError> {
    let file = file().ok_or_else(|| PlatformError::System("no home folder".into()))?;
    let done = if on {
        file.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(&file, entry()?))
    } else {
        match fs::remove_file(&file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    };
    done.map_err(|error| PlatformError::System(error.to_string()))
}

fn file() -> Option<PathBuf> {
    let config = env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|path| path.is_absolute());
    let config = config.or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".config")))?;
    Some(config.join("autostart").join(FILE))
}

fn entry() -> io::Result<String> {
    // An AppImage runs from a mount that is gone after it quits; the variable names the file itself.
    let program = env::var_os("APPIMAGE").map_or_else(env::current_exe, |path| Ok(path.into()))?;
    Ok(format!("[Desktop Entry]\nType=Application\nName=道\nExec={} {AT_LOGIN}\n", quoted(&program.to_string_lossy())))
}

/// A path as `Exec` takes it: in quotes, with the characters special inside them escaped. The
/// backslash is escaped once more, as in every string of a desktop entry, and `%` is doubled.
fn quoted(path: &str) -> String {
    let mut out = String::from("\"");
    for c in path.chars() {
        match c {
            '"' | '`' | '$' => out.extend(["\\\\", c.encode_utf8(&mut [0; 4])]),
            '\\' => out.push_str("\\\\\\\\"),
            '%' => out.push_str("%%"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_are_quoted_for_the_desktop_entry() {
        assert_eq!(quoted("/opt/my apps/dao"), r#""/opt/my apps/dao""#);
        assert_eq!(quoted("/a$b/100%"), r#""/a\\$b/100%%""#);
    }
}
