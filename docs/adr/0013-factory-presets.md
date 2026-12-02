---
status: accepted (built)
---

# Factory presets

A PRESET menu in the header, next to SIMPLE and ADVANCED so it shows in both views, offers starting points: Vocal Leveler, Drum Bus Glue, Punchy Snare, Parallel Smash, Bass Control, Gentle Master and Peak Catcher. They live in `src/presets.rs` as lists of parameter values by ID, in plain units (switches 0 or 1, Detection by its index).

- **A preset sets every parameter except the kept ones.** Any parameter a preset doesn't list goes back to its default, so a preset always lands on the same sound whatever was set before. The kept ones (`KEPT`) are the external sidechain switch, which depends on what the session routes to the plugin, and SC listen, which is for monitoring. Mix is not kept: parallel compression is part of a preset's sound.
- **Presets go through the host.** Applying one sets each parameter with a begin/set/end gesture through the `GuiContext`, like a knob move, so the host can undo it and records it as automation.
- **The menu shows "Custom" once a knob moves.** It shows the name of the preset every parameter still matches, or "Custom" when none does. Moving a kept control doesn't count. Hovering a preset shows what it's for.

## Considered Options

- **Host presets only (CLAP/VST3 preset files):** each host shows them differently and some not at all; the menu is the same everywhere. Hosts can still save their own presets as usual.
- **Leave unlisted parameters alone:** a preset would sound different depending on what was set before, and the menu couldn't tell whether it still applies.
- **Set the parameters directly instead of through the host:** the host wouldn't know they changed, so undo, automation and the host's display would be out of step.
- **Keep Mix like the family's other global controls:** Parallel Smash needs its own mix.

## Consequences

- A new parameter goes back to its default whenever a preset is applied. Give it a value in the presets that need one, or add it to `KEPT`.
- `nan_free_through_every_preset`, `presets_name_real_parameters_in_range` and `an_applied_preset_is_recognised_until_a_knob_moves` cover the presets; how they sound still needs listening to.
- The menu isn't saved: it's worked out from the parameters, so a session reopens on the preset it still matches.

## User presets

Saving the current settings as a preset of your own, and loading or deleting it, sits in the same menu. It's described in [ADR 0015](0015-user-presets.md). User presets are JSON files in the Documents folder rather than part of this list, and they follow the same rules: the `KEPT` controls are left alone and missing parameters go back to their defaults.
