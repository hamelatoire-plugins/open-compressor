# Open Compressor

A compressor plugin in the style of a stock DAW compressor (VST3 and CLAP, plus an Audio Unit on macOS) in Rust, built with nice-plug and egui. `README.md` covers the features, how to build it and the release process. `docs/adr/` records why things are the way they are: read the ADR before changing what it covers. An ADR marked `proposed` isn't built on `main`.

## Commands

```sh
cargo test --lib                           # curve, detector, envelope, filter and compressor tests
cargo xtask bundle compressor --release    # target/bundled/<name>.vst3 and .clap
cargo run --release --bin compressor-standalone -- --input-device ""
```

Check changes to the editor in a host or the standalone, since the tests only cover the processing. Listen to changes to the envelope or detector on real material too (drums, a voice, a mix): the tests check levels and time constants, not how it sounds.

## Where things are

- `src/dynamics/`: the building blocks (ADR 0003), each with its own tests: `detector.rs` (peak/RMS, stereo link), `gain_computer.rs` (the soft-knee curve), `envelope.rs` (attack, release, auto release, ADR 0004), `filter.rs` (sidechain high-pass) and `delay.rs` (lookahead). Keep them independent of each other and of the plugin: the family's limiter, gate and de-esser use the same blocks.
- `src/compressor.rs`: the blocks wired together, auto makeup (ADR 0005), sidechain routing (ADR 0006) and the lookahead's latency (ADR 0007).
- `src/lib.rs`: parameters, the sidechain bus, latency reporting and what the editor reads. `src/editor.rs`: the window, with its simple and advanced views (ADR 0012). A new control goes in one view or the other; an advanced-only one also goes in `CompressorParams::hidden_changes`.
- `src/presets.rs`: the factory presets and the menu's logic (ADR 0013). A new parameter goes back to its default when a preset is applied; give it a value in the presets that need one, or add it to `KEPT` if presets should leave it alone.
- `src/user_presets.rs`: user presets as JSON files (ADR 0015), copied unchanged from Open Lo-fi, which is the reference. Don't edit it here: a fix goes to Open Lo-fi and is copied to every plugin. The editor's `PresetMenu` and the `user-preset` persist field are the only plugin-side parts.
- `src/host_tests.rs`: the plugin driven as a host drives it (ADRs 0017 and 0018). `src/update_check.rs`: the opt-in update notice (ADR 0019). `src/accessibility.rs`: keyboard steps and contrast arithmetic (ADR 0021); a new knob or switch needs the keyboard and screen-reader handling in `src/editor.rs`.
- `installer/linux/build.sh`: the Linux packages (.deb, .rpm and Arch, ADR 0016) that install the plugins system-wide to `/usr/lib/vst3` and `/usr/lib/clap`. Its dependency lists must match the table in ADR 0016; a change to one goes to all three formats.

## Rules the code depends on

- **Real-time safe `process`:** allocate every buffer in `Compressor::new`, and never lock on the audio thread. `assert_process_allocs` fails debug builds that allocate in `process`, and `processing_never_allocates` makes the same check in the tests; keep it passing.
- **The latency is the lookahead** (ADR 0007), reported only from `activate()` (ADR 0017): `process` never changes it, and a new Lookahead asks the host to restart. Anything else that delays the audio must be added to `Compressor::latency`.
- **The curve the editor draws is the one applied:** both use `GainComputer`, and `static_curve_matches_the_formula` checks it against the published formula.
- **Saved identities are permanent:** hosts save the parameter `#[id]`s, the `DetectionParam` variant `#[id]`s, the `advanced_view` and `user-preset` persist keys (ADRs 0012 and 0015), the user preset files' `plugin` ID, `CLAP_ID`, `VST3_CLASS_ID`, the AU and AUv3 manufacturer, subtype and bundle identifiers in `au/CMakeLists.txt` (ADRs 0011 and 0020), the installer's `AppId` (ADR 0010) and the macOS package identifiers (ADR 0014). Renaming one breaks every saved session or install, so add new ones beside the old ones.
- **GPL-3.0-or-later:** the project's licence (ADR 0002). A new dependency needs a GPL-compatible licence.

## Pull requests

- `main` only accepts pull requests, and a ruleset requires the checks `Build windows`, `Build linux` and `Build macos-universal` by name. Renaming the build job in `.github/workflows/build.yml` means updating the ruleset. Auto-merge is on, so a pull request can be set to merge once those checks pass.
- A merged pull request publishes a release only when it has a `release:patch`, `release:minor` or `release:major` label (ADR 0009). Leave the label to the user unless they name one.
- Commit with the GitHub noreply address. The repository is public, so personal email addresses, local paths and credentials stay out of commits.
- Stage files by exact path.
- Show visible changes with screenshots in the pull request description. For changes with nothing visible, say so instead.
- After a release, `/update-website` brings `site/` up to date with it.
