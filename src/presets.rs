//! The factory presets (ADR 0013).
//!
//! A preset is a list of parameter values by ID, in plain units (switches 0 or 1, choices by
//! their index). Any parameter a preset leaves out goes back to its default, so applying a
//! preset always lands on the same sound. The editor applies them through the host like any
//! other knob move, so they're undoable and automatable, and it shows a preset's name for as
//! long as every parameter still matches it.

use nice_plug::context::gui::GuiContext;
use nice_plug::prelude::*;

pub struct Preset {
    pub name: &'static str,
    pub description: &'static str,
    pub values: &'static [(&'static str, f32)],
}

pub const PRESETS: [Preset; 7] = [
    Preset {
        name: "Vocal Leveler",
        description: "Evens out a voice: RMS detection, a wide knee and auto release ride the phrases without grabbing the consonants",
        values: &[
            ("threshold", -24.0), ("ratio", 3.0), ("knee", 10.0),
            ("attack", 8.0), ("release", 120.0), ("auto_release", 1.0), ("detection", 1.0),
            ("makeup", 5.0), ("sc_hpf", 1.0), ("sc_hpf_freq", 100.0),
        ],
    },
    Preset {
        name: "Drum Bus Glue",
        description: "A couple of dB of slow, gentle compression that pulls a kit together; the sidechain filter stops the kick from pumping it",
        values: &[
            ("threshold", -20.0), ("ratio", 2.0), ("knee", 6.0),
            ("attack", 30.0), ("release", 200.0), ("auto_release", 1.0),
            ("makeup", 2.0), ("sc_hpf", 1.0), ("sc_hpf_freq", 90.0),
        ],
    },
    Preset {
        name: "Punchy Snare",
        description: "A slow attack lets the stick through and a fast release brings the body back up, for more crack and snap",
        values: &[
            ("threshold", -24.0), ("ratio", 5.0), ("knee", 3.0),
            ("attack", 15.0), ("release", 60.0),
            ("makeup", 4.0),
        ],
    },
    Preset {
        name: "Parallel Smash",
        description: "Crushes hard and fast, then blends a third of it under the dry sound: thicker drums that keep their transients",
        values: &[
            ("threshold", -40.0), ("ratio", 20.0), ("knee", 0.0),
            ("attack", 1.0), ("release", 80.0),
            ("makeup", 12.0), ("mix", 0.35),
        ],
    },
    Preset {
        name: "Bass Control",
        description: "Steadies a bass line's level with RMS detection and a release slow enough not to distort the low notes",
        values: &[
            ("threshold", -22.0), ("ratio", 4.0), ("knee", 6.0),
            ("attack", 20.0), ("release", 180.0), ("detection", 1.0),
            ("makeup", 4.0),
        ],
    },
    Preset {
        name: "Gentle Master",
        description: "A low ratio with a very soft knee and auto release for a mix: a dB or two of control you barely hear",
        values: &[
            ("threshold", -12.0), ("ratio", 1.5), ("knee", 12.0),
            ("attack", 30.0), ("release", 300.0), ("auto_release", 1.0), ("detection", 1.0),
            ("makeup", 1.5), ("sc_hpf", 1.0), ("sc_hpf_freq", 60.0),
        ],
    },
    Preset {
        name: "Peak Catcher",
        description: "Leaves everything alone except the loudest peaks, which a fast attack and 2 ms of lookahead catch before they get through",
        values: &[
            ("threshold", -6.0), ("ratio", 20.0), ("knee", 2.0),
            ("attack", 0.1), ("release", 50.0),
            ("lookahead", 2.0),
        ],
    },
];

/// The parameters a preset doesn't set itself: the sidechain routing, which depends on what
/// the session sends to the plugin, and SC listen, which is for monitoring, not the sound.
pub const KEPT: [&str; 2] = ["sidechain", "sc_listen"];

impl Preset {
    /// The normalized value this preset gives the parameter, or `None` for one it keeps.
    ///
    /// # Safety
    ///
    /// `param` must point into parameters that are still alive.
    pub unsafe fn target(&self, id: &str, param: ParamPtr) -> Option<f32> {
        if KEPT.contains(&id) {
            return None;
        }
        unsafe {
            Some(match self.values.iter().find(|(i, _)| *i == id) {
                Some(&(_, plain)) => param.preview_normalized(plain),
                None => param.default_normalized_value(),
            })
        }
    }

    /// Whether every parameter matches this preset.
    pub fn matches(&self, params: &dyn Params) -> bool {
        params.param_map().into_iter().all(|(id, ptr, _)| unsafe {
            self.target(&id, ptr).is_none_or(|t| (ptr.unmodulated_normalized_value() - t).abs() < 1e-4)
        })
    }

    /// Sets every parameter through the host, as one gesture per parameter.
    pub fn apply(&self, params: &dyn Params, gui: &GuiContext) {
        for (id, ptr, _) in params.param_map() {
            unsafe {
                if let Some(t) = self.target(&id, ptr) {
                    gui.raw_begin_set_parameter(ptr);
                    gui.raw_set_parameter_normalized(ptr, t);
                    gui.raw_end_set_parameter(ptr);
                }
            }
        }
    }
}

/// The preset the parameters match, if any.
pub fn current(params: &dyn Params) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.matches(params))
}
