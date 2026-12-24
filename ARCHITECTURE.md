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
            ├─ recognize                                     speech::Recognizer (on-device, Apple's or online)
            ├─ write words the user taught, fix spellings    dictation::vocabulary
            ├─ clean up with a language model (optional)     cloud::llm + dictation::{prompt, check}
            ├─ insert into the field (paste)                 platform::insert
            ├─ save to history                               app::stores
            │   (a recording that was not recognized is kept there, to try again)
            └─ watch the field for the user's corrections    app::learning + dictation::learning
                (up to 45 s; a replaced word is offered for the dictionary)
```

Starting and stopping run on one thread, and turning a recording into text on another, as plain
sequential code (`app/src/session`). Nothing on that path waits on the UI. The next recording can
start while the last is still being worked on; the texts then go in one at a time, in the order
spoken, each into the field it was spoken in (`session/line.rs` and `session/place.rs` hold these
rules, with tests).

A recording is let go only when its text is in, or the user has had the chance to bring it back:
a cancelled one stays in memory while the capsule offers Undo, and a failed one goes to History
with a Retry button. A failure that comes soon and may pass, such as a broken connection, is
tried once more before anyone hears of it.

## One rewrite

The rewrite key works on the text the user has selected. What they say is recorded and recognized
as above, and then tells how to change that text instead of being typed (`app/src/session/rewrite.rs`):

```
rewrite key ──► start
            ├─ see that no dictation is still to be typed:   app::session
            │   it would go over the selection
            ├─ read the selection; without one, say so       platform::insert::selection
            ├─ see that a language model is set up           app::session::language_model
            └─ record, as for a dictation
either key ──► stop
            ├─ recognize, fix spellings, as for a dictation
            ├─ change the text as told                       cloud::llm + dictation::{prompt, check}
            ├─ put it in place of the selection              platform::insert::replace_selection
            └─ save both versions to history
```

Native fields say what is selected. Web pages and Electron apps may leave out line breaks there,
and some apps say nothing, so on macOS those are asked to copy (⌘C) and the clipboard is put back.
Elsewhere only what the field says counts: Ctrl+C stops the program in a terminal.

The new text goes in only if the same text is still selected at that moment. If not, or where
nothing can be edited, it goes to the clipboard.

The walkthrough lets the user try this on a sample (`ui/main/pages/onboarding/RewriteStep.tsx`).
While it is open, the sample counts as selected whenever 道 itself is in front
(`rewrite::Subject::Practice`); the result goes back to the page and not to history.

## Where things live

| Path | What it is | Depends on |
| --- | --- | --- |
| `crates/dictation` | Pure logic: context from the screen, prompts, checks on the model's output, spelling fixes, learning from corrections. No I/O, fully unit-tested. | — |
| `crates/speech` | Microphone capture, the `Recognizer` interface, on-device recognition, and Apple's own recognizer through a small Swift bridge (`apple/`, built by `build.rs` on macOS). | dictation |
| `crates/cloud` | Online services: speech recognition (OpenAI, OpenRouter), language models, and their model lists. | dictation, speech |
| `crates/platform` | The operating system: the hotkeys, reading other apps, inserting text, permissions, opening at login, running only once. One module per system. | dictation |
| `app` | The Tauri app: settings and stores, the dictation session, windows, tray, commands for the UI. | all of the above |
| `ui/main` | The main window (React): Home, History, Dictionary, Settings, About, first-run walkthrough. | `ui/shared` |
| `ui/capsule` | The floating capsule (plain TypeScript, no framework, so it shows instantly). | `ui/shared` |
| `ui/shared` | `api.ts` (every command and event, typed), `messages/` (what the capsule and History say went wrong, and the tray's menu), the design tokens and fonts. | — |
| `scripts` | What the build and the repository need: `licenses.js` lists the projects 道 is built from with their licenses, for the About page, anew in every build. A project without a license text stops the build. | — |

## Adding things

- **A speech recognition service or engine**: one module that implements `speech::Recognizer`,
  plus one line where the app picks the recognizer from the settings.
- **A language model service**: OpenAI-compatible services are a preset (base URL, the model
  families to suggest, any extra request fields) in `cloud::llm`. A service with its own wire
  format is one module that implements `cloud::llm::Codec`.
- **A model to suggest**: a family pattern such as `qwen/qwen*-flash` in the service's preset.
  Settings reads the service's own model list (`cloud::catalog`) and suggests the newest model
  of each family, so new versions need no update of Dao.
- **An operating system**: one module under each of `platform::{hotkey, focus, insert, instance, permissions, login}`.
  The rest of the app calls the same functions on every system.
- **An interface language**: an entry in `ui/shared/lang.ts` and its words in `ui/main/strings/` and
  `ui/shared/messages/`, one file per language; the type checker names whatever is missing. On
  macOS also `app/macos/<language>.lproj` for the system's own questions, listed in
  `app/tauri.conf.json`.
- **A setting**: a field in `app/src/settings.rs` and the same field in `ui/shared/api.ts`.

Interfaces exist only where there are several implementations today. Everything else is a plain
function or struct.

## Rules the code follows

- **The hot path stays lean.** No allocation or locking in the audio callback (it writes to a
  lock-free ring buffer); HTTPS connections are opened while you speak, not after; the window read
  runs in parallel with recording; the capsule window is created once and only shown and hidden.
- **The capsule is not in the way.** It never takes the focus, and only its pill takes clicks, not
  the see-through rest of its window (`app/src/windows/clicks.rs`).
- **Idle costs nothing.** The main window's page exists only while the window is open, and nothing
  animates or polls behind it, or in it once the user has been away from it for a minute. The
  on-device engine lets go of the graphics memory between dictations
  (`speech::local::rest_when_idle`).
- **Small modules.** One responsibility per file; split before a file grows past a few hundred
  lines. Plain names over clever ones.
- **Private text stays private.** Logs carry counts, never text. Single words from the screen go
  along as hints, unless "Learn words from the front window" is off; passages reach a language
  model only through the two opt-ins, fenced as reference material. Links, addresses, long
  numbers and secrets are taken out of the text first (`dictation::terms::private`). On macOS and
  Linux, only the user can read the history, the recordings and the settings (`app/src/files.rs`).
- **Nothing goes online by default.** New users get Apple's recognizer or an on-device model and
  no language model. Audio or text goes to an online service only after the user has read a
  short note on what that means (`cloud_notice_accepted`); the Rust side checks it too, so a
  hand-edited settings file cannot skip it. This computer and the local network do not count as
  online.
- **It runs on other computers than the one it was built on.** On x86 the on-device engine is built
  for processors with AVX2, not for the builder's own (`.cargo/config.toml`), and says so instead of
  ending the app where there is none (`speech::local::engine`).
- **Every check has a test.** Logic that decides what gets inserted lives in `crates/dictation`
  and is tested there without a microphone, a network or a window.
