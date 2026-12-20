# Open Compressor

A compressor in the style of a stock DAW compressor, in VST3 and CLAP formats (plus Audio Unit
and AUv3 on macOS), written in Rust with [nice-plug](https://codeberg.org/RustAudio/nice-plug) and egui.

<img src="docs/screenshots/plugin.png" alt="Open Compressor's simple view compressing a drum loop: the transfer curve with a 4:1 soft knee and the level dot on it, four seconds of gain reduction under the input level, input, gain reduction and output meters, and one row of knobs (threshold, ratio, attack, release, makeup, mix) with the auto release and auto makeup switches" width="760">

- **Simple and advanced views.** The simple view shows the six knobs most mixes need. The
  advanced view adds knee, detection, stereo link, lookahead and the sidechain. Hidden controls
  keep working, and the simple view names any that are changed, so nothing shapes the sound
  out of sight. The view is saved with the session.

<img src="docs/screenshots/advanced.png" alt="Open Compressor's advanced view: two rows of knobs adding knee, stereo link, lookahead and the sidechain filter, and the detection, auto and sidechain switches" width="760">

- **Factory presets** in the header, in both views: Vocal Leveler, Drum Bus Glue, Punchy Snare,
  Parallel Smash, Bass Control, Gentle Master and Peak Catcher. A preset sets every control
  except the external sidechain and SC listen, goes through the host so it can be undone, and
  the menu shows "Custom" once you move a knob.
- **User presets** in the same menu: Save the current settings under a name, load them later
  and delete them. They're JSON files in `Documents\Hamelatoire\Open Compressor\Presets` on
  Windows and Linux (`~/Library/Audio/Presets/Hamelatoire/Open Compressor/Presets` on macOS),
  so you can copy or share them. The Folder button opens the folder. See
  [ADR 0015](docs/adr/0015-user-presets.md).
- **Threshold** from -60 to 0 dB, **Ratio** from 1:1 to **∞:1**, and a **soft Knee** up to
  24 dB wide.
- **Attack** from 0.05 to 250 ms and **Release** from 5 ms to 2.5 s, or **Auto release**,
  which recovers fast from short peaks and slowly from sustained compression.
- **Peak** or **RMS** detection.
- **Makeup** gain, or **Auto makeup** worked out from the curve.
- **Mix** of the compressed sound with the dry one, for parallel compression.
- **Stereo link** from 0 % (each side on its own) to 100 % (the same gain reduction on both).
- An **external sidechain** input (route a track to it in your host), with a **sidechain
  high-pass filter** from 20 Hz to 1 kHz and **SC listen** to hear it.
- **Lookahead** up to 10 ms, reported to the host as latency. A new value takes effect when the host
  restarts the plugin, which it is asked to do ([ADR 0017](docs/adr/0017-latency-changes-only-in-activate.md)).
- An **update notice**, off until you turn it on in the Updates menu
  ([ADR 0019](docs/adr/0019-update-notice.md)). It never downloads or installs anything.
- **Keyboard control:** Tab to a knob, then arrows or Page Up and Down (Shift for fine steps).
- A **transfer curve** with the detector's level moving along it (drag it up or down to set the
  threshold), **input and output meters**, a **gain reduction meter** and a four-second
  **gain reduction graph** over the input's level.
- Mono or stereo. Drag the corner to resize the window. Drag a knob up or down to turn it, hold
  Shift for fine steps, and double-click to reset it.

## How it works

The compressor is feed-forward and works in decibels: the sidechain (the input itself, or the
external one) passes the optional high-pass filter, the detector measures its level (peak, or
RMS over 10 ms), the stereo link blends the channels' levels, the gain computer's soft-knee
curve turns the level into a gain reduction, and the attack and release smooth that gain
reduction before it's applied to the audio, delayed by the lookahead. Each of those steps is
its own module in [`src/dynamics/`](src/dynamics) with its own tests;
[`src/compressor.rs`](src/compressor.rs) wires them together. Everything is allocated before
playback starts, so the audio thread never allocates.

