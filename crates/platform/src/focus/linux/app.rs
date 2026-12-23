//! An app's identity from its process: the Flatpak id or the desktop file its launcher
//! recorded, else the process name.

use std::fs;
use std::path::Path;

/// (id, name) of process `pid`; `name` is what the app calls itself on the accessibility bus.
pub(super) fn names(pid: Option<u32>, accessible_name: Option<String>) -> (String, Option<String>) {
    let id = pid.and_then(desktop_id).or_else(|| pid.and_then(process_name)).unwrap_or_default();
    let name = accessible_name.filter(|name| !name.trim().is_empty());
    (id, name)
}

fn desktop_id(pid: u32) -> Option<String> {
    let environment = fs::read(format!("/proc/{pid}/environ")).ok()?;
    desktop_id_in(&environment, pid)
}

fn process_name(pid: u32) -> Option<String> {
    let name = fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    let program = fs::read_link(format!("/proc/{pid}/exe")).ok();
    Some(whole_name(name.trim(), program.as_deref())).filter(|name| !name.is_empty())
}

/// The kernel cuts a process's `name` after 15 bytes. The file it runs has all of it, but is the
/// interpreter for a script, so it counts only where it goes on from what there is.
fn whole_name(name: &str, program: Option<&Path>) -> String {
    let file = program.and_then(Path::file_name).map(|file| file.to_string_lossy()).unwrap_or_default();
    // said of a program that was updated while it runs
    let file = file.strip_suffix(" (deleted)").unwrap_or(&file);
    if name.len() == 15 && file.starts_with(name) { file.to_owned() } else { name.to_owned() }
}

/// The desktop id in process `pid`'s NUL-separated environment block. GLib launchers record
/// the desktop file and the pid they started; children inherit both, so the file counts only
/// for that very process.
fn desktop_id_in(environment: &[u8], pid: u32) -> Option<String> {
    let variable = |wanted: &str| {
        environment.split(|&byte| byte == 0).find_map(|entry| {
            let value = entry.strip_prefix(wanted.as_bytes())?.strip_prefix(b"=")?;
            Some(String::from_utf8_lossy(value).into_owned())
        })
    };
    if let Some(id) = variable("FLATPAK_ID").filter(|id| !id.is_empty()) {
        return Some(id);
    }
    if variable("GIO_LAUNCHED_DESKTOP_FILE_PID")? != pid.to_string() {
        return None;
    }
    let file = variable("GIO_LAUNCHED_DESKTOP_FILE")?;
    let file = file.rsplit('/').next()?;
    let id = file.strip_suffix(".desktop").unwrap_or(file);
    (!id.is_empty()).then(|| id.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAUNCHED: &[u8] = b"HOME=/home/a\0GIO_LAUNCHED_DESKTOP_FILE=/usr/share/applications/org.gnome.TextEditor.desktop\0GIO_LAUNCHED_DESKTOP_FILE_PID=42\0";

    #[test]
    fn reads_the_launched_desktop_file() {
        assert_eq!(desktop_id_in(LAUNCHED, 42).as_deref(), Some("org.gnome.TextEditor"));
    }

    #[test]
    fn a_child_of_the_launched_process_does_not_inherit_its_id() {
        assert_eq!(desktop_id_in(LAUNCHED, 43), None);
    }

    #[test]
    fn a_name_the_kernel_cut_is_made_whole() {
        let whole = |name, program: &str| whole_name(name, Some(Path::new(program)));
        assert_eq!(whole("gnome-terminal-", "/usr/libexec/gnome-terminal-server"), "gnome-terminal-server");
        assert_eq!(whole("gnome-terminal-", "/usr/libexec/gnome-terminal-server (deleted)"), "gnome-terminal-server");
        assert_eq!(whole("terminator", "/usr/bin/python3.13"), "terminator", "a script");
        assert_eq!(whole("kitty", "/usr/bin/kitty-wrapped"), "kitty", "not cut");
        assert_eq!(whole_name("gnome-terminal-", None), "gnome-terminal-");
    }

    #[test]
    fn prefers_the_flatpak_id() {
        let environment = b"FLATPAK_ID=org.mozilla.firefox\0";
        assert_eq!(desktop_id_in(environment, 7).as_deref(), Some("org.mozilla.firefox"));
    }
}
