<p align="center">
  <img src="app/icons/128x128@2x.png" width="112" alt="" />
</p>

<h1 align="center">道</h1>

<p align="center">
  Voice input for macOS, Windows and Linux.<br />
  Tap a key, speak, tap it again: the text is typed into the field you were in.
</p>

<p align="center">
  <img src=".github/main-window.png" width="88%" alt="道's main window" />
</p>

<p align="center">
  <img src=".github/capsule.png" width="320" alt="The capsule while you speak" /><br />
  <sub>While you speak, a small capsule at the bottom of the screen follows your voice.</sub>
</p>

Where only plain letters fit, the name is written Dao.

## How it works

1. Tap the right Option key (right Alt on Windows and Linux) on its own, in any app.
2. Speak. The capsule shows your voice; its ✕ or Esc cancels, and its ✓ finishes, as does
   tapping the key again.
3. The text is typed where your cursor is. If there is no text field, it is copied instead. You
   can start the next one right away.

## Features

**Recognition on your computer or online.** On-device models (SenseVoice Small, Qwen3-ASR 0.6B
or 1.7B, MOSS-Transcribe-Diarize or Whisper Large v3 Turbo, downloaded from Settings), Apple's
own recognizer on macOS, or an online service: OpenRouter or OpenAI. Online models get the names
and terms on your screen as hints, so they spell them right.

**Cleanup, if you want it.** A language model removes fillers, stutters and false starts and
fixes punctuation, but never adds words of its own; its answer is checked before it is typed.
It works with OpenRouter, Vercel AI Gateway, OpenAI, DeepSeek, Inference.net, a model on your own
computer, or any OpenAI-compatible address. Its instructions can be edited.

**Change text by saying how.** Select some text, tap the right Command key (right Ctrl on Windows
and Linux), and say what to do with it: "make it politer", "in English", "Friday, not Thursday".
The language model's version takes its place, and undo brings the old one back. Where text
cannot be edited, such as a web page, the new version is copied instead.

**A dictionary that learns.** Add words yourself, or fix a word right after a dictation and 道
offers to remember the fix.

**Nothing you said is lost.** A cancelled recording can be undone for a few seconds. One that
could not be recognized, say because you were offline, is kept in History until you try again or
delete it.

**Quiet while you speak.** Music and videos are muted during a recording and come back right after.

**Your keys.** Any modifier key on its own, or a key combination, for each of the two.

**At hand in the menu bar or tray.** The icon's menu copies what you said last, or one of the few
before it, and the capsule says so. It also switches cleanup, the language you speak and the
microphone, without opening the window.

**Live model lists.** The models each service offers are read from the service, so new ones
show up without an update.

**History** of what you dictated, which you can turn off.

**In English and Chinese.** The interface starts in your system's language, and the switch is at the
foot of the sidebar. The language you speak is a setting of its own.

## What leaves your computer

| You use | What is sent |
| --- | --- |
| On-device recognition | Nothing. The recording stays on your computer. |
| Online recognition | The recording, its language, the name of the app you are typing in, and up to 50 words picked from your screen. |
| Cleanup | The recognized text, the app's name and words picked from your screen. |
| Changing selected text | The text you selected, as it is, what you said to do with it, the app's name and words picked from your screen. |
| Cleanup, with the options turned on | Also the text around the cursor (400 characters before, 120 after) or up to 4,000 characters of the window you are dictating into. Both options are off by default. |

- Password fields are never read. Links, email addresses and anything that looks like a secret
  are replaced before text leaves your computer, except in text you select to be changed: it
  has to come back whole.
- Requests through OpenRouter only go to providers that do not train on them.
- API keys are kept in the system's keychain.
- Settings has a note on what is sent, and nothing you say goes online before you have read it.

## Build

You need Rust, Node.js 20 or newer, CMake and a C++ compiler; on macOS the Xcode command line
tools, and on Linux the packages listed in
[Tauri's prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
npm install
npm run tauri build
```

On macOS, sign the app with your own certificate, so that permissions you grant survive a
rebuild. Put its SHA-1 in `app/tauri.local.json`, which is not committed:

```json
{ "bundle": { "macOS": { "signingIdentity": "YOUR CERTIFICATE'S SHA-1" } } }
```

On Linux, the hotkey is read from the keyboard itself and the paste shortcut typed by a virtual one,
which needs a udev rule (`crates/platform/linux/70-dao-input.rules`). The deb and rpm packages
install it; otherwise Settings › Permissions has a command for it. Your other programs can then read
the keyboard too. On Wayland the windows go through XWayland, since Wayland does not let the capsule
stay on top.

On macOS, `npm run app` builds `target/debug/bundle/macos/道.app`. 道 asks for the microphone,
Accessibility (to read the field you dictate into and type the text) and Input Monitoring (for
the key); Settings › Permissions shows what is missing.

## Develop

```sh
cargo test --workspace     # the Rust side
npm run typecheck          # the interface
npm test                   # its logic, and the list of licenses
npm run dev                # the interface alone in a browser, with made-up data
```

[ARCHITECTURE.md](ARCHITECTURE.md) explains how a dictation runs and where the code for each part
lives.

## License

道 is open source under the [Apache License 2.0](LICENSE). The on-device models are not part of it:
they are downloaded separately, each under its own license. The projects 道 is built from are listed
with their licenses in the app, under About; the build collects them (`scripts/licenses.js`).
