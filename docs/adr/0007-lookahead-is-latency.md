---
status: accepted (built), when the latency changes is superseded by ADR 0017
---

# Lookahead delays the audio and is reported as latency

Lookahead (0 to 10 ms) delays the audio, dry and compressed alike, while the detector reads the undelayed sidechain, so the gain reduction can start before a peak arrives. The delay is whole samples (`compressor::lookahead_samples`). The plugin reports it to the host as latency when it activates and whenever the Lookahead knob changes it, so the host keeps the track in time. At 0 ms there's no latency at all.

## Considered Options

- **A fixed latency of the longest lookahead:** steady, but every instance would add 10 ms even with lookahead off.
- **A separate lookahead switch:** the knob at 0 already is the off position.

## Consequences

- Changing Lookahead changes the latency. Hosts handle that, but some briefly pause or click, so it isn't something to automate during playback.
- The standalone can't report latency, so its output is late by the lookahead.
- `lookahead_sets_the_latency_and_delays_dry_and_wet_alike` checks the reported latency against the delay for several rates.
