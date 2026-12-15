<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="128" height="128" alt="Messback icon">
</p>

<h1 align="center">Messback</h1>

<p align="center">
  A lightweight Messenger (messenger.com) desktop app for macOS, built with Rust + Tauri 2.
</p>

<p align="center">
  <a href="https://github.com/cvhoangpt/messback/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/cvhoangpt/messback?style=flat-square&label=release&color=4C6BFF"></a>
  <a href="https://github.com/cvhoangpt/messback/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/cvhoangpt/messback/total?style=flat-square&color=9B5CFF"></a>
  <img alt="macOS 11+ on Apple silicon" src="https://img.shields.io/badge/macOS%2011%2B-Apple%20silicon-555?style=flat-square&logo=apple&logoColor=white">
  <a href="#-license"><img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-2ea44f?style=flat-square"></a>
  <img alt="Built with Rust and Tauri 2" src="https://img.shields.io/badge/built%20with-Rust%20%C2%B7%20Tauri%202-CE422B?style=flat-square&logo=rust&logoColor=white">
</p>

<p align="center">
  <a href="https://github.com/cvhoangpt/messback/releases/latest"><img alt="Download for Mac (Apple silicon)" src="https://img.shields.io/badge/Download-for%20Mac%20%C2%B7%20Apple%20silicon-4C6BFF?style=for-the-badge&logo=apple&logoColor=white"></a>
</p>

> [!NOTE]
> Messback is an unofficial app. It is not affiliated with, endorsed by or sponsored by Meta.
> Messenger and Facebook are trademarks of Meta Platforms, Inc.

