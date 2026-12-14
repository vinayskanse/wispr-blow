# Installing Wispr Blow on your Mac

Wispr Blow is not on the App Store and has no paid Apple developer account behind it.
So the first time you open it, macOS stops it and asks you to allow it yourself.
This takes about two minutes and you only do it once.

**You need:** a Mac with Apple silicon (M1 or newer), macOS 14 or newer
(14.6 or newer for meeting notes), an internet connection for the first launch,
and a few GB of free space.

## 1. Copy the app

Open `WisprBlow.dmg` and drag **Wispr Blow** onto **Applications**.
Then open Wispr Blow from your Applications folder.

## 2. macOS blocks it: click "Done"

This is expected. Click **Done**, not "Move to Bin".

<img src="installation_assets/01-not-opened.png" width="360" alt="Wispr Blow.app Not Opened: click Done">

## 3. Allow it in System Settings

Open **System Settings > Privacy & Security**, scroll down to **Security**, and
click **Open Anyway** next to "Wispr Blow.app was blocked".

<img src="installation_assets/02-open-anyway.png" width="440" alt="Security section with the Open Anyway button">

## 4. Confirm

In the next box, click **Open Anyway** (the middle button), not "Move to Bin".

<img src="installation_assets/03-confirm-open.png" width="250" alt="Open Wispr Blow.app? Click Open Anyway">

## 5. Enter your password

Use Touch ID, or click **Use Password...** and type your Mac's password.

<img src="installation_assets/04-password.png" width="250" alt="Touch ID or password prompt">

## 6. Set up Wispr Blow

Press the button on each line. A tick appears once macOS has allowed it.
**Continue** works after the first two; the other two are recommended.

<img src="installation_assets/05-setup.png" width="700" alt="Set up Wispr Blow screen with four steps">

| Step | What to do | Why |
|---|---|---|
| Microphone | Click **Allow** | Wispr Blow listens only while you are dictating |
| Device Control and Data Access | Click **Allow**, then switch Wispr Blow on in the list | To type into other apps and use the fn key |
| System audio | Click **Allow** | Meeting notes: to hear the other people on a call |
| Free up the fn key | Click **Open**, set "Press 🌐 key to" to **Do Nothing** | So a tap on fn does not open emoji |

On macOS older than 27, "Device Control and Data Access" is called **Accessibility**.

## 7. Wait for the models

Wispr Blow downloads its speech and text cleanup models by itself the first time
(a few GB, once). The setup screen shows the progress. Dictation starts after the
speech model is in; until the cleanup model is in, text is typed as you said it.

## Using it

- **Dictate:** tap **fn**, speak, tap **fn** again. The text is typed where your cursor is.
- **Meeting notes:** press **fn + M**.

Wispr Blow keeps running in the background. Open it from Applications to see
its window. Your voice is processed on your Mac and is not sent anywhere.

## If something goes wrong

- **No "Open Anyway" button:** open Wispr Blow once more, click Done, and look again.
  The button shows for about an hour after a blocked attempt.
- **Nothing is typed:** check that Wispr Blow is on in Privacy & Security, under Device
  Control and Data Access. If it is already on, remove it from the list and add it again.
- **fn opens emoji:** redo "Free up the fn key" above.

Feedback (bugs, dislikes, kind words): **Settings > Send feedback**.
