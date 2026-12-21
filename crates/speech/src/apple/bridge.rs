//! The Rust side of apple/AppleSpeech.swift: C calls that block until the Swift work is done.

use std::ffi::{CStr, CString, c_char};
use std::ptr;

use dictation::Language;

use crate::{Audio, RecognitionError, RecognitionRequest, SAMPLE_RATE};

/// How many hints go to the recognizer; it weighs the first ones most.
const HINT_LIMIT: usize = 100;

unsafe extern "C" {
    fn dao_speech_available() -> bool;
    fn dao_speech_prepare(locale: *const c_char, message: *mut *mut c_char) -> i32;
    fn dao_speech_transcribe(
        samples: *const f32,
        count: usize,
        sample_rate: f64,
        locale: *const c_char,
        hints: *const c_char,
        text: *mut *mut c_char,
    ) -> i32;
    fn dao_speech_free(text: *mut c_char);
}

pub(super) fn available() -> bool {
    // SAFETY: takes nothing, only asks the OS version.
    unsafe { dao_speech_available() }
}

pub(super) fn prepare(language: Language) -> Result<(), RecognitionError> {
    let locale = c_string(language.bcp47());
    let mut message = ptr::null_mut();
    // SAFETY: `locale` lives across the call; `message` is set to a string we free in `answer`.
    let code = unsafe { dao_speech_prepare(locale.as_ptr(), &mut message) };
    answer(code, message).map(drop)
}

pub(super) fn transcribe(audio: &Audio, request: &RecognitionRequest<'_>) -> Result<String, RecognitionError> {
    let locale = c_string(request.language.bcp47());
    let hints = c_string(
        &request.hints.iter().take(HINT_LIMIT).map(|hint| hint.replace('\n', " ")).collect::<Vec<_>>().join("\n"),
    );
    let samples = audio.samples();
    let mut text = ptr::null_mut();
    // SAFETY: the samples, locale and hints live across the call, which copies them before
    // returning; `text` is set to a string we free in `answer`.
    let code = unsafe {
        dao_speech_transcribe(
            samples.as_ptr(),
            samples.len(),
            f64::from(SAMPLE_RATE),
            locale.as_ptr(),
            hints.as_ptr(),
            &mut text,
        )
    };
    answer(code, text)
}

/// Turns a result code and its string into a result, and frees the string.
fn answer(code: i32, text: *mut c_char) -> Result<String, RecognitionError> {
    let owned = if text.is_null() {
        String::new()
    } else {
        // SAFETY: the Swift side returns a NUL-terminated strdup'ed string or null.
        let copy = unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned();
        // SAFETY: allocated by the Swift side with strdup, freed once here.
        unsafe { dao_speech_free(text) };
        copy
    };
    match code {
        0 => Ok(owned),
        1 => Err(RecognitionError::Setup(owned)),
        _ => Err(RecognitionError::Engine(owned)),
    }
}

/// Text for C: inner NUL bytes, never expected, are dropped rather than failing the call.
fn c_string(text: &str) -> CString {
    CString::new(text.replace('\0', "")).unwrap_or_default()
}
