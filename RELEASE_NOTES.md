## Messback for macOS

A lightweight Messenger (messenger.com) app for the Mac, built with Rust + Tauri.

### What's new in 0.2.7
- **Facebook stays out of Messback:** after you log out, Messback goes back to the Messenger sign-in page instead of leaving you on facebook.com. Links to Facebook pages open in your browser; Facebook's sign-in, two-factor and account-recovery pages still work inside the app.

### What's new in 0.2.6
- **Mute notifications:** turn message notifications off for 1 hour, 8 hours or until you turn them back on, from *Messback → Mute Notifications* or in Settings. Messback remembers your choice after a restart, and the unread count on the Dock icon keeps updating while muted.
- **Roomier Settings window:** a little taller, so every option fits without scrolling.

### What's new in 0.2.5
- **See what's new before updating:** the update prompt now lists a short summary of the changes, with a *Release Notes* button for the full details.
- **Update progress window:** *Check for Updates…* shows a small window with "Checking for updates…", the download percentage and "Installing…".
- **Lighter in the background:** Messback wakes up less often (no more 1.5-second polling, sign-in saved once a minute instead of every 15 seconds), so it uses less energy while it runs.
- **No duplicate notification at launch:** the "You have 3 unread chats" summary is no longer followed by a second notification for the same messages.
- **Quit really quits:** Cmd+Q or *Quit* from the Dock closes Messback and all its helper processes; closing the window still keeps it running in the background.
- **New app icon** in the macOS Liquid Glass style.
- **Open source license:** Messback is now available under MIT OR Apache-2.0; third-party licenses are included in the app.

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
