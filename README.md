# Quick Meeting Notes

A small always-on-top panel for jotting notes during meetings. Notes are saved as plain TXT files,
one per day, in `Documents/Quick Meeting Notes`. Google Calendar (read-only) names them after the
meeting you're in.

Shortcut: `Ctrl+Shift+Space` (Windows), `Option+Shift+Space` (macOS). `Enter` starts a new note,
`Shift+Enter` adds a line, `Esc` hides the panel.

A card in the screen corner (top right on Mac, bottom right on Windows) appears 2 minutes before
each meeting, with a chime that stops after 15 seconds or when you close it. If you wrote in a
meeting that has just ended and another is about to start, the card asks which one you are in.
The card stays for as long as its sound plays (10, 15 or 25 seconds) with a countdown bar. When
you are in a meeting that has just ended and another follows, a question appears in the middle of
the screen; if you do nothing for 30 seconds it moves your notes to the next meeting. Settings
let you choose the minutes before, the card duration, the alert tone (or none) and how often the
calendar syncs (15, 30 or 60 minutes), with a Preview button.

If a call runs over, the meeting you were writing in stays selected until an hour after your last
note. If another meeting has started by then, the panel asks which one.

The list holds all of today's meetings, so you can switch at any time. To fix a note filed in the
wrong place, change the small meeting label beside it (notes from the current session only). An icon in the system tray / menu bar shows or
hides it too, and its menu has Quit.

## Develop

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

## macOS build

Every push to `main` builds an Apple Silicon `.dmg` (GitHub → Actions → latest run → Artifacts).
It is ad-hoc signed, not notarised, so macOS blocks it on first open:

1. Open the `.dmg` and drag the app to **Applications**.
2. In Terminal: `xattr -cr "/Applications/Quick Meeting Notes.app"`
3. Open the app. It has no Dock icon; use the shortcut or the menu bar icon.

Before public distribution: add an Apple Developer ID and notarisation
([Tauri guide](https://v2.tauri.app/distribute/sign/macos/)) using GitHub Actions secrets.

### Test checklist for a real Mac

- With another app (Zoom, browser) in front, press `Option+Shift+Space` and type without clicking.
- `Cmd+C`, `Cmd+V`, `Cmd+A`, `Cmd+Z` work in the note box.
- `Esc` hides the panel and focus returns to the previous app.
- The panel stays above a full-screen app, can be dragged and resized, and reopens where it was.
- Light and dark appearance both look right.
- The note appears in `~/Documents/Quick Meeting Notes` (allow the folder prompt).
- Settings → Connect, sign in with a test-user Gmail, and check the current meeting shows.
- With two overlapping events, the panel asks which one.
- Take a note in a meeting and keep writing after its end time: it stays selected as "running over".
- After sleeping the Mac for 30+ minutes, the meeting shown is still correct.
- Quit from Settings, reopen: earlier notes are still in the file.

## Data and privacy

- Notes never leave the computer. No analytics or telemetry.
- The only network traffic is to Google, for sign-in and calendar reads.
- The sign-in token is kept in the macOS Keychain / Windows Credential Manager.
- `calendar.json` in the app data folder caches meeting titles and times and your account name.
  **Disconnect** deletes both it and the token.
- If the app is killed, text typed in the last half second may be lost.

## Layout

- `src/`: Svelte UI. It only calls Rust commands.
- `src-tauri/src/services/`: notes file format, storage, settings, sign-in, calendar.
- `src-tauri/src/platform.rs`: everything OS-specific.

## Not built yet

Launch at startup, start minimised, default position setting, choosing the notes folder, retention,
dashboard and search.
