<div align="center">

<img src="docs/logo.svg" width="96" alt="Dictate logo">

# Dictate

**Tiny. Fast. Entirely on your computer.**<br>
Hold a key, speak, let go: the text is typed into whatever app you're in.<br>
A 2 MB program, a 40 MB download with the speech model, and your words on screen in about a tenth of a second.<br>
No cloud, no account, no GPU. For Windows, with macOS and Linux in beta.

| 🪶 **2 MB** | ⚡ **0.1 s** | 🔒 **100% local** | 🌍 **75** |
|:---:|:---:|:---:|:---:|
| the whole program | to recognize a 5 s phrase | your voice stays with you | languages |

<a href="https://github.com/PabloSensei/dictate/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/PabloSensei/dictate?label=release&color=FF453A"></a>
<a href="https://github.com/PabloSensei/dictate/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/PabloSensei/dictate/total?color=FF453A"></a>
<a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-1F1F23"></a>
<img alt="Platform: Windows 10/11, macOS and Linux in beta" src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-1F1F23">
<img alt="Speech: offline" src="https://img.shields.io/badge/speech-100%25%20offline-2EA44F">

<a href="https://github.com/PabloSensei/dictate/releases/latest"><b>Download</b></a> •
[Features](#features) •
[Quick start](#quick-start) •
[Usage](#usage) •
[Configuration](#configuration) •
[Privacy](#privacy-and-security) •
[Accuracy and speed](#accuracy-and-speed) •
[Building](#building-from-source) •
[FAQ](#troubleshooting)

<br>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/bubble-dark.gif">
  <img alt="The dictation bubble: a red dot and level bars while you speak, with the recognized text appearing underneath in real time, then a blue wave while the final text is recognized" src="docs/bubble-light.gif" width="588">
</picture>

</div>

## Why Dictate?

Good dictation usually means a choice: send your voice to someone else's server, or
download gigabytes and keep a graphics card busy. Dictate does neither.

- 🪶 **It is really small.** The program is a single 2 MB file written in Rust: no Electron,
  no Python, no installer. With the speech model the whole download is about 40 MB,
  and it works the moment you unpack it. While it waits in the tray it takes roughly
  100 MB of memory.
- ⚡ **It is really fast.** A five-second phrase is recognized in about **0.1 s** on four
  threads of a desktop CPU, around 50 times faster than you can say it. Even a single
  thread needs only 0.13 s. The text is there when you let go of the key, and it appears
  under the bubble while you are still speaking.
- 🔒 **It is really local.** Recording, recognition and typing all happen on your computer.
  There is no account, no telemetry and no server to send your voice to. Pull the network
  cable out and it keeps working. The only things it ever downloads are updates and extra
  language packs, and updates can be turned off.
- ⌨️ **It works everywhere you type.** Text goes in as keyboard input: editors, browsers,
  chats, terminals. The clipboard is left alone unless you ask for it.
- 👻 **It stays out of the way.** A tray icon and a small animated bubble while it listens.
  That's all.

It is open source under the MIT license, so you don't have to take any of this on trust:
[read it](src) and [build it yourself](#building-from-source).

## Features

- 🎙️ **Push-to-talk or toggle.** Hold the key while you speak, or tap once to start and once
  to finish. Esc cancels. Shortcuts like Right Ctrl + C keep working.
- 💬 **Live preview.** See the recognized text under the bubble while you are still speaking.
- 🌍 **75 languages.** TinyASR recognizes one language at a time. Pick it explicitly, or use
  auto: English and Russian plus your system, interface and keyboard languages.
- 🧠 **Vocabulary hints.** Give the model a short prompt with your names and jargon, and it
  will spell them your way.
- ✏️ **Autocorrect rules.** `replace = cube control => kubectl` fixes words the model
  keeps getting wrong.
- 🔇 **Voice activity detection.** Silero VAD skips silence and noise.
- 🕘 **History.** Every dictation with its time, searchable, one click to copy. Kept in
  memory by default and saved to disk only if you choose to.
- 📋 **Copy to clipboard.** Optionally copy each dictation as well as typing it, ready to
  paste anywhere. Copies are kept out of Windows' cloud clipboard sync.
- ⚙️ **Native settings window.** Inspired by macOS, with a sidebar, light and dark themes,
  and live switching between English, Русский, Polski, and Українська.
- 🎤 **Pick the microphone.** Use the system default or a specific one; if it's unplugged,
  Dictate falls back to the default.
- 🔄 **Automatic updates.** A new version downloads quietly in the background and installs
  when you are not dictating. You can also set it to ask first or turn updates off.
- 🚀 **Start with Windows.** One switch, per user, no admin rights needed.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/settings-dark.png">
    <img alt="Settings window: a sidebar with General, Recognition, Application and History pages; the General page shows the shortcut key, hold or toggle mode, microphone, bubble position and live text" src="docs/settings-light.png" width="49%">
  </picture>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/history-dark.png">
    <img alt="History page: a search field, a Clear button, and recent dictations with their time and a Copy button" src="docs/history-light.png" width="49%">
  </picture>
</p>

## Quick start

**1. Download** the zip for your platform from
[**Releases**](https://github.com/PabloSensei/dictate/releases/latest) and unpack it
anywhere, for example to `%LOCALAPPDATA%\Programs\dictate`. There is no installer:
settings and models stay inside that folder. Every archive has a `.sha256` file next to it.

| Download | For |
|---|---|
| `dictate-v0.4.0-windows-x64.zip` (about 40 MB) | Windows 10/11 x64, any CPU with AVX2, no GPU needed |
| `dictate-0.4.0-macos-arm64.zip` | Apple Silicon Macs, macOS 11+ |
| `dictate-0.4.0-macos-x86_64.zip` | Intel Macs, macOS 11+ |
| `dictate-0.4.0-linux-x86_64.tar.gz` | x86_64 with AVX2, glibc 2.35+, **X11 session** (Wayland isn't supported yet) |

**2. Run `dictate.exe`** (or `dictate`), click into any text field, hold **Right Ctrl**,
speak, and release. On macOS allow Accessibility, Input Monitoring and the microphone
when asked; the default key is **Right Option**.

> [!NOTE]
> The exe isn't code-signed yet, so SmartScreen may warn about an unknown publisher on
> the first run. Click **More info**, then **Run anyway**. You can also
> [build it yourself](#building-from-source) from this source.

> [!TIP]
> Left-click the tray icon to open the settings, where you can pick another key or your
> language. Setting the speech language explicitly is more reliable than auto on short
> phrases, and most languages other than English and Russian need it.

### macOS and Linux (beta)

The macOS and Linux builds have a tray icon, the hotkey, typing, the bubble with live
text, the microphone choice, history, the clipboard option and updates. The settings
window isn't ported yet: settings live in `dictate.ini`, which the tray menu opens, and
the tray menu lists recent dictations and the microphones. Each archive has a `README.txt`
with the steps.

### Requirements

| | Requirement |
|---|---|
| **OS** | Windows 10/11 x64, macOS 11+, or Linux x86_64 with glibc 2.35+ and X11 |
| **CPU** | x64 with AVX2, or any Apple Silicon / Intel Mac. No GPU needed. |
| **Disk** | About 40 MB for the app and its models |

## Usage

| | How |
|---|---|
| **Dictate** | Hold the hotkey (default **Right Ctrl**; **Right Option** on macOS) and speak. Release it to type the text. |
| **Toggle mode** | Tap to start, tap again to finish. **Esc** cancels. |
| **Settings** | Left-click the tray icon, or run `dictate.exe` again. |
| **History** | Tray menu → **History…**, or the History page in the settings. Search, copy, or clear. |
| **Tray menu** | Right-click: settings, history, interface language, microphone, start with Windows / at login, check for updates, log, restart, quit. |

The **tray icon** shows the state at a glance: 🟠 loading the model, ⚪ ready,
🔴 listening, 🔵 recognizing, 🟣 error (hover over it for details).

The **bubble** appears on the monitor where your mouse is, at the bottom or in the center
of the screen. It never takes focus and lets clicks pass through. In hold mode it only shows
up after `min_hold_ms`, so ordinary shortcuts like Ctrl + C don't make it flash.

### Updates

By default Dictate checks for a new version at startup (after 8 s) and once a day. If
there is one, it downloads and verifies it in the background and installs it when you are
idle: not recording or recognizing, no settings window or menu open, and at least 60
seconds after your last dictation. After the restart it shows a short notification with
the new version. If you pick **Update to …** from the tray menu while it waits, it installs
at once.

In **Settings → Application → Updates** you can pick:

- **Automatic** — check, download and install by themselves (the default);
- **Ask** — check and tell you, then you click Update in the tray menu;
- **Off** — never check.

The same is in `dictate.ini` as `check_updates` and `auto_update`. On macOS builds are
signed ad hoc, so each update asks for Accessibility and Input Monitoring again;
automatic installation is disabled there and Dictate always asks first. If an automatic
update was attempted but the version did not change after restarting, Dictate asks
instead of retrying in a loop.

## Configuration

Everything is in `dictate.ini` next to `dictate.exe` (on macOS and Linux in the app's data
folder), created on the first run with a comment for every option. The settings window
edits the same file and keeps your comments.

| Key | Default | What it does |
|---|---|---|
| `tinyasr_dir` | `models\tinyasr` | Folder with the TinyASR models: the language pack, `silero_vad.onnx` and `tinylid.bin`. Relative paths start at the ini file. |
| `language` | `auto` | `auto`, or a code such as `en`, `ru`, `de`, `pl`, `uk`, … |
| `prompt` | *(empty)* | Vocabulary and style hint, e.g. `Hi! Notes: Kubernetes, PostgreSQL, Grafana.` |
| `replace` | — | Autocorrect rule `heard => wanted`. Repeat the line for more rules. |
| `hotkey` | `RCtrl` | `RCtrl` `LCtrl` `RAlt` `RShift` `LShift` `Apps` `F1`–`F24` `Pause` `ScrollLock` `Insert` `XButton1` `XButton2` `MButton`, or `0xA3` |
| `mode` | `hold` | `hold` or `toggle` |
| `min_hold_ms` | `300` | Shorter presses are ignored in hold mode. |
| `max_record_s` | `120` | Recording stops after this many seconds. |
| `beam_size` | `5` | `1` is greedy and fastest; `5` is a bit more accurate. |
| `threads` | `4` | CPU threads |
| `append_space` | `true` | Adds a space after each phrase. |
| `clipboard` | `false` | Also copies each dictation to the clipboard. |
| `history` | `session` | `session` keeps it in memory until the app quits, `disk` also saves it, `off` keeps nothing |
| `overlay` | `bottom` | Bubble position: `bottom`, `center` or `off` |
| `live_preview` | `true` | Shows text under the bubble while you speak. |
| `check_updates` | `true` | Ask GitHub for a new version at startup and once a day; false = never check |
| `auto_update` | `true` | Install new versions automatically when idle (needs `check_updates`); false = ask first |
| `microphone` | *(empty)* | System default, or a microphone name |
| `ui_language` | `auto` | `auto` follows the system; or `en`, `ru`, `pl`, `uk` |

Builds with the optional Whisper feature also accept `backend`, `model`, `model_sha256`,
`vad_model`, `vad_model_sha256` and `use_gpu`; in the standard TinyASR build they are still
parsed but have no effect.

### Languages

TinyASR recognizes one language at a time and uses one pack for a few close languages.
For example, `pl` uses `pl-cs-sk.tzf` and `be` uses `be.tzf`. The default `en-ru-uk` pack
is bundled, and other packs are fetched from Hugging Face on first use if the language is
set.

With `language = auto`, TinyLID guesses the spoken language, but only among a small list:
**English, Russian**, the system UI language, the interface language, and the languages of
your installed keyboard layouts (Windows). That keeps the choice narrow and reliable; if
you speak something else, set `language` to it.

### Prompt and autocorrect rules in detail

**Prompt.** TinyASR has no text continuation prompt, but it can bias decoding toward
phrases it is given. Use it as a vocabulary: list the names, terms and spellings you say
often. For mixed Russian and English speech, a prompt with your English terms helps the
most:

```ini
prompt = Привет! Текст по-русски, термины по-английски: Docker, GitHub, pull request.
```

**Autocorrect rules** fix what a prompt can't. Matching ignores case (and Russian ё/е),
works on whole words only, and a space also matches a hyphen. If the matched text starts
with a capital letter, so does the replacement:

```ini
replace = cube control => kubectl
replace = graph ana => Grafana
```

## Privacy and security

Dictate was written for people who would rather not trust a dictation app blindly.

- **Your voice never leaves the computer.** Audio is recorded, recognized and discarded
  locally. The app has no networking code of its own.
- **Network use goes through the system's `curl`**: checking GitHub for a new version and
  downloading it, and fetching a language pack from Hugging Face when the chosen language
  is not already in `tinyasr_dir`. Only `check_updates = false` stops the update check;
  automatic installation is also controlled by `auto_update`. No audio or dictated text is
  ever sent, and the update request carries no personal data beyond the usual HTTP request.
- **Downloads are verified.** Updates are installed only if their SHA-256 matches the
  `.sha256` published with the release; TinyASR model files are checked against the sums
  built into the app. `dictate.ini` and the models are kept across updates.
- **The microphone is open only while you dictate**, so the Windows microphone indicator is
  lit only then.
- **No keyboard hook.** One key is polled with `GetAsyncKeyState`. Text is typed with
  `SendInput` (Unicode). The clipboard is never read; Dictate writes to it only when you
  turn on **Copy to clipboard** or press **Copy** in the history, and marks those copies so
  Windows doesn't sync them to the cloud clipboard.
- **Dictated text stays in memory.** The history lives in RAM and is gone when the app
  quits, unless you set it to **On disk**, which keeps a plain-text file
  `%LOCALAPPDATA%\dictate\history.txt` (not encrypted). Restarting after saving the
  settings hands the in-memory history to the new process through a pipe, not a file. An
  automatic update hands it over through a user-only temporary file that the new process
  reads once and deletes.
- **The log contains no text.** `%LOCALAPPDATA%\dictate\dictate.log` records only
  timings and errors.
- **Nothing runs elevated.** Autostart is one value under `HKCU\…\Run`.

> [!NOTE]
> Windows doesn't let a normal app type into windows that run as administrator (UIPI).
> Dictation into elevated apps needs Dictate to run elevated too.

## Accuracy and speed

Measured with `dictate-bench` on one speaker's 20 short Russian phrases full of English
technical terms (about 5 s each):

| Recognizer | Setup | WER | Time per phrase |
|---|---|---:|---:|
| TinyASR (0.4.0, bundled) | 4 threads of an Intel i7-13700KF, CPU only | 20.1% | ~0.09 s |
| Whisper large-v3-turbo (0.3.0) | RTX 4070 Ti, beam 5 + prompt | 11.3% | 0.17 s |

This is a rough guide from one speaker. On plain Russian the two are close. TinyASR loses
more on mixed-language speech: English technical terms inside Russian are where the older
Whisper setup is clearly more accurate, if you have an NVIDIA GPU. Version 0.3.0 stays
available on GitHub Releases for that case. The `prompt` works with TinyASR as a
vocabulary: list your terms there.

### Benchmark your own voice

Your voice and vocabulary matter more than any published benchmark. `dictate-bench`
records your phrases and then compares models on them:

```powershell
$app = "$env:LOCALAPPDATA\Programs\dictate"
& $app\dictate-bench.exe record my-voice .\bench\phrases-en.txt   # Enter starts and stops each phrase
& $app\dictate-bench.exe run my-voice $app\models\tinyasr\en-ru-uk.tzf --lang en
```

`run` prints WER, CER, and milliseconds per phrase for each model, and saves every
transcript to a TSV file.

## Building from source

You need Rust and, on Windows, Visual Studio Build Tools (C++). In **PowerShell**:

```powershell
winget install Rustlang.Rustup
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

`build.ps1` loads the MSVC developer environment and runs `cargo <command> --release`.
Run these from the repository folder:

```powershell
.\build.ps1                               # dictate.exe + dictate-bench.exe (TinyASR, no GPU)
.\build.ps1 test                          # unit tests
.\build.ps1 clippy --all-targets --no-deps
.\download-models.ps1                     # models for the source tree / installer
.\install.ps1                             # copy to %LOCALAPPDATA%\Programs\dictate and start
.\package.ps1                             # the portable release zip (+ 0.3.0-compatible aliases)
.\build.ps1 build --features whisper      # optional Whisper support (needs CMake, Ninja, libclang)
.\build.ps1 build --features cuda         # optional Whisper with CUDA (also needs nvcc)
```

The standard build needs only the MSVC environment. Whisper is optional behind
`--features whisper` (or `cuda`/`metal`); it is not part of the release packages.

**macOS** needs Xcode's command line tools and Rust. **Linux** needs Rust and the ALSA
headers (`sudo apt install libasound2-dev` on Ubuntu). Then, in a terminal:

```sh
cargo build --release
tools/package-macos.sh                             # Dictate.app and its zip
tools/package-linux.sh                             # the Linux tarball
MODELS="$PWD/models" tools/e2e-x11.sh target/release/dictate speech.wav # end-to-end test on Xvfb
```

Both package scripts call `./download-models.sh` to fetch the default models into
`models/tinyasr` and copy them into the package.

<details>
<summary><b>Build details</b></summary>

<br>

- **Models.** The Windows zip has `models\tinyasr\` next to the exe; Linux has
  `models/tinyasr/` next to the binary; the macOS app has
  `Contents/Resources/models/tinyasr/`. On Linux and macOS the app copies any missing
  file from that bundled folder into the user's data folder on first run.
- **Optional Whisper.** `whisper-rs` is an optional dependency; the default features build
  TinyASR only. `--features whisper` needs CMake, Ninja and libclang for whisper.cpp;
  `cuda` additionally needs the CUDA Toolkit. `\build.ps1` detects these features and only
  then asks for those tools.
- **Tests.** `.\build.ps1 test --lib autostart '--' --ignored` also runs a test that writes
  to the real `HKCU\…\Run` key and cleans up afterwards.

</details>

<details>
<summary><b>Project layout</b></summary>

<br>

| Path | What's inside |
|---|---|
| `src/main.rs` | Tray icon, hotkey thread, engine thread, single instance |
| `src/engine.rs` | TinyASR wrapper: model loading, language detection, padding, live preview |
| `src/whisper.rs` | Optional whisper.cpp backend (`--features whisper`) |
| `src/tinyasr_packs.rs` | Embedded model list, checksums, language names, download/copy |
| `src/trigger.rs` | Hold/toggle state machine for the hotkey (unit-tested) |
| `src/audio.rs` | 16 kHz mono capture, level meter, live buffer |
| `src/inject.rs` | Unicode typing |
| `src/win/overlay.rs`, `src/bubble.rs` | Layered click-through window and its renderer |
| `src/win/settings.rs`, `src/paint.rs` | Custom-painted settings window |
| `src/config.rs` | `dictate.ini` parsing and in-place saving that keeps comments |
| `src/update.rs` | GitHub release checks, download, verified install, idle install |
| `src/download.rs` | System curl helper and download script lookup |
| `src/i18n.rs` | Interface strings in four languages (a test checks they are complete) |
| `src/replace.rs` | Autocorrect rules |
| `src/autostart.rs` | Start with Windows (`HKCU\…\Run`) |
| `src/history.rs`, `src/clipboard.rs` | Dictation history and clipboard copies |
| `src/bin/bench.rs` | `dictate-bench`: record, compare models, render the bubble |

</details>

## Troubleshooting

<details>
<summary><b>Nothing is typed in one particular app</b></summary>

<br>

That app probably runs as administrator; see the note under
[Privacy and security](#privacy-and-security). A notification and the log say
`input blocked` when this happens.
</details>

<details>
<summary><b>The tray icon is purple</b></summary>

<br>

Something failed at startup, most often a missing or damaged model. Hover over the icon
or open **Log** from the tray menu. If a language pack failed to download (offline), Dictate
retries automatically every 60 seconds; you can also check `tinyasr_dir` in `dictate.ini`.
</details>

<details>
<summary><b>Short phrases come out in the wrong language</b></summary>

<br>

Set **Speech language** in the settings instead of auto-detection. Auto only considers
English, Russian, your system/interface language and your keyboard languages; set
another language explicitly to use its pack.
</details>

<details>
<summary><b>A word is always misspelled</b></summary>

<br>

Add it to the prompt. If that's not enough, add a `replace = … => …` rule.
</details>

<details>
<summary><b>An update installed by itself — how do I stop that?</b></summary>

<br>

In **Settings → Application → Updates** pick **Ask** or **Off**, or set `auto_update =
false` (or `check_updates = false`) in `dictate.ini` and restart.
</details>

<details>
<summary><b>Pressing Right Alt opens the menu bar in some apps</b></summary>

<br>

Dictate sends a harmless masking key to prevent that. If an app still reacts, pick another
key, such as Right Ctrl, a function key, or a mouse side button.
</details>

## Acknowledgements

- [TinyASR](https://github.com/dkaraush/tinyasr) by its authors, the recognizer and its
  models (Apache-2.0).
- [Silero VAD](https://github.com/snakers4/silero-vad), the voice activity detector.
- Optional Whisper builds use [whisper.cpp](https://github.com/ggml-org/whisper.cpp),
  [OpenAI Whisper](https://github.com/openai/whisper) and
  [whisper-rs](https://codeberg.org/tazz4843/whisper-rs).
- [windows-sys](https://github.com/microsoft/windows-rs), the Win32 API bindings.

## License

[MIT](LICENSE). TinyASR and its models are Apache-2.0 (see `LICENSE-APACHE-2.0.txt`),
and Silero VAD is MIT.
