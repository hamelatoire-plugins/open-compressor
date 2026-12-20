---
status: accepted (built)
---

# Host tests drive the plugin, and CI runs third-party validators

`src/host_tests.rs` runs `OpenCompressor::activate` and `process` the way a host does, with a stand-in context. It checks that host blocks of 1, 7, 64, 100, 441, 480, 512 and 4096 frames give bit for bit the output of one long block, at 44.1, 48, 96 and 192 kHz. Open Bass Pedalboard found its output depending on the block size (its ADR 0069). This plugin works sample by sample and already passed, so no processing changed.

A `validate` job in `.github/workflows/build.yml` runs `clap-validator` 0.4.1 on the CLAP (Windows and Linux) and `pluginval` 1.0.4 at strictness 5 on the VST3 (Windows). It has `continue-on-error` and isn't one of the ruleset's required checks, so a failure shows without blocking a merge.

## Consequences

The tests can't cover what only a real host does: editor scaling, keyboard focus, delay compensation and the restart in ADR 0017. Those need a run by hand in Logic, Reaper and Bitwig.
