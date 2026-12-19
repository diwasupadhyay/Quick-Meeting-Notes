<div align="center">

<img src="src-tauri/icons/128x128@2x.png" width="96" alt="Quick Meeting Notes icon">

# Quick Meeting Notes

**Press a shortcut, type, and the note lands under the meeting you're in.**

A tiny floating notepad for calls. It reads your Google Calendar (read-only), files each note under the right meeting, and saves everything as one plain text file a day.

[![Build](https://github.com/diwasupadhyay/Quick-Meeting-Notes/actions/workflows/build.yml/badge.svg)](https://github.com/diwasupadhyay/Quick-Meeting-Notes/actions/workflows/build.yml)
[![Latest release](https://img.shields.io/github/v/release/diwasupadhyay/Quick-Meeting-Notes)](https://github.com/diwasupadhyay/Quick-Meeting-Notes/releases/latest)

[**Download**](https://github.com/diwasupadhyay/Quick-Meeting-Notes/releases/latest) · [Watch the demo](https://drive.google.com/file/d/1F1fCjaKfoQLj9T6jtVk6RSWmdyiuTgPn/view?usp=sharing) · [Privacy](#privacy)

<a href="https://drive.google.com/file/d/1F1fCjaKfoQLj9T6jtVk6RSWmdyiuTgPn/view?usp=sharing">
  <img src="docs/demo-poster.png" width="720" alt="Watch the 47-second demo">
</a>

<sub>The demo is a scripted walkthrough of the real interface with sample data, not a live recording.</sub>

</div>

## Install

Get the installer for your system from the [latest release](https://github.com/diwasupadhyay/Quick-Meeting-Notes/releases/latest).

| System | File | Size |
|---|---|---|
| Windows 10 / 11 (64-bit) | `QuickMeetingNotes-…-windows-x64-setup.exe` | about 2 MB |
| macOS, Apple Silicon | `QuickMeetingNotes-…-macos-arm64.dmg` | about 2.5 MB |

The apps aren't code-signed yet. On Windows, SmartScreen may warn you: choose **More info**, then **Run anyway**. On a Mac, see [macOS install](#macos-install).

## What it does

- **One shortcut.** `Ctrl+Shift+Space` on Windows, `Option+Shift+Space` on macOS. The same keys hide the panel again, and so does `Esc`. You can change the shortcut in Settings.
- **Type and press Enter.** `Shift+Enter` adds a line. Notes save as you go.
- **Knows your meeting.** It reads today's Google Calendar and files the note under the meeting you're in. The meeting list holds all of today, so you can switch whenever you like, and you can move a saved note to a different meeting.
- **Never guesses when meetings overlap.** If two meetings are live at once, it asks you to choose.
- **Handles calls that run over.** The meeting you were writing in stays selected for an hour after your last note.
- **Reminds you.** A card appears in the corner a few minutes before each meeting, with a countdown bar and an optional chime. It sits top right on a Mac and bottom right on Windows.
- **Asks at changeover.** If you wrote in a meeting that just ended and another one starts, a question appears in the middle of the screen. If you do nothing for 30 seconds, your notes move to the next meeting.
- **Lives in the tray.** The menu bar or system tray icon shows and hides the panel, opens your notes folder and quits.

### Your notes

One text file per day in `Documents/Quick Meeting Notes`, grouped by meeting:

```text
MEETING: Weekly Team Meeting
Time: 10:00 AM - 10:30 AM

[10:21:09] Launch moves to Jan 14
[10:21:13] Priya sends the new timeline by Friday
```

Anything typed with no meeting selected goes under **Unassigned Notes**. You can open and edit the files in any text editor.

### Settings

Shortcut, appearance (system, light or dark), reminders on or off, how long before each meeting (1, 2, 5 or 10 minutes), card duration (10, 15 or 25 seconds), alert tone (Chime, Bell, Alert, Soft or Off), and how often the calendar syncs (15, 30 or 60 minutes). A Preview button shows a sample card.

## Privacy

- Your notes never leave your computer. There is no analytics or telemetry.
- The only network traffic is to Google, for sign-in and calendar reads. The calendar scope is read-only.
- The sign-in token is kept in the macOS Keychain or Windows Credential Manager.
- `calendar.json` in the app data folder caches meeting titles, times and your account name. **Disconnect** deletes it and the token.
- If the app is killed, text typed in the last half second may be lost.

## Size and speed

The app process itself uses about 6 MB. On Windows, the whole thing, including the WebView2 window it draws in, sits at roughly 100 MB when idle, and a reminder card adds about 20 MB while it's on screen. It does nothing in the background except one sleeping timer. I haven't measured a Mac yet.

## macOS install

Every release has an Apple Silicon `.dmg`, and every push to `main` builds one (GitHub, Actions, latest run, Artifacts). It's ad-hoc signed, not notarised, so macOS blocks it on first open:

1. Open the `.dmg` and drag the app to **Applications**.
2. In Terminal: `xattr -cr "/Applications/Quick Meeting Notes.app"`
3. Open the app. It has no Dock icon; use the shortcut or the menu bar icon.

Before wide distribution it needs an Apple Developer ID and notarisation ([Tauri guide](https://v2.tauri.app/distribute/sign/macos/)), set up with GitHub Actions secrets.

<details>
<summary>Test checklist for a real Mac</summary>

- With another app (Zoom, a browser) in front, press `Option+Shift+Space` and type without clicking.
- `Cmd+C`, `Cmd+V`, `Cmd+A` and `Cmd+Z` work in the note box.
- `Esc` hides the panel and focus returns to the previous app.
- The panel stays above a full-screen app, can be dragged and resized, and reopens where it was.
- Light and dark appearance both look right.
- The note appears in `~/Documents/Quick Meeting Notes` (allow the folder prompt).
- Settings, Connect: sign in with a test-user Gmail and check the current meeting shows.
- With two overlapping events, the panel asks which one.
- Keep writing after a meeting's end time: it stays selected as "running over".
- The reminder card shows under the menu bar, stays on top and doesn't steal focus.
- After sleeping the Mac for 30+ minutes, the meeting shown is still correct.
- Quit from Settings, reopen: earlier notes are still in the file.

</details>

## Build it yourself

Needs Node 24+, Rust stable and, on Windows, the Visual Studio C++ build tools and WebView2.

```sh
npm install
npm run tauri dev     # run the app
npm test              # frontend tests
npm run check         # type check
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build   # release build for this OS
```

## Google Calendar (developer, once)

End users only sign in. The developer does this once:

1. At <https://console.cloud.google.com>, create a project and enable **Google Calendar API**.
2. Configure the OAuth consent screen: **External**. While it is in **Testing**, add every user's
   Gmail address under **Test users**.
3. Create an OAuth client of type **Desktop app**.
4. Give the build the **Client ID**, never through the source:
   - GitHub: repository **Settings → Secrets and variables → Actions**, add `GOOGLE_CLIENT_ID`,
     then re-run the workflow.
   - Local (PowerShell): `$env:GOOGLE_CLIENT_ID="…"; npm run tauri dev`

Without it the app works and shows "Not set up in this build".

**If Connect fails with `client_secret is missing`:** Google's token endpoint is refusing an ID on
its own. The only fix is to add `GOOGLE_CLIENT_SECRET` the same way, which embeds it in the app.
That is a choice to make knowingly: it can be extracted from any copy of the app.
[Google states](https://developers.google.com/identity/protocols/oauth2) that for installed apps it
"is obviously not treated as a secret", and sign-in is also protected by PKCE and a loopback
redirect.

Testing mode limits: at most 100 test users, and Google expires their sign-in **every 7 days**
(the app then shows **Reconnect**). Publishing the consent screen removes the expiry; users see an
"unverified app" warning until Google verifies it.

## Project layout

- `src/`: Svelte UI. It only calls Rust commands.
- `src-tauri/src/services/`: notes file format, storage, settings, sign-in, calendar.
- `src-tauri/src/platform.rs`: everything OS-specific.

## Not built yet

Launch at startup, start minimised, a default position setting, choosing the notes folder, retention, a dashboard and search.
