//! Tries Apple's recognizer on a recording: a 16 kHz mono float WAV, such as one made with
//! `say -v Tingting -o speech.wav --data-format=LEF32@16000 "你好"`.
//!
//!   cargo run -p speech --example apple -- speech.wav zh-CN

use std::time::Instant;

use dictation::Language;
use speech::apple::{self, AppleRecognizer};
use speech::{Audio, RecognitionRequest, Recognizer};

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("a WAV file");
    let language = match args.next().as_deref() {
        Some("en-US" | "en") => Language::English,
        _ => Language::SimplifiedChinese,
    };
    println!("available: {}", apple::available());

    let started = Instant::now();
    println!("prepare: {:?} in {:?}", apple::prepare(language), started.elapsed());

    let audio = Audio::new(read_wav(&std::fs::read(&path).expect("readable file")));
    let hints = ["PostgreSQL".to_owned(), "Tauri".to_owned()];
    let request = RecognitionRequest { language, hints: &hints, app_name: None, insists: false, is_wanted: &|| true };
    for round in 1..=2 {
        let started = Instant::now();
        let text = AppleRecognizer.recognize(&audio, &request);
        println!("round {round}: {:.1} s of audio in {:?}: {text:?}", audio.seconds(), started.elapsed());
        if let Ok(text) = text {
            // what the app does next: fix spellings toward the user's dictionary
            let fixed = dictation::vocabulary::correct(&text, &["PostgreSQL", "Tauri"], &[], |_| false).text;
            println!("  with the dictionary: {fixed:?}");
        }
    }
}

/// The samples of a float32 WAV's data chunk.
fn read_wav(bytes: &[u8]) -> Vec<f32> {
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        if &bytes[at..at + 4] == b"data" {
            let data = &bytes[at + 8..(at + 8 + size).min(bytes.len())];
            return data.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect();
        }
        at += 8 + size + (size & 1);
    }
    Vec::new()
}
