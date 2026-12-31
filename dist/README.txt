dictate: private, offline push-to-talk dictation for Windows
https://github.com/PabloSensei/dictate

GETTING STARTED

1. Unpack this folder anywhere, for example to %LOCALAPPDATA%\Programs\dictate.
   Settings (dictate.ini) and models are kept inside it, so it is fully portable.
   The models are included in models\tinyasr; there is nothing else to download.

2. Run dictate.exe. Windows SmartScreen may warn about an unknown publisher
   because the exe is not code-signed: click "More info", then "Run anyway".

3. Click into any text field, hold Right Ctrl, speak, and release.

Left-click the tray icon to open the settings: hotkey, hold or toggle mode,
microphone, recognizer, speech language, vocabulary hint, bubble, copy to
clipboard, history, updates, interface language, start with Windows. Tray menu >
History... shows what you dictated.

RECOGNIZER AND LANGUAGES

dictate uses TinyASR on the CPU; no GPU is needed. The bundled en-ru-uk pack
covers English, Russian and Ukrainian. To use another language, pick it under
Speech language; its pack is downloaded from Hugging Face on first use.
language = auto guesses among English, Russian, your system/interface language
and your keyboard languages. Setting the language explicitly is more reliable
for short phrases.

The prompt is a vocabulary hint: list names and terms you say often (for
example your English IT terms), and the model spells them the same way.

UPDATES

At startup (after 8 seconds) and once a day dictate checks GitHub for a newer
version using Windows' curl. With automatic updates (the default) it downloads
and verifies the update quietly and installs it when you are idle: not
dictating, no settings window or menu open, at least 60 seconds after your last
phrase. It then restarts and shows a short "Dictate was updated to ..."
notification. Settings > Application > Updates can be set to Automatic, Ask or
Off; in dictate.ini the keys are check_updates and auto_update. Offline check
failures retry after 30 minutes.

REQUIREMENTS

  Windows 10/11 x64, any CPU with AVX2. No GPU needed. About 40 MB on disk.

PRIVACY

Your voice never leaves the computer. dictate has no networking code of its
own: audio stays in memory and text is typed with SendInput. Network use is
only through the system curl: the update check and update download from GitHub,
and language pack downloads from Hugging Face when you choose a language not
already present. No audio or dictated text is ever sent. The clipboard is used
only when you turn on "Copy to clipboard" or press Copy in the history. History
is kept in memory until you quit unless you choose "On disk". The log
(%LOCALAPPDATA%\dictate\dictate.log) holds only timings and errors. Downloads
are checked by SHA-256.

FILES

  dictate.exe              the app (tray)
  dictate-bench.exe        compare models on your own voice (see the GitHub README)
  models\tinyasr\          en-ru-uk.tzf, silero_vad.onnx, tinylid.bin
  dictate.ini              created on first run
  LICENSE, LICENSE-APACHE-2.0.txt, THIRD-PARTY-NOTICES.txt
