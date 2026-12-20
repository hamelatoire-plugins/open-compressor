---
status: accepted (built)
---

# An opt-in notice when a newer version is out

The design is Open Bass Pedalboard's ADR 0051, pointed at this repository. **Off by default.** When the user ticks "Check for updates" in the header's Updates menu, opening the editor starts a background thread that, at most once a day, reads `latest.json` from the latest GitHub release (the release job writes it), falling back to GitHub's API if the file is missing. A newer version shows as "New version", with a link to the release page. Nothing is downloaded or installed.

- **Sent:** the IP address, as with any request, and the user agent `OpenCompressor/<version>`. No identifiers.
- **Kept:** `update.json` in the per-user data folder, shared by every instance, not in the session.
- **Safety:** only a URL under this repository is opened, the answer is capped at 64 KiB, and failures are silent. `process` never touches any of it.
- **Dependency:** `ureq` 3 (MIT OR Apache-2.0, GPL-compatible).

The pedalboard's ADR weighs the sources and HTTP crates, and its choices apply unchanged.
