---
status: accepted (built)
---

# Keyboard, contrast, colour vision and screen-reader labels

Following Open Bass Pedalboard's ADR 0068:

- **Keyboard.** Knobs and the transfer curve take focus with Tab and show a ring. Arrows step them by 1 %, Page Up and Down by 10 %, and Shift a tenth as far (at least one step of the parameter). The switches are egui buttons and already worked with Space and Enter.
- **Contrast.** The dim grey used for axis labels and disabled knobs was 80, about 2.3:1. It is now 136, the smallest grey at 4.5:1 on all three panels. `text_colours_pass_aa_on_every_panel` checks the text colours.
- **Colour vision.** The colours that carry meaning (green against orange on the curve's dot, blue against orange on a knob) stay apart under protanopia, deuteranopia and tritanopia (`colours_that_mean_different_things_differ_for_colour_blind_eyes`), so they didn't change.
- **Screen readers.** Knobs and switches give egui a name and state. Nothing reaches the operating system yet: egui-baseview has no AccessKit bridge, and building one is out of scope here.
