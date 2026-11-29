---
status: accepted (built)
---

# A feed-forward compressor in the log domain, built from separate blocks

The compressor measures the sidechain, not its own output (feed-forward), and works in decibels from the detector on: sidechain → high-pass filter → level detector (dB) → stereo link → gain computer → attack and release → gain applied to the (delayed) audio. The attack and release smooth the gain reduction itself, after the gain computer, rather than the level before it (the "smooth, decoupled" design in Giannoulis, Massberg and Reiss, "Digital Dynamic Range Compressor Design", JAES 2012). The gain computer is their soft-knee curve, so the transfer curve the editor draws is exactly the one applied.

Each block is its own module in `src/dynamics/` with its own tests: `detector.rs`, `gain_computer.rs`, `envelope.rs`, `filter.rs` and `delay.rs`. `src/compressor.rs` only wires them together. The family's limiter, gate and de-esser follow the same ideas, so the blocks are written to be copied into them as they are.

## Considered Options

- **Feedback (detecting the output), like many analogue compressors:** smooth and forgiving, but the static curve then depends on the time constants, ratios above about 10:1 can't be reached, and lookahead can't work.
- **Smoothing the level before the gain computer:** the release then depends on how far over the threshold the signal was, and the attack and release interact with the knee.
- **Linear-domain gain smoothing:** cheaper, but the release would sound different at different depths of compression.

## Consequences

- Attack and release times are one-pole time constants: a step gets 63 % of the way in that time (`envelope.rs`). That's what the tests check.
- The detector, curve and envelope are tested on their own against formulas, so a change to one shows up in its own tests.
