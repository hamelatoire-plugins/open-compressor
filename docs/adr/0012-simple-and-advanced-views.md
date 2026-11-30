---
status: accepted (built)
---

# Simple and advanced views

The window has two views, picked with SIMPLE and ADVANCED at the top:

- **Simple** (the default) shows Threshold, Ratio, Attack, Release, Makeup and Mix in one row, with the Auto release and Auto makeup switches. The graphs take the height the second row of knobs gave up.
- **Advanced** adds Knee, Stereo link, Lookahead, the sidechain filter's frequency, Detection, the external sidechain, the sidechain filter and SC listen.

The view only changes what's drawn. Every parameter stays the same in both views: hidden ones keep their values, keep shaping the sound, and stay automatable. Switching views never changes the audio.

When a control the simple view hides is away from its default, the simple view says so in orange under its switches ("Also set in Advanced: Lookahead, SC filter"). Clicking that line opens the advanced view. `CompressorParams::hidden_changes` decides what counts. The sidechain filter's frequency only counts while the filter is on, since it does nothing otherwise.

The view is saved with the session in a `#[persist = "advanced_view"]` field, not a parameter, so hosts don't list it among the automatable parameters.

## Considered Options

- **Hide the advanced controls behind a collapsible panel that grows the window:** hosts handle a plugin resizing itself unevenly, and the window size is the user's choice.
- **Reset the hidden controls when switching to simple:** switching views would change the sound, and switching back would lose settings.
- **A parameter for the view:** it would show up in the host's automation list, and automating a view makes no sense.
- **Open sessions saved before this change in the advanced view:** sessions don't record which view they were made in, so they can't be told apart from new instances. The hidden-settings warning covers them instead: a session that uses lookahead or the sidechain opens in the simple view with those named.

## Consequences

- `advanced_view` is a saved identity like the parameter IDs: renaming it resets every saved session to the simple view.
- A new control has to be put in one view or the other. If it goes in the advanced view only, add it to `hidden_changes`.
- `simple_view_flags_hidden_controls_that_shape_the_sound` and `the_view_is_saved_with_the_session` cover the warning and the saving. How the views look still needs checking in a host or the standalone.
- The other plugins in the family can follow the same pattern: a persisted view flag, a fixed window size and a warning for hidden settings that are changed.
