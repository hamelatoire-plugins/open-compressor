---
status: accepted (built)
---

# A macOS AUv3, wrapped by clap-wrapper like the AUv2

Some hosts load only AUv3, and an AUv3 runs out of process in a sandbox. This follows Open Bass Pedalboard's ADR 0073: the same universal CLAP as the AUv2 (ADR 0011), wrapped a second time as an app extension inside a small host app. `au/build-auv3.sh` builds `Compressor AUv3.app` with the Xcode generator (Xcode itself is needed; macOS 12 or later). `au/clap-wrapper-main-thread.patch` makes the CLAP thread check answer truthfully, without which the extension aborts when the host restores state.

## Identity (permanent)

- Effect `aufx`, manufacturer `Hmlt`, subtype **`Cmp3`**, beside the AUv2's `Comp`, so each saved project reopens the format it was saved with.
- App `com.hamelatoire.compressor-auv3`, extension `com.hamelatoire.compressor-auv3.extension`.
- Installer package `com.hamelatoire.open-compressor.auv3`, beside ADR 0014's.

## Consequences

- The sandbox keeps user presets and the update state in the extension's own container, apart from the other formats.
- The app goes to `/Applications` and has to be opened once so macOS lists the extension. Builds are ad-hoc signed.
- A clap-wrapper bump now changes two wrappers and has to carry the patch.
- iOS is not covered: the editor has no UIKit version, and the App Store's terms against the GPL are unresolved.