## ⬇️ Download
Get the latest `.dmg` for **Macs with Apple silicon** (M1 or later) from
[Releases](https://github.com/cvhoangpt/messback/releases/latest), open it and drag **Messback** into **Applications**.

Requires a Mac with Apple silicon and macOS 11 Big Sur or later. **Intel Macs:** 0.2.4 is the last version
that runs on Intel ([download 0.2.4](https://github.com/cvhoangpt/messback/releases/tag/v0.2.4), universal build);
later versions are Apple silicon only, and Intel installs simply stay on 0.2.4.

> [!IMPORTANT]
> The app is ad-hoc signed (no Apple Developer ID), so macOS blocks the first launch: open
> **System Settings → Privacy & Security** and click **Open Anyway**
> (on older macOS you can also right-click the app → **Open**).

## ✨ Features
- 🔐 **Stays signed in** across restarts, including Quit from the Dock, log out and shutdown.
- 📞 **Voice and video calls** in-app; camera and microphone are granted **only** to `https://*.messenger.com`.
- 🔔 **Notifications and a Dock badge** (no menu-bar icon). Messenger relies on Web Push,
  which an embedded WebView doesn't have, so Messback raises its own notification ("X messaged you") when the
  unread count goes up while you're not looking at the app (and, when the app opens with unread chats already
  waiting, one summary such as "You have 3 unread chats"); the page keeps running when the window is hidden.
  Notifications use the modern `UNUserNotificationCenter` API (banners also show while the app is in front;
  clicking one opens Messback).
- 🔕 **Mute notifications** for 1 hour, 8 hours or until you turn them back on (*Messback → Mute Notifications*,
  or in Settings). The choice survives restarts; while muted there are no banners or sounds, but the unread count
  on the Dock icon keeps updating.
- ⚡ **Reconnects right after sleep**: when the Mac wakes up, Messback closes Messenger's dead realtime
  connection so the page reconnects immediately instead of waiting for its own timeout.
- 🧹 **Stays fast when left open for days**: Messenger's page grows in memory over many hours, which makes
  it sluggish. When it passes ~900 MB and you haven't used Messback for 10 minutes (no call open, nothing
  typed in the message box), Messback reloads the page at most once an hour; messages that arrive around
  the reload are still notified.
- 🪟 **Keeps running when the window is closed**; click the Dock icon or press Cmd+0 to bring it back.
  Optional launch at login. Quit (Cmd+Q) exits completely.
- 🔗 External links open in your default browser; downloads go to `~/Downloads` and are quarantined.
- 🔄 **Automatic updates**: checks GitHub Releases on launch and on a schedule, asks before installing,
  and only installs packages signed with the project's update key (menu: *Messback → Check for Updates…*).
  The update prompt lists a short summary of what's new, with a *Release Notes* button for the full details,
  and a small window shows the progress.
- ⚙️ **Settings window** (*Messback → Settings…*, Cmd+,): turn automatic update checks on/off and pick the
  interval (hourly, 6/12/24 hours, weekly); see whether macOS currently allows Messback's notifications,
  request permission or jump to *System Settings → Notifications → Messback*, send a test notification,
  mute notifications, and turn the notification sound and the unread badge on the Dock icon on/off.
  Settings are stored in `~/Library/Application Support/com.cvh.messback/settings.json`.
- 🌐 **Languages**: Vietnamese, English and French for the app's own menus, dialogs, notifications and
  Settings window (Messenger's page follows your Facebook language). Defaults to the macOS language
  (English if unsupported); change it in Settings → Language.

<p align="center">
  <img src="docs/images/update-prompt.png" width="440" alt="Update prompt with a summary of what's new">
  <img src="docs/images/update-progress.png" width="340" alt="Update progress window">
</p>

## 🔒 Security
- The web page can call only three app commands: `notify`, `set_unread`, `open_external`
  (see `src-tauri/capabilities/`). Updater, dialogs, settings, file system and shell are not exposed to it.
- The update progress window is a local page with no capability at all (it can't call any command); the app
  only pushes plain text into it.
- The Settings window is a local page with its own capability (`settings-local`, no remote URLs); each of
  its commands also re-checks that the caller is the Settings window.
- In-app navigation is limited to HTTPS Messenger/Meta pages; anything else opens in the browser or is blocked.
- Updates are verified with a minisign public key embedded in `src-tauri/tauri.conf.json`;
  a tampered or unsigned package is rejected.

## 🛠️ Build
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

## 🚀 Releasing
One-time setup: add two repository secrets (*Settings → Secrets and variables → Actions*):
`TAURI_SIGNING_PRIVATE_KEY` (contents of `~/.tauri/messback.key`) and
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (contents of `~/.tauri/messback.key.password`).
Never commit these files.

Day-to-day: work happens on `feat/…` / `fix/…` branches. Every branch push runs
the **CI** workflow (`.github/workflows/ci.yml`: one job running lint, tests and a debug build); changes reach
`main` through a pull request once CI passes, so `main` is always releasable.

For each release (from `main`):
1. Bump `version` in `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, update `RELEASE_NOTES.md`.
2. Commit, then tag and push: `git tag v0.2.1 && git push origin main v0.2.1`.

Release notes are written in English in `RELEASE_NOTES.md`. Keep a `### What's new in <version>` section with
one bullet per change, starting with a short bold lead-in (`- **Faster in the background:** …`): the release
workflow turns those lead-ins into the summary shown in the in-app update prompt
(`.github/scripts/update_notes.py`; test it with `python3 .github/scripts/update_notes.py RELEASE_NOTES.md <version> <url>`). Editing that file on `main` later updates the
current version's Release text automatically (the `update-notes` job of the **Release** workflow), without rebuilding.

The **Release** workflow (`.github/workflows/release.yml`) builds the Apple silicon app and publishes a Release with the
`.dmg`, `SHA256SUMS.txt`, the signed updater package and `latest.json`. Installed apps pick it up automatically.

## 🧪 Self-tests (debug builds only)
Set `MESSBACK_SELFTEST` when running a debug build:
- `1`: IPC permissions, navigation, downloads, notifications.
- `call`: call windows and origin-checked camera/microphone access.
- `login`: reports whether the page is signed in.
- `cookie`: session-cookie persistence (use with `MESSBACK_HOME=about:blank`).
- `settings`: opens the Settings window and exercises its commands (results in the log).
- `conn`: only logs the realtime connection (WebSocket open/close times, reconnect nudges; no message content).
  With `MESSBACK_FAKE_WAKE_AFTER=<seconds>` a fake "Mac woke up" event is sent; with `MESSBACK_NO_NUDGE=1`
  the reconnect nudge is disabled (to compare before/after).
- `reload`: logs the memory check that may reload the page. Lower the limits to try it:
  `MESSBACK_RELOAD_MB`, `MESSBACK_RELOAD_IDLE_SECS`, `MESSBACK_RELOAD_CHECK_SECS`, `MESSBACK_RELOAD_GAP_SECS`.
- `mute`: mutes for 1 hour / until turned back on / unmutes and checks which notifications get through.
- `notify`: simulates an incoming message while the window is hidden and checks a notification is sent.
- With `MESSBACK_HIDE_AFTER=<seconds>` the main window hides itself (like closing it), to test background behaviour.
- `update`: checks for an update after 5 s and installs it without asking (use a test build whose
  updater endpoint points to a local server).

Build test bundles with a separate identifier so they never share data or settings with an installed
Messback: `cargo tauri build --debug --bundles app --config '{"identifier":"com.cvh.messback.dev"}'`.

Self-test code is not compiled into release builds. The unread-count/notification logic of `src/inject.js`
also has a Node test: `node src-tauri/tests-js/inject_test.js src-tauri/src/inject.js`.

## 📄 License
Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
Contributions are accepted under the same terms.

Third-party crate licenses are listed in [`THIRD_PARTY_LICENSES.txt`](THIRD_PARTY_LICENSES.txt), which is also
bundled inside the app (`Messback.app/Contents/Resources/`). Regenerate it after changing dependencies:
`python3 scripts/third_party_licenses.py > THIRD_PARTY_LICENSES.txt`.
