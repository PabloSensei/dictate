dictate: private, offline push-to-talk dictation (macOS beta)
https://github.com/PabloSensei/dictate

This is a beta. It has a menu bar icon, the hotkey, typing and the bubble; the
settings window and the history window of the Windows version are not there yet:
settings live in a text file (menu > Settings opens it), and menu > History
lists recent dictations (click one to copy it).

GETTING STARTED

1. Unzip and move Dictate.app to /Applications. Run it from there, not from
   Downloads: macOS runs apps from Downloads in a temporary location, and the
   permissions and "start at login" would point to the wrong place.

2. The app is not notarized by Apple, so the first launch is blocked. Either
   right-click Dictate.app > Open > Open, or, if macOS only offers "Move to Trash",
   open System Settings > Privacy & Security, scroll down and click "Open Anyway".
   From Terminal the same thing is:
       xattr -dr com.apple.quarantine /Applications/Dictate.app

3. Start Dictate. The models are bundled inside the app; on first use they are
   copied to ~/Library/Application Support/dictate/models/tinyasr, so there is
   nothing to download. macOS asks for three permissions; allow them in System
   Settings > Privacy & Security, then use menu > Restart:
     - Accessibility: to type the text into other apps
     - Input Monitoring: to see the hotkey while other apps are in front
     - Microphone: asked on the first dictation (that first one may come out empty)

4. Click into any text field, hold Right Option, speak, and release.

LANGUAGES

TinyASR runs on the CPU; no GPU is needed. The bundled en-ru-uk pack covers
English, Russian and Ukrainian. For another language set the language code in
dictate.ini (menu > Settings); its pack is downloaded from Hugging Face on first
use. auto considers English, Russian, the system/interface language and
keyboard languages; setting a language explicitly is more reliable on short
phrases. The prompt is a vocabulary hint: list names and terms you say often.

SETTINGS

~/Library/Application Support/dictate/dictate.ini, a plain text file with comments
(menu > Settings opens it in TextEdit). After editing, use menu > Restart.
Menu > Microphone picks the microphone. Useful keys: hotkey (ROption, RCmd,
RShift, F13...), mode (hold or toggle), language (en, ru, auto...), prompt
(names and terms you say often), clipboard, history, overlay (bottom, center,
off), live_preview, check_updates, auto_update (ignored on macOS: updates
always ask), ui_language, tinyasr_dir.

UPDATES

When a newer version is out, a dialog asks whether to update (also menu > Update
to ...). Automatic installation is disabled on macOS because the app is signed
ad hoc: every update asks for Accessibility and Input Monitoring again.

PRIVACY

Everything runs on your Mac. Your voice never leaves the computer. dictate has
no networking code of its own; network use goes through the system's curl: the
update check and download from GitHub, and language pack downloads from Hugging
Face when you choose a language not already present. No audio or dictated text
is sent. The log (dictate.log) has timings, never text. check_updates = false
turns the GitHub check off; auto_update has no effect on macOS.

UNINSTALL

Turn off menu > Start at login, quit, then delete Dictate.app and
~/Library/Application Support/dictate.
