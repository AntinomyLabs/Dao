//! An app's identity from its process: the executable's file name as the id and its
//! version-info description ("Visual Studio Code") as the name.

use std::ffi::c_void;
use std::path::Path;
use std::ptr;

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::{HSTRING, PWSTR};

/// (id, name) of process `pid`; the id is empty when the process cannot be read.
pub(super) fn names(pid: u32) -> (String, Option<String>) {
    let Some(path) = executable_path(pid) else {
        return (String::new(), None);
    };
    let path = Path::new(&path);
    let file = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = path.file_stem().map(|stem| stem.to_string_lossy().into_owned());
    let name = description(path).or(stem);
    (file, name)
}

fn executable_path(pid: u32) -> Option<String> {
    // SAFETY: plain call; the handle is closed below.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let mut buffer = [0u16; 1024];
    let mut size = buffer.len() as u32;
    // SAFETY: `buffer` holds `size` UTF-16 units, and the call writes at most that many.
    let read =
        unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut size) };
    // SAFETY: the handle came from OpenProcess above.
    let _ = unsafe { CloseHandle(process) };
    read.ok()?;
    Some(String::from_utf16_lossy(&buffer[..size as usize]))
}

/// The FileDescription string in the executable's version info, in its first language.
fn description(path: &Path) -> Option<String> {
    let path = HSTRING::from(path);
    // SAFETY: `path` is a valid wide string.
    let size = unsafe { GetFileVersionInfoSizeW(&path, None) };
    if size == 0 {
        return None;
    }
    let mut info = vec![0u8; size as usize];
    // SAFETY: `info` is writable for `size` bytes.
    unsafe { GetFileVersionInfoW(&path, None, size, info.as_mut_ptr().cast()) }.ok()?;

    let translation = query(&info, &HSTRING::from(r"\VarFileInfo\Translation"))?;
    if translation.1 < 4 {
        return None;
    }
    // SAFETY: the Translation value is at least one (language, code page) pair of u16s.
    let (language, code_page) = unsafe {
        let pair = translation.0.cast::<u16>();
        (pair.read_unaligned(), pair.add(1).read_unaligned())
    };
    let key = format!(r"\StringFileInfo\{language:04x}{code_page:04x}\FileDescription");
    let (text, units) = query(&info, &HSTRING::from(key))?;
    // SAFETY: string values are `units` UTF-16 units, the last of them NUL.
    let text = unsafe { std::slice::from_raw_parts(text.cast::<u16>(), units as usize) };
    let text = String::from_utf16_lossy(text).trim_end_matches('\0').trim().to_owned();
    (!text.is_empty()).then_some(text)
}

/// A value in version info: its address inside `info` and its length.
fn query(info: &[u8], key: &HSTRING) -> Option<(*const c_void, u32)> {
    let mut value: *mut c_void = ptr::null_mut();
    let mut length = 0u32;
    // SAFETY: `info` holds version info read by GetFileVersionInfoW; the result points into it.
    let found = unsafe { VerQueryValueW(info.as_ptr().cast(), key, &mut value, &mut length) };
    (found.as_bool() && !value.is_null()).then_some((value.cast_const(), length))
}
