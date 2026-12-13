# messback

A lightweight Messenger (messenger.com) desktop app for macOS, built with Rust + Tauri 2 (WKWebView).

> Messback is an unofficial app. It is not affiliated with, endorsed by or sponsored by Meta.
> Messenger and Facebook are trademarks of Meta Platforms, Inc.

## Download
Get the latest `.dmg` for **Macs with Apple silicon** (M1 or later) from
[Releases](https://github.com/cvhoangpt/messback/releases/latest).

Requires a Mac with Apple silicon and macOS 11 Big Sur or later. **Intel Macs:** 0.2.4 is the last version
that runs on Intel ([download 0.2.4](https://github.com/cvhoangpt/messback/releases/tag/v0.2.4), universal build);
later versions are Apple silicon only, and Intel installs simply stay on 0.2.4.

The app is ad-hoc signed (no Apple Developer ID), so macOS blocks
the first launch: open **System Settings → Privacy & Security** and click **Open Anyway**
(on older macOS you can also right-click the app → **Open**).

## Features
- Stays signed in across restarts, including Quit from the Dock, log out and shutdown.
- Voice and video calls in-app; camera and microphone are granted **only** to `https://*.messenger.com`.
- Native notifications and an unread badge on the Dock icon (no menu-bar icon). Messenger relies on Web Push,
  which an embedded WebView doesn't have, so Messback raises its own notification ("X messaged you") when the
  unread count goes up while you're not looking at the app (and, when the app opens with unread chats already
waiting, one summary such as "You have 3 unread chats"); the page keeps running when the window is hidden.
- Keeps running when the window is closed; click the Dock icon or press Cmd+0 to bring it back.
  Optional launch at login.
- External links open in your default browser; downloads go to `~/Downloads` and are quarantined.
- **Automatic updates**: checks GitHub Releases on launch and on a schedule, asks before installing,
  and only installs packages signed with the project's update key (menu: *Messback → Kiểm tra cập nhật…*).
  The update prompt lists a short summary of what's new, with a *Release Notes* button for the full details.
  A small progress window shows *Checking for updates…*, the download percentage and *Installing…*.
- **Settings window** (*Messback → Cài đặt…*, Cmd+,): turn automatic update checks on/off and pick the
  interval (hourly, 6/12/24 hours, weekly); see whether macOS currently allows Messback's notifications,
  request permission or jump to *System Settings → Notifications → Messback*, send a test notification,
  and turn the notification sound and the unread badge on the Dock icon on/off.
  Settings are stored in `~/Library/Application Support/com.cvh.messback/settings.json`.
- **Languages**: Vietnamese, English and French for the app's own menus, dialogs, notifications and
  Settings window (Messenger's page follows your Facebook language). Defaults to the macOS language
  (English if unsupported); change it in Settings → Language.
- Notifications use the modern `UNUserNotificationCenter` API (banners also show while the app is in front;
  clicking one opens Messback).

## Security
- The web page can call only three app commands: `notify`, `set_unread`, `open_external`
  (see `src-tauri/capabilities/`). Updater, dialogs, settings, file system and shell are not exposed to it.
- The update progress window is a local page with no capability at all (it can't call any command); the app
  only pushes plain text into it.
- The Settings window is a local page with its own capability (`settings-local`, no remote URLs); each of
  its commands also re-checks that the caller is the Settings window.
- In-app navigation is limited to HTTPS Messenger/Meta pages; anything else opens in the browser or is blocked.
- Updates are verified with a minisign public key embedded in `src-tauri/tauri.conf.json`;
  a tampered or unsigned package is rejected.

## Build
Requires Rust and `tauri-cli` (`cargo install tauri-cli`).

```sh
cd src-tauri
rustup target add aarch64-apple-darwin
# The updater package is signed during the build:
export TAURI_SIGNING_PRIVATE_KEY="$(cat ~/.tauri/messback.key)"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(cat ~/.tauri/messback.key.password)"
cargo tauri build --target aarch64-apple-darwin
```

Output: `src-tauri/target.noindex/aarch64-apple-darwin/release/bundle/{macos,dmg}/` (the `.noindex` suffix keeps build copies out of Spotlight).

## Releasing
One-time setup: add two repository secrets (*Settings → Secrets and variables → Actions*):
`TAURI_SIGNING_PRIVATE_KEY` (contents of `~/.tauri/messback.key`) and
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (contents of `~/.tauri/messback.key.password`).
Never commit these files.

For each release:
1. Bump `version` in `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, update `RELEASE_NOTES.md`.
2. Commit, then tag and push: `git tag v0.2.1 && git push origin main v0.2.1`.

Release notes are written in English in `RELEASE_NOTES.md`. Keep a `### What's new in <version>` section with
one bullet per change, starting with a short bold lead-in (`- **Faster in the background:** …`): the release
workflow turns those lead-ins into the summary shown in the in-app update prompt
(`.github/scripts/update_notes.py`; test it with `python3 .github/scripts/update_notes.py RELEASE_NOTES.md <version> <url>`). Editing that file on `main` later updates the
current version's Release text automatically (`.github/workflows/release-notes.yml`), without rebuilding.

GitHub Actions (`.github/workflows/release.yml`) builds the Apple silicon app and publishes a Release with the
`.dmg`, `SHA256SUMS.txt`, the signed updater package and `latest.json`. Installed apps pick it up automatically.

## Self-tests (debug builds only)
Set `MESSBACK_SELFTEST` when running a debug build:
- `1`: IPC permissions, navigation, downloads, notifications.
- `call`: call windows and origin-checked camera/microphone access.
- `login`: reports whether the page is signed in.
- `cookie`: session-cookie persistence (use with `MESSBACK_HOME=about:blank`).
- `settings`: opens the Settings window and exercises its commands (results in the log).
- `notify`: simulates an incoming message while the window is hidden and checks a notification is sent.
- With `MESSBACK_HIDE_AFTER=<seconds>` the main window hides itself (like closing it), to test background behaviour.
- `update`: checks for an update after 5 s and installs it without asking (use a test build whose
  updater endpoint points to a local server).

Build test bundles with a separate identifier so they never share data or settings with an installed
Messback: `cargo tauri build --debug --bundles app --config '{"identifier":"com.cvh.messback.dev"}'`.

Self-test code is not compiled into release builds. The unread-count/notification logic of `src/inject.js`
also has a Node test: `node src-tauri/tests-js/inject_test.js src-tauri/src/inject.js`.

## License
Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
Contributions are accepted under the same terms.

Third-party crate licenses are listed in [`THIRD_PARTY_LICENSES.txt`](THIRD_PARTY_LICENSES.txt), which is also
bundled inside the app (`Messback.app/Contents/Resources/`). Regenerate it after changing dependencies:
`python3 scripts/third_party_licenses.py > THIRD_PARTY_LICENSES.txt`.
