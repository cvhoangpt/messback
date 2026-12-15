## Messback for macOS

A lightweight Messenger (messenger.com) app for the Mac, built with Rust + Tauri.

### What's new in 0.2.9
- **Stays fast when left open for days:** Messenger's page slowly grows in memory when it runs for many hours, which made Messback sluggish. When it gets too big and you haven't used Messback for a while (no call open, nothing typed in the message box), Messback refreshes the page in the background, at most once an hour. Messages that arrive around the refresh still get a notification.

### What's new in 0.2.8
- **Reconnects right after sleep:** when your Mac wakes up, Messback reconnects to Messenger straight away, so new messages show up again without the long wait after the app has been sitting unused.

### What's new in 0.2.7
- **Facebook stays out of Messback:** after you log out, Messback goes back to the Messenger sign-in page instead of leaving you on facebook.com. Links to Facebook pages open in your browser; Facebook's sign-in, two-factor and account-recovery pages still work inside the app.

> **Intel Macs:** 0.2.4 is the **last release that runs on Intel Macs**. Later versions are built for
> **Apple silicon only** (M1 or later). Intel Macs keep working on 0.2.4; they just won't be offered newer versions.

Already on an older version? Messback asks you to update automatically (or use *Messback → Check for Updates…*).

### Download
- **0.2.4 and earlier:** `Messback_<version>_universal.dmg`, one file for both **Intel** and **Apple silicon** Macs.
- **Later versions:** `Messback_<version>_aarch64.dmg`, for **Apple silicon (M1/M2/M3/M4…)** Macs only.
- `SHA256SUMS.txt`: checksums (optional): `shasum -a 256 Messback_*.dmg`.

### Features
- Stays signed in after quitting, including Quit from the Dock, logging out or shutting down.
- Voice and video calls in the app; camera and microphone are granted **only** to messenger.com.
- macOS notifications and an unread count on the Dock icon (both configurable in Settings).
- Interface in Vietnamese, English and French.
- Keeps running when the window is closed; click the Dock icon (or press Cmd+0) to bring it back. Optional launch at login.
- External links open in your browser; downloads go to Downloads and are checked by macOS when opened.
- **Automatic updates:** checks for new versions on the schedule you choose, asks before installing, and only installs correctly signed packages. Check manually via *Messback → Check for Updates…*.

### Requirements
- macOS 11 Big Sur or later.
- A Mac with Apple silicon for versions after 0.2.4 (0.2.4 also runs on Intel Macs).

### Install & first launch
1. Open the `.dmg` and drag **Messback** into **Applications**.
2. Messback isn't signed with an Apple Developer ID, so macOS blocks the first launch. To open it:
   - **System Settings → Privacy & Security**, scroll down and click **Open Anyway** (the only way on macOS 15 and later); or
   - on older macOS: **right-click (or Control-click) Messback → Open**, then click **Open** again.
3. The first time you make a call, allow Messback to use the **microphone** and **camera** when macOS asks.

If macOS says the app is "damaged" (this can happen with some browsers), run this in Terminal and open it again:
`xattr -dr com.apple.quarantine /Applications/Messback.app`
