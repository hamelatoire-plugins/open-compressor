---
status: accepted (built)
---

# The external sidechain is an auxiliary input, with a high-pass filter

Both audio layouts (stereo and mono) have an auxiliary input named "Sidechain" as wide as the main one. The CLAP and VST3 hosts show it as the plugin's sidechain, and the Audio Unit gets it as a second input bus through clap-wrapper. The Sidechain switch chooses between the plugin's own input (INT) and that bus (EXT). EXT with nothing routed detects silence, so the editor says when the bus hasn't carried any sound yet.

Whichever signal drives it passes through an optional 12 dB per octave high-pass filter (20 Hz to 1 kHz), so kick drums and bass don't pump the compressor. SC listen sends the filtered sidechain to the output to hear what the detector hears.

## Considered Options

- **A separate plugin variant with the sidechain:** some hosts list sidechain plugins separately, but that doubles the identities to keep stable.
- **A sidechain EQ with several bands:** more control, but the high-pass filter covers the common case.

## Consequences

- The standalone's CPAL backends can't feed a sidechain, so EXT detects silence there. The JACK backend can.
- Each output channel is detected from the sidechain channel with the same index, or the last one if the sidechain has fewer.