Decisions behind the design, and the alternatives that were turned down, are recorded in
[`docs/adr/`](docs/adr). Check there before changing how something works. An ADR marked
`proposed` isn't built on `main` yet.

## Building

```sh
cargo xtask bundle compressor --release
```

This writes `target/bundled/Compressor.vst3` and `Compressor.clap`. On Windows, copy them to
`C:\Program Files\Common Files\VST3` and `C:\Program Files\Common Files\CLAP`, or use the
installer below.

Every push to `main` and every pull request is built for Windows, Linux and macOS (universal:
Apple Silicon and Intel) by `.github/workflows/build.yml`. The bundles are attached to each run
as artifacts. A pull request that only changes the website or documentation (`site/`, `docs/`,
`.claude/`, `.github/workflows/pages.yml` or any `.md` file) skips the build steps, so its
required checks pass at once.

The macOS build also has `Compressor.component`, an Audio Unit for Logic, GarageBand and other
hosts that only load Audio Units. It's the CLAP wrapped with
[clap-wrapper](https://github.com/free-audio/clap-wrapper), with the CLAP inside it, so it works
on its own. To build it on a Mac, run `./au/build.sh` after
`cargo xtask bundle-universal compressor --release`. CI checks it with Apple's `auval`.

`./au/build-auv3.sh` also builds `Compressor AUv3.app`, the AUv3 version (needs Xcode). Put it in
`/Applications` and open it once so macOS lists it
([ADR 0020](docs/adr/0020-auv3-through-clap-wrapper.md)).

The macOS builds aren't signed, so macOS blocks them at first. After copying them to
`~/Library/Audio/Plug-Ins/VST3`, `~/Library/Audio/Plug-Ins/CLAP` and
`~/Library/Audio/Plug-Ins/Components`, clear the quarantine flag with
`xattr -dr com.apple.quarantine` on each bundle.

There's also a standalone app:

```sh
cargo run --release --bin compressor-standalone -- --input-device ""
```

An empty `--input-device` lists the available inputs. Pass one of the names to compress it. If
WASAPI complains about the buffer size, pass `--sample-rate` and `--period-size` to match the
interface, such as `--sample-rate 44100 --period-size 1024`. The standalone can't report its
latency or restart itself, so it runs without lookahead, and its CPAL backends have no sidechain input.

### Installing on Windows with the wizard

Download `open-compressor-<version>-windows-setup.exe` from the
[latest release](https://github.com/hamelatoire-plugins/open-compressor/releases/latest) and run
it. It asks for administrator rights, then has a checkbox for each format: VST3 goes to
`C:\Program Files\Common Files\VST3` and CLAP to `C:\Program Files\Common Files\CLAP`. Run it
again to update. The installer isn't signed, so SmartScreen may warn about it. Choose
"More info", then "Run anyway".

To build the installer yourself, install [Inno Setup](https://jrsoftware.org/isinfo.php) 6,
bundle the plugin, then run `installer/windows/build.ps1`:

```powershell
cargo xtask bundle compressor --release
./installer/windows/build.ps1
```

It writes the installer to `target/installer/`.

### Installing on macOS with the installer

Download `open-compressor-<version>-macos.pkg` from the
[latest release](https://github.com/hamelatoire-plugins/open-compressor/releases/latest) and open it.
Choose **Customize** to untick formats. The plugin (universal: Apple Silicon and Intel) goes to
`/Library/Audio/Plug-Ins/VST3`, `.../CLAP` `.../Components` (the Audio Unit), and the AUv3 app to `/Applications`,
so the installer asks for an administrator password. Open a newer one to update.

The package isn't signed or notarized yet, so macOS refuses to open it at first:

- **macOS 15 Sequoia and later:** click **Done**, open **System Settings → Privacy & Security**,
  scroll down to the message about the package and click **Open Anyway**, then confirm with your
  password.
- **macOS 14 and earlier:** Control-click (or right-click) the package in Finder, choose
  **Open**, then **Open** again in the dialog.

Plugins installed by the package aren't quarantined, so they load without the `xattr` step the
zip needs. If you copied the plugin to `~/Library/Audio/Plug-Ins` before, delete that copy so
your host doesn't list it twice. macOS has no uninstaller for packages: to remove the plugin,
delete its bundles from the folders above, then forget its receipts:

```sh
pkgutil --pkgs | grep com.hamelatoire.open-compressor
sudo pkgutil --forget com.hamelatoire.open-compressor.vst3   # and .clap, .au, .auv3
```

To build the package yourself on a Mac, bundle the plugin and the Audio Unit as above, then run
`./installer/macos/build.sh`. It writes the package to `target/installer/`. See
[ADR 0014](docs/adr/0014-macos-installer-with-pkgbuild.md).

### Installing on Linux with a package

Download the package for your distribution from the
[latest release](https://github.com/hamelatoire-plugins/open-compressor/releases/latest):

- Debian and Ubuntu: `open-compressor-<version>-linux-amd64.deb`, with `sudo apt install ./<file>`
- Fedora: `open-compressor-<version>-linux-x86_64.rpm`, with `sudo dnf install ./<file>`
- Arch: `open-compressor-<version>-linux-x86_64.pkg.tar.zst`, with `sudo pacman -U ./<file>`

The packages install the plugin system-wide, to `/usr/lib/vst3/Compressor.vst3` and
`/usr/lib/clap/Compressor.clap`, which hosts scan by default. Install a newer one to update, and
remove it with your package manager (`open-compressor`). The packages aren't signed yet.

Without root, copy `Compressor.vst3` to `~/.vst3` and `Compressor.clap` to `~/.clap` from the zip
instead. If you have both, your host may list the plugin twice.

To build the packages yourself, bundle the plugin, then run `./installer/linux/build.sh`. It
builds each format whose tool is installed (`dpkg-deb`, `rpmbuild`, `makepkg`) and writes them to
`target/installer/`. See [ADR 0016](docs/adr/0016-linux-packages.md).

## Tests

```sh
cargo test --lib
```

The tests check the static curve against the published soft-knee formula over a range of
thresholds, ratios (∞:1 included) and knees, that the attack and release reach 63 % in their
time constants, that auto release recovers fast after a peak and slowly after sustained
compression, the peak and RMS detectors on sines, the stereo link, the sidechain filter's
response, that a steady tone settles on the curve, that the reported latency matches the
lookahead and that dry and compressed sound are delayed alike, that lookahead catches the start
of a burst, the dry/wet mix, the external sidechain, auto makeup, that processing never
allocates, that every factory preset names real parameters in range, compresses without
NaNs and is recognised until a knob moves, and that user presets save, load and delete as JSON
files, skipping files they can't read.

## Releases

To publish a [release](https://github.com/hamelatoire-plugins/open-compressor/releases), add a
label to the pull request before merging it:

| Label           | Example         |
| --------------- | --------------- |
| `release:patch` | 0.1.4 → 0.1.5   |
| `release:minor` | 0.1.4 → 0.2.0   |
| `release:major` | 0.1.4 → 1.0.0   |

A merge without one of these labels publishes nothing. The release has the VST3 and CLAP
bundles for Windows, Linux and macOS attached, the Audio Units in the macOS zip, and the Windows and macOS
installers. To publish a specific version, push a tag such as `v0.2.0`. See
[ADR 0009](docs/adr/0009-release-label-on-the-pull-request.md).

After a release, run `/update-website` in Claude Code. The skill in
`.claude/skills/update-website/` compares the site in `site/` with what the release contains,
then opens a pull request for whatever is out of date.

## Licence

GPL-3.0-or-later; see `COPYING`.
