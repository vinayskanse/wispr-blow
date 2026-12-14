# Wispr Blow

Wispr Blow types what you say. A free app like Wispr Flow, with open models that run on your Mac.

Tap fn to start dictating and tap again to stop, or hold fn + Space while you speak.
The text is typed into the focused app.

Set System Settings > Keyboard > "Press globe key to" to "Do Nothing", or macOS
also reacts to the fn tap.
Speech recognition and text cleanup run on this Mac. The models download on first
start; choose others in Settings > Models. `scripts/notices.py` rewrites
`NOTICES.txt`, the licences of everything inside the app.

- **Style:** formal, casual or very casual, by kind of app.
- **Transforms:** select text and press fn + 1 to 5 to rewrite it.
- **Command mode:** hold fn + Control and say what you want done.
- **Notetaker:** fn + M takes notes of a meeting. Setup asks whether you want meeting notes, and if so installs the model that labels who is speaking. It can also read your Mac's calendar (off until you connect it). It tells apart up to 4 voices on the mic (yours included) and 4 on the call; more get mixed in with those.
- **Flow bar:** drag it to any edge of the screen.
- **Calendar:** with it connected, the app shows today's
  events, names the notes after the event, and offers to take them as a meeting begins.

The website is in `website/`.

Dictations are kept for one week in `history.jsonl`, in the app's data folder.
Insights use `stats.jsonl` (counts, times and app names, no text), kept until reset.
The dictionary (`dictionary.json`) fixes spellings of your own names and terms
after cleanup.

## Install

See [INSTALLATION.md](INSTALLATION.md): step by step with screenshots, including how to get past
macOS's warning.

## Run

    bun install
    bun run tauri build --bundles app
    open "src-tauri/target/release/bundle/macos/Wispr Blow.app"

Needs Rust, Bun, CMake and the Xcode Command Line Tools.

## Permissions

Microphone, and Device Control and Data Access (called Accessibility before macOS 27). After a rebuild macOS may ask again: remove
Wispr Blow from that list and add it back.

Calendar is optional and asked for only when you press "Connect calendar". It reads the Mac's
Calendar, including accounts added in System Settings > Internet Accounts.

## How fast is it?

See [LATENCY.md](LATENCY.md) for measured waiting times and what we did to shorten them.
