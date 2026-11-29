---
status: accepted (built)
---

# Auto release has a fast and a slow stage

With Auto release on, the Release knob is ignored and the gain reduction recovers in two stages (`envelope.rs`). A fast stage follows the gain computer with the attack time and a 50 ms release. A slow stage follows the fast one, building up over 400 ms and letting go over 1.5 s. The gain reduction applied is the deeper of the two. A short peak barely moves the slow stage, so it recovers in about 50 ms. Compression that lasts builds the slow stage up, so it lets go slowly, without the pumping a fast release would cause on sustained material.

## Considered Options

- **A release time scaled by the crest factor:** one stage, but it needs a second detector and a mapping that is harder to reason about and to test.
- **Auto release scaling the Release knob:** keeps the knob live, but it then means something different in each mode.

## Consequences

- The stage times are constants in `envelope.rs`. Changing them changes how saved sessions with Auto release sound.
- `auto_release_is_fast_after_a_peak_and_slow_after_sustained_reduction` checks the two behaviours.
