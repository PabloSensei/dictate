dictate: private, offline push-to-talk dictation (Linux beta, X11)
https://github.com/PabloSensei/dictate

This is a beta. It has a tray icon, the hotkey, typing and the bubble; the
settings window and the history window of the Windows version are not there yet:
settings live in a text file (tray menu > Settings opens it), and tray menu >
History lists recent dictations (click one to copy it).

X11 only for now. On Ubuntu, pick "Ubuntu on Xorg" with the gear icon on the login
screen. Check with:  echo $XDG_SESSION_TYPE   (it must say x11)

GETTING STARTED

1. Unpack this folder anywhere, for example to ~/.local/opt/dictate.

2. Run ./dictate. The models are included in models/tinyasr next to the binary
   and are copied to ~/.local/share/dictate/models/tinyasr on first use; there is
   nothing to download. A microphone icon appears in the tray (on GNOME it needs
   the AppIndicator extension, which Ubuntu has on by default).

3. Click into any text field, hold Right Ctrl, speak, and release.

   ./dictate --quit stops it, even without a tray icon.
   Tray menu > Start at login adds it to ~/.config/autostart.

LANGUAGES

TinyASR runs on the CPU; no GPU is needed. The bundled en-ru-uk pack covers
English, Russian and Ukrainian. For another language set the language code in
dictate.ini; its pack is downloaded from Hugging Face on first use. auto
considers English, Russian, the system/interface language and keyboard
languages; setting the language explicitly is more reliable on short phrases.
The prompt is a vocabulary hint: list names and terms you say often.

SETTINGS

~/.local/share/dictate/dictate.ini, a plain text file with comments. After editing,
use tray menu > Restart. Tray menu > Microphone picks the microphone. Useful keys:
hotkey (RCtrl, RAlt, RShift, F9...), mode (hold or toggle), language (en, ru,
auto...), prompt (names and terms you say often), clipboard, history, overlay
(bottom, center, off), live_preview, check_updates, auto_update, ui_language,
threads (set it to your number of physical cores), tinyasr_dir.

UPDATES

At startup (after 8 seconds) and once a day dictate checks GitHub for a newer
version through the system's curl. With automatic updates (the default) it
downloads and verifies the update quietly and installs it when you are idle: not
dictating, no menu open, at least 60 seconds after your last phrase. It restarts
and shows a short "Dictate was updated to ..." notification. Set check_updates or
auto_update = false in dictate.ini to turn checking or automatic installation
off. Offline check failures retry after 30 minutes.

REQUIREMENTS

x86_64 with AVX2, glibc 2.35 or newer (Ubuntu 22.04+, Debian 12+, Fedora 36+...),
an X11 session with a compositor for the transparent bubble, ALSA/PulseAudio/
PipeWire for the microphone. notify-send (libnotify-bin) shows notifications.
No GPU needed. About 40 MB on disk.

PRIVACY

Everything runs on your computer. Your voice never leaves the computer. dictate
has no networking code of its own; network use goes through the system's curl:
the update check and download from GitHub, and language pack downloads from
Hugging Face when you choose a language not already present. No audio or dictated
text is sent. The log (dictate.log) has timings, never text.
