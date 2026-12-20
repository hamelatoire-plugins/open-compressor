---
status: accepted
---

# Open Bass Pedalboard's compressor research changes nothing here

The pedalboard's ADR 0026 added an RMS detector, a two-stage program-dependent release and a parallel blend to its compressor, partly from this plugin's ADRs 0003 and 0004. All three are already here as Detection, Auto release and Mix.

Not adopted:

- **RMS and two-stage as the defaults:** chosen for a held low E. Changing defaults here would change what a new instance sounds like on every other source.
- **A 20 ms RMS window and a +2.5 dB calibration:** voiced for bass. The window stays 10 ms.
- **A gain reduction meter that reads the mixed signal when Mix is under 100 %:** this meter shows what the compressor is doing to the wet path, the usual reading on a parallel compressor, and it matches the curve and graph drawn next to it.
