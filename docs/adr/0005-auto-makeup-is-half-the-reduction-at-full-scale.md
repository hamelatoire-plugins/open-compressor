---
status: accepted (built)
---

# Auto makeup is half the curve's reduction at 0 dBFS

With Auto makeup on, the Makeup knob is ignored and the makeup gain is half the gain reduction the static curve applies to a full-scale input (`compressor::auto_makeup_db`). At a -18 dB threshold and 4:1 that's +6.75 dB. It moves with the threshold, ratio and knee, so trying settings doesn't change the loudness as much, and it depends only on the curve, so it doesn't drift with the material.

## Considered Options

- **The full reduction at 0 dBFS:** brings peaks back to full scale, but pushes quiet passages far above where they were and easily clips.
- **Measuring the loudness before and after:** follows the material, but it moves while playing, which sounds like a second, slow compressor.

## Consequences

- The formula is part of how saved sessions sound: changing it changes them.
- The editor's Makeup knob tooltip shows the auto value.
