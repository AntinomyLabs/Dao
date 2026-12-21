# Architecture

道 is a voice input app for macOS, Windows and Linux. Press a modifier key on its own, speak,
press it again, and the text appears in whatever field you were typing in.

It is a Tauri 2 app: the work is done in Rust, and the windows are drawn by the system's web
view. The UI is small (a settings window and a floating capsule), so the web view costs little;
everything on the path from your voice to the inserted text is Rust.

## One dictation

```
hotkey ──► start
            ├─ remember the focused field and app            platform::focus
            ├─ read words and text around the cursor         platform::focus → dictation::context
            ├─ read the front window, in the background      platform::focus (≤ 0.3 s)
            ├─ start the microphone                          speech::Recorder
            └─ show the capsule                              app::windows
hotkey ──► stop
            ├─ recognize                                     speech::Recognizer (local or online)
            ├─ fix spellings of known words                  dictation::vocabulary
            ├─ clean up with a language model (optional)     cloud::llm + dictation::{prompt, check}
            ├─ insert into the field (paste)                 platform::insert
            └─ save to history                               app::stores
```

The session runs on its own thread as plain sequential code (`app/src/session.rs`). Nothing on
that path waits on the UI.

## Where things live

| Path | What it is | Depends on |
| --- | --- | --- |
| `crates/dictation` | Pure logic: context from the screen, prompts, checks on the model's output, spelling fixes, styles. No I/O, fully unit-tested. | — |
| `crates/speech` | Microphone capture, the `Recognizer` interface, on-device recognition. | dictation |
| `crates/cloud` | Online services: speech recognition (OpenAI, OpenRouter) and language models. | dictation, speech |
| `crates/platform` | The operating system: the hotkey, reading other apps, inserting text, permissions. One module per system. | dictation |
| `app` | The Tauri app: settings and stores, the dictation session, windows, tray, commands for the UI. | all of the above |
| `ui/main` | The main window (React): Home, History, Dictionary, Styles, Settings, About, first-run walkthrough. | `ui/shared` |
| `ui/capsule` | The floating capsule (plain TypeScript, no framework, so it shows instantly). | `ui/shared` |
| `ui/shared` | `api.ts` (every command and event, typed), the design tokens and fonts. | — |

## Adding things

- **A speech recognition service or engine**: one module that implements `speech::Recognizer`,
  plus one line where the app picks the recognizer from the settings.
- **A language model service**: OpenAI-compatible services are a preset (base URL, default
  model, any extra request fields) in `cloud::llm`. A service with its own wire format is one
  module that implements `cloud::llm::Codec`.
- **An operating system**: one module under each of `platform::{hotkey, focus, insert, permissions}`.
  The rest of the app calls the same functions on every system.
- **A setting**: a field in `app/src/settings.rs` and the same field in `ui/shared/api.ts`.

Interfaces exist only where there are several implementations today. Everything else is a plain
function or struct.

## Rules the code follows

- **The hot path stays lean.** No allocation or locking in the audio callback (it writes to a
  lock-free ring buffer); HTTPS connections are opened while you speak, not after; the window read
  runs in parallel with recording; the capsule window is created once and only shown and hidden.
- **Small modules.** One responsibility per file; split before a file grows past a few hundred
  lines. Plain names over clever ones.
- **Private text stays private.** Logs carry counts, never text. Text from the screen reaches a
  language model only through the two opt-ins, redacted, and fenced as reference material.
- **Every check has a test.** Logic that decides what gets inserted lives in `crates/dictation`
  and is tested there without a microphone, a network or a window.
