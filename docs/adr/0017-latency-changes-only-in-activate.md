---
status: accepted (built)
---

# Latency is reported only from `activate()`; a new Lookahead asks the host to restart

CLAP 1.2 lets a plugin change its latency only inside `clap_plugin::activate()`. ADR 0007 had the Lookahead knob change the latency from `process`, and nice-plug then calls the host's latency callback outside `activate()` if the plugin has been deactivated in the meantime, which clap-validator fails.

So the lookahead that runs, and the latency it adds, are read in `activate()` and held. When the knob settles on another value for half a second, the plugin calls `request_restart`; the host deactivates and reactivates it, and `activate()` takes the new value and reports the new latency. Until then the old lookahead keeps running and the header shows "restart pending".

## Considered Options

- **A fixed latency of 10 ms** with the knob live inside it: no restarts, but every instance adds 10 ms even with lookahead off, as ADR 0007 already turned down. The user chose the restart.
- **Restarting on every change:** a knob drag would restart the plugin many times.

## Consequences

- No latency by default, and a saved session loads with its own lookahead, since hosts restore the state before activating. It sounds as it did.
- A Lookahead change, by knob, preset or automation, takes effect after a short restart, which may click. Don't automate it.
- A host that ignores `request_restart` keeps the old lookahead until the plugin is turned off and on.
- The standalone can't restart itself: it runs without lookahead.
- `latency_is_only_reported_from_activate` and `a_knob_put_back_needs_no_restart` in `src/host_tests.rs` hold this.
- The half second is counted in processed samples, so nothing restarts while the host isn't processing.
