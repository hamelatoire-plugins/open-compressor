use crate::accessibility::key_step;
use crate::compressor::auto_makeup_db;
use crate::dynamics::FLOOR_DB;
use crate::presets::{current, KEPT, PRESETS};
use crate::update_check::{self, Notice, Updates};
use crate::user_presets::{Factory, PresetMenu};
use crate::{CompressorParams, DetectionParam, OpenCompressor, Shared, GRAPH_LENGTH};
use egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, Vec2};
use nice_plug::{context::gui::GuiContext, editor::dpi::LogicalSize, prelude::*};
use nice_plug_egui::{
    create_egui_editor, resizable_window::ResizableWindow, EguiEditor, EguiEditorState,
    EguiNiceSettings, NiceEguiApp, RepaintNotifier,
};
use std::f32::consts::PI;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;

const BACKGROUND: Color32 = Color32::from_rgb(18, 22, 28);
const PANEL: Color32 = Color32::from_rgb(27, 34, 43);
const GRAPH: Color32 = Color32::from_rgb(13, 17, 23);
const GRID: Color32 = Color32::from_rgb(44, 53, 66);
const FAINT: Color32 = Color32::from_rgb(28, 35, 45);
const LABEL: Color32 = Color32::from_rgb(130, 142, 158);
const TEXT: Color32 = Color32::from_gray(220);
const ACCENT: Color32 = Color32::from_rgb(72, 176, 235);
const REDUCTION: Color32 = Color32::from_rgb(240, 130, 70);
const LEVEL: Color32 = Color32::from_rgb(90, 200, 130);
const HOT: Color32 = Color32::from_rgb(235, 80, 70);
const WAVE: Color32 = Color32::from_rgb(120, 132, 148);
const DIM: Color32 = Color32::from_gray(136);

const WINDOW_SIZE: LogicalSize<f32> = LogicalSize::new(980.0, 600.0);
const MIN_SIZE: LogicalSize<f32> = LogicalSize::new(900.0, 560.0);

/// The level meters' range, in dB.
const METER_MIN: f32 = -60.0;
const METER_MAX: f32 = 6.0;
/// The gain reduction meter's and graph's depth, in dB.
const REDUCTION_RANGE: f32 = 24.0;
/// The transfer curve's range, in dB, on both axes.
const CURVE_MIN: f32 = -60.0;
/// How fast the meters fall, in dB per second.
const FALL_DB_PER_SECOND: f32 = 30.0;

pub type Editor = EguiEditor<CompressorEditor>;

pub fn default_state() -> Arc<EguiEditorState> {
    EguiEditorState::from_size(WINDOW_SIZE, 1.0)
}

pub fn create(
    editor_state: Arc<EguiEditorState>,
    params: Arc<CompressorParams>,
    shared: Arc<Shared>,
) -> Option<Editor> {
    create_egui_editor(
        editor_state,
        RepaintNotifier::new(),
        EguiNiceSettings::new().with_resize_hint(ResizeHint::resizable().with_min_logical_size(MIN_SIZE)),
        CompressorEditor {
            presets: PresetMenu::new(OpenCompressor::NAME, OpenCompressor::CLAP_ID, &KEPT, params.user_preset.clone()),
            params,
            shared,
            updates: Updates::new(),
            gui: None,
            meters: Meters::default(),
        },
    )
}

/// The meters as drawn: they jump up to a new peak and fall back slowly.
struct Meters {
    input: [f32; 2],
    output: [f32; 2],
    reduction: f32,
    last: Option<Instant>,
}

impl Default for Meters {
    fn default() -> Self {
        Self { input: [FLOOR_DB; 2], output: [FLOOR_DB; 2], reduction: 0.0, last: None }
    }
}

impl Meters {
    fn update(&mut self, shared: &Shared) {
        let now = Instant::now();
        let fall = self.last.map_or(0.0, |t| (now - t).as_secs_f32()) * FALL_DB_PER_SECOND;
        self.last = Some(now);
        let take = |a: &AtomicF32, reset: f32| a.swap(reset, Ordering::Relaxed);
        for c in 0..2 {
            self.input[c] = (self.input[c] - fall).max(take(&shared.input_peak[c], FLOOR_DB));
            self.output[c] = (self.output[c] - fall).max(take(&shared.output_peak[c], FLOOR_DB));
        }
        self.reduction = (self.reduction + fall).min(take(&shared.gain_reduction, 0.0)).min(0.0);
    }
}

pub struct CompressorEditor {
    params: Arc<CompressorParams>,
    shared: Arc<Shared>,
    /// Only set while the window is open.
    gui: Option<GuiContext>,
    meters: Meters,
    /// The preset menu, with the user presets (ADR 0015).
    presets: PresetMenu,
    /// The opt-in update check (ADR 0019).
    updates: Updates,
}

impl NiceEguiApp for CompressorEditor {
    fn build(
        &mut self,
        ctx: egui::Context,
        gui: GuiContext,
        _frame: &mut nice_plug_egui::Frame,
    ) -> Result<(), nice_plug_egui::baseview::HandlerError> {
        let mut style = (*ctx.global_style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = BACKGROUND;
        style.visuals.selection.bg_fill = ACCENT.gamma_multiply(0.6);
        ctx.set_global_style(style);
        self.gui = Some(gui);
        self.presets.refresh();
        self.updates.start();
        Ok(())
    }

    fn editor_closed(&mut self) {
        self.gui = None;
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut nice_plug_egui::Frame) {
        let Some(gui) = self.gui.as_ref() else {
            return;
        };
        let setter = &gui.param_setter();
        let (params, shared) = (&*self.params, &*self.shared);
        self.meters.update(shared);
        let meters = &self.meters;
        let advanced = params.advanced_view.load(Ordering::Relaxed);
        ui.ctx().request_repaint();

        ResizableWindow::new("resize")
            .min_size(Vec2::new(MIN_SIZE.width, MIN_SIZE.height))
            .show(ui, |ui| {
                egui::Frame::default().inner_margin(10.0).show(ui, |ui| {
                    top_bar(ui, gui, params, shared, &mut self.presets, &mut self.updates);
                    ui.add_space(6.0);

                    let full = ui.available_rect_before_wrap();
                    ui.allocate_rect(full, Sense::hover());
                    let gap = 10.0;
                    // The simple view has one row of knobs, so the graphs get the rest.
                    let bottom_height = if advanced { 216.0 } else { 112.0 };
                    let bottom = Rect::from_min_max(Pos2::new(full.left(), full.bottom() - bottom_height), full.max);
                    let top = Rect::from_min_max(full.min, Pos2::new(full.right(), bottom.top() - gap));
                    let curve_rect = Rect::from_min_size(top.min, Vec2::splat(top.height()));
                    let meters_rect = Rect::from_min_max(Pos2::new(top.right() - 190.0, top.top()), top.max);
                    let graph_rect = Rect::from_min_max(
                        Pos2::new(curve_rect.right() + gap, top.top()),
                        Pos2::new(meters_rect.left() - gap, top.bottom()),
                    );
                    let toggles_rect = Rect::from_min_max(Pos2::new(bottom.right() - 300.0, bottom.top()), bottom.max);
                    let knobs_rect = Rect::from_min_max(bottom.min, Pos2::new(toggles_rect.left() - gap, bottom.bottom()));

                    transfer_curve(ui, setter, curve_rect, params, shared);
                    history_graph(ui, graph_rect, shared);
                    status(ui, graph_rect, params, shared);
                    level_meters(ui, meters_rect, meters, shared);
                    knobs(ui, setter, knobs_rect, params, advanced);
                    if advanced {
                        toggles(ui, setter, toggles_rect, params, shared);
                    } else {
                        simple_toggles(ui, setter, toggles_rect, params);
                    }
                });
            });
    }
}

fn set<P: Param>(setter: &ParamSetter, param: &P, value: P::Plain) {
    setter.begin_set_parameter(param);
    setter.set_parameter(param, value);
    setter.end_set_parameter(param);
}

fn top_bar(ui: &mut egui::Ui, gui: &GuiContext, params: &CompressorParams, shared: &Shared, presets: &mut PresetMenu, updates: &mut Updates) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("OPEN COMPRESSOR").size(17.0).strong().color(Color32::from_gray(225)));
        ui.add_space(10.0);
        let advanced = params.advanced_view.load(Ordering::Relaxed);
        for (text, value, hover) in [
            ("SIMPLE", false, "The main controls only. The hidden ones keep working as set"),
            ("ADVANCED", true, "Every control: knee, detection, stereo link, lookahead and the sidechain"),
        ] {
            if ui.add_sized([76.0, 22.0], egui::Button::selectable(advanced == value, text)).on_hover_text(hover).clicked() {
                params.advanced_view.store(value, Ordering::Relaxed);
            }
        }
        ui.add_space(4.0);
        ui.label(RichText::new("PRESET").color(LABEL));
        let factory: Vec<Factory> = PRESETS.iter().map(|p| Factory { name: p.name, description: p.description }).collect();
        let selected = current(params).and_then(|c| PRESETS.iter().position(|p| p.name == c.name));
        if let Some(preset) = presets.ui(ui, params, gui, &factory, selected).and_then(|i| PRESETS.get(i)) {
            preset.apply(params, gui);
        }
        update_menu(ui, updates);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let latency_ms = shared.latency_seconds.load(Ordering::Relaxed) * 1000.0;
            let latency = if latency_ms > 0.0 { format!("{latency_ms:.1} ms") } else { "0 ms".to_owned() };
            ui.label(RichText::new(latency).color(LABEL))
                .on_hover_text("Latency. Lookahead delays the sound, and your host delays the other tracks to match.");
        });
    });
}

/// The update menu (ADR 0019): the notice when a newer release is out, and the opt-in
/// setting. The text says what is sent. Nothing is downloaded or installed.
fn update_menu(ui: &mut egui::Ui, updates: &mut Updates) {
    let notice: Option<Notice> = updates.visible();
    let label = match &notice {
        Some(_) => RichText::new("New version").color(REDUCTION).strong(),
        None => RichText::new("Updates"),
    };
    ui.menu_button(label, |ui| {
        ui.set_min_width(260.0);
        if let Some(n) = &notice {
            ui.label(format!("{} is out.", n.tag));
            if ui.button("Open release page").clicked() {
                update_check::open_release_page(&n.url);
            }
            if ui.button("Skip this version").clicked() {
                updates.skip(&n.tag);
            }
            if ui.button("Dismiss").clicked() {
                updates.dismiss();
            }
            ui.separator();
        }
        let mut on = updates.state.enabled;
        if ui.checkbox(&mut on, "Check for updates").changed() {
            updates.set_enabled(on);
        }
        ui.label(RichText::new("Off by default. When on, at most once a day, it asks GitHub for the latest release. Sent: your IP address and this plugin's version. Nothing is downloaded or installed.").small());
    });
}

/// Steps a focused control by the arrow and page keys (ADR 0021), and draws its focus ring.
fn keyboard(ui: &egui::Ui, response: &egui::Response, setter: &ParamSetter, param: &FloatParam, ring: Rect) {
    if !response.has_focus() {
        return;
    }
    // Without this the arrows move the focus to the next control instead.
    let filter = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
    ui.memory_mut(|m| m.set_focus_lock_filter(response.id, filter));
    ui.painter().rect_stroke(ring, 6.0, Stroke::new(2.0, TEXT), egui::StrokeKind::Outside);
    let delta = key_step(ui);
    if delta == 0.0 {
        return;
    }
    let now = param.unmodulated_normalized_value();
    let mut next = (now + delta).clamp(0.0, 1.0);
    // A fine step smaller than the parameter's own step still moves it by one.
    if param.preview_plain(next) == param.preview_plain(now) {
        next = if delta > 0.0 { param.next_normalized_step(now, true) } else { param.previous_normalized_step(now, true) };
    }
    set(setter, param, param.preview_plain(next));
}

/// What needs saying about the sound or the host, along the bottom of the graph, where there's
/// room for it at any window size.
fn status(ui: &mut egui::Ui, graph: Rect, params: &CompressorParams, shared: &Shared) {
    let mut lines = Vec::new();
    if shared.lookahead_pending.load(Ordering::Relaxed) {
        lines.push((
            "Lookahead: restart pending",
            REDUCTION,
            "The new Lookahead takes effect when the host restarts the plugin. If it doesn't by itself, turn the plugin off and on again.",
        ));
    }
    if params.sidechain.value() {
        let (text, color) = if shared.sidechain_connected.load(Ordering::Relaxed) {
            ("Sidechain: external", ACCENT)
        } else {
            ("Sidechain: external (nothing routed yet)", REDUCTION)
        };
        lines.push((text, color, "Route a track to this plugin's sidechain input in your host"));
    }
    for (i, (text, color, hover)) in lines.into_iter().enumerate() {
        let line = Rect::from_min_size(graph.left_bottom() + Vec2::new(44.0, -34.0 - 18.0 * i as f32), Vec2::new(graph.width() - 56.0, 18.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(line));
        child.label(RichText::new(text).color(color).background_color(GRAPH)).on_hover_text(hover);
    }
}

/// The static curve, input level across and output level up, with the detector's level as a
/// dot on it. Drag up or down on it to move the threshold, double-click to reset it.
fn transfer_curve(ui: &mut egui::Ui, setter: &ParamSetter, rect: Rect, params: &CompressorParams, shared: &Shared) {
    let id = ui.scope_id().with("curve");
    let response = ui
        .interact(rect, id, Sense::click_and_drag())
        .on_hover_text("Drag up or down to move the threshold. Double-click to reset it.");
    let threshold = &params.threshold;
    if response.double_clicked() {
        set(setter, threshold, threshold.default_plain_value());
    } else if response.drag_started() {
        setter.begin_set_parameter(threshold);
        ui.data_mut(|d| d.insert_temp(id, threshold.value()));
    } else if response.dragged() {
        let value = ui.data_mut(|d| {
            let value = d.get_temp_mut_or(id, threshold.value());
            *value = (*value - response.drag_delta().y * -CURVE_MIN / rect.height()).clamp(-60.0, 0.0);
            *value
        });
        setter.set_parameter(threshold, (value * 10.0).round() / 10.0);
    }
    if response.drag_stopped() {
        setter.end_set_parameter(threshold);
    }

    response.widget_info(|| egui::WidgetInfo::slider(true, threshold.value() as f64, "Threshold, on the transfer curve"));
    keyboard(ui, &response, setter, threshold, rect.shrink(2.0));

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, GRAPH);
    let plot = Rect::from_min_max(rect.min + Vec2::new(34.0, 12.0), rect.max - Vec2::new(12.0, 30.0));
    let x_of = |db: f32| plot.left() + (db - CURVE_MIN) / -CURVE_MIN * plot.width();
    let y_of = |db: f32| plot.bottom() - (db.max(CURVE_MIN) - CURVE_MIN) / -CURVE_MIN * plot.height();
    for db in (-60..=0).step_by(12).map(|d| d as f32) {
        painter.line_segment([Pos2::new(x_of(db), plot.top()), Pos2::new(x_of(db), plot.bottom())], Stroke::new(1.0, FAINT));
        painter.line_segment([Pos2::new(plot.left(), y_of(db)), Pos2::new(plot.right(), y_of(db))], Stroke::new(1.0, FAINT));
        painter.text(Pos2::new(plot.left() - 6.0, y_of(db)), Align2::RIGHT_CENTER, format!("{db:.0}"), FontId::proportional(10.0), DIM);
        painter.text(Pos2::new(x_of(db), plot.bottom() + 4.0), Align2::CENTER_TOP, format!("{db:.0}"), FontId::proportional(10.0), DIM);
    }
    // Unity, for comparison.
    painter.line_segment([Pos2::new(x_of(CURVE_MIN), y_of(CURVE_MIN)), Pos2::new(x_of(0.0), y_of(0.0))], Stroke::new(1.0, GRID));

    let curve = params.curve();
    let tx = x_of(curve.threshold_db);
    painter.line_segment([Pos2::new(tx, plot.top()), Pos2::new(tx, plot.bottom())], Stroke::new(1.0, ACCENT.gamma_multiply(0.35)));
    if curve.knee_db > 0.0 {
        let knee = Rect::from_x_y_ranges(
            x_of((curve.threshold_db - curve.knee_db / 2.0).max(CURVE_MIN))..=x_of((curve.threshold_db + curve.knee_db / 2.0).min(0.0)),
            plot.y_range(),
        );
        painter.rect_filled(knee, 0.0, ACCENT.gamma_multiply(0.06));
    }
    let points: Vec<Pos2> = (0..=240)
        .map(|i| {
            let x = CURVE_MIN + -CURVE_MIN * i as f32 / 240.0;
            Pos2::new(x_of(x), y_of(curve.output_level(x)))
        })
        .collect();
    painter.add(Shape::line(points, Stroke::new(2.5, ACCENT)));

    let level = shared.level.load(Ordering::Relaxed);
    if level > CURVE_MIN {
        let x = level.min(0.0);
        let dot = Pos2::new(x_of(x), y_of(curve.output_level(x)));
        let color = if curve.gain_reduction(x) < -0.1 { REDUCTION } else { LEVEL };
        painter.circle_filled(dot, 5.0, color);
    }

    painter.text(rect.left_top() + Vec2::new(42.0, 16.0), Align2::LEFT_TOP, "TRANSFER", FontId::proportional(12.0), LABEL);
    painter.text(
        rect.left_top() + Vec2::new(42.0, 32.0),
        Align2::LEFT_TOP,
        format!("{:.1} dB  {}", curve.threshold_db, params.ratio),
        FontId::proportional(12.0),
        TEXT,
    );
    painter.text(rect.center_bottom() + Vec2::new(10.0, -4.0), Align2::CENTER_BOTTOM, "input dB", FontId::proportional(10.0), DIM);
}

/// The last four seconds: the input's level in grey behind, the gain reduction in orange
/// hanging from the top.
fn history_graph(ui: &mut egui::Ui, rect: Rect, shared: &Shared) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, GRAPH);
    let plot = Rect::from_min_max(rect.min + Vec2::new(36.0, 28.0), rect.max - Vec2::new(12.0, 12.0));
    let head = shared.graph_head.load(Ordering::Relaxed);
    let point = |ring: &[AtomicF32], i: usize| ring[(head + i) % GRAPH_LENGTH].load(Ordering::Relaxed);
    let x_of = |i: usize| plot.left() + plot.width() * i as f32 / (GRAPH_LENGTH - 1) as f32;
    let y_of_reduction = |db: f32| plot.top() + (-db).clamp(0.0, REDUCTION_RANGE) / REDUCTION_RANGE * plot.height();

    for db in [0.0, -6.0, -12.0, -18.0, -24.0] {
        let y = y_of_reduction(db);
        painter.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], Stroke::new(1.0, FAINT));
        painter.text(Pos2::new(plot.left() - 6.0, y), Align2::RIGHT_CENTER, format!("{db:.0}"), FontId::proportional(10.0), DIM);
    }

    // The input level, -60 to 0 dB from the bottom up.
    for i in 0..GRAPH_LENGTH {
        let db = point(&shared.graph_input, i);
        if db <= METER_MIN {
            continue;
        }
        let height = ((db - METER_MIN) / -METER_MIN).clamp(0.0, 1.0) * plot.height();
        let x = x_of(i);
        painter.line_segment([Pos2::new(x, plot.bottom()), Pos2::new(x, plot.bottom() - height)], Stroke::new(1.5, WAVE.gamma_multiply(0.35)));
    }

    // The gain reduction, filled down from 0 dB.
    let mut line: Vec<Pos2> = Vec::with_capacity(GRAPH_LENGTH);
    for i in 0..GRAPH_LENGTH {
        let p = Pos2::new(x_of(i), y_of_reduction(point(&shared.graph_reduction, i)));
        painter.line_segment([Pos2::new(p.x, plot.top()), p], Stroke::new(1.5, REDUCTION.gamma_multiply(0.25)));
        line.push(p);
    }
    painter.add(Shape::line(line, Stroke::new(2.0, REDUCTION)));

    painter.text(rect.left_top() + Vec2::new(12.0, 8.0), Align2::LEFT_TOP, "GAIN REDUCTION", FontId::proportional(12.0), LABEL);
    painter.text(rect.right_top() + Vec2::new(-12.0, 8.0), Align2::RIGHT_TOP, "last 4 seconds", FontId::proportional(12.0), DIM);
}

/// Input and output peak meters on either side of the gain reduction meter.
fn level_meters(ui: &mut egui::Ui, rect: Rect, meters: &Meters, shared: &Shared) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, PANEL);
    let channels = shared.channels.load(Ordering::Relaxed).clamp(1, 2);
    let bars = Rect::from_min_max(rect.min + Vec2::new(12.0, 34.0), rect.max - Vec2::new(12.0, 30.0));
    let column = bars.width() / 3.0;
    let y_of_level = |db: f32| bars.bottom() - ((db - METER_MIN) / (METER_MAX - METER_MIN)).clamp(0.0, 1.0) * bars.height();

    let level_meter = |index: usize, title: &str, values: &[f32; 2]| {
        let area = Rect::from_min_size(Pos2::new(bars.left() + column * index as f32, bars.top()), Vec2::new(column, bars.height()));
        let width = (column - 22.0) / channels as f32;
        for (c, &db) in values[..channels].iter().enumerate() {
            let left = area.left() + 6.0 + c as f32 * (width + 4.0);
            let bar = Rect::from_min_max(Pos2::new(left, area.top()), Pos2::new(left + width, area.bottom()));
            painter.rect_filled(bar, 2.0, GRAPH);
            let fill = Rect::from_min_max(Pos2::new(bar.left(), y_of_level(db)), bar.max);
            let color = if db > 0.0 { HOT } else if db > -6.0 { Color32::from_rgb(230, 200, 80) } else { LEVEL };
            painter.rect_filled(fill, 2.0, color);
        }
        let y0 = y_of_level(0.0);
        painter.line_segment([Pos2::new(area.left() + 4.0, y0), Pos2::new(area.right() - 12.0, y0)], Stroke::new(1.0, LABEL));
        painter.text(Pos2::new(area.center().x - 6.0, rect.top() + 12.0), Align2::CENTER_TOP, title, FontId::proportional(12.0), LABEL);
        let peak = values[..channels].iter().copied().fold(FLOOR_DB, f32::max);
        let text = if peak <= METER_MIN { "-∞".to_owned() } else { format!("{peak:.1}") };
        painter.text(Pos2::new(area.center().x - 6.0, rect.bottom() - 10.0), Align2::CENTER_BOTTOM, text, FontId::proportional(12.0), TEXT);
    };
    level_meter(0, "IN", &meters.input);
    level_meter(2, "OUT", &meters.output);

    // Gain reduction, from the top down.
    let area = Rect::from_min_size(Pos2::new(bars.left() + column, bars.top()), Vec2::new(column, bars.height()));
    let bar = Rect::from_center_size(area.center(), Vec2::new(column - 26.0, area.height()));
    painter.rect_filled(bar, 2.0, GRAPH);
    let depth = (-meters.reduction).clamp(0.0, REDUCTION_RANGE) / REDUCTION_RANGE * bar.height();
    painter.rect_filled(Rect::from_min_max(bar.min, Pos2::new(bar.right(), bar.top() + depth)), 2.0, REDUCTION);
    for db in [6.0, 12.0, 18.0] {
        let y = bar.top() + db / REDUCTION_RANGE * bar.height();
        painter.line_segment([Pos2::new(bar.left() - 4.0, y), Pos2::new(bar.left(), y)], Stroke::new(1.0, DIM));
    }
    painter.text(Pos2::new(area.center().x, rect.top() + 12.0), Align2::CENTER_TOP, "GR", FontId::proportional(12.0), LABEL);
    let text = if meters.reduction > -0.05 { "0.0".to_owned() } else { format!("{:.1}", meters.reduction) };
    painter.text(Pos2::new(area.center().x, rect.bottom() - 10.0), Align2::CENTER_BOTTOM, text, FontId::proportional(12.0), REDUCTION);
}

fn knobs(ui: &mut egui::Ui, setter: &ParamSetter, rect: Rect, params: &CompressorParams, advanced: bool) {
    ui.painter().rect_filled(rect, 6.0, PANEL);
    let auto_release = params.auto_release.value();
    let auto_makeup = params.auto_makeup.value();
    let makeup_hover = if auto_makeup {
        format!("Auto makeup is on: {:+.1} dB, half the gain reduction at 0 dBFS", auto_makeup_db(&params.curve()))
    } else {
        "Gain after compression, to bring the level back up".to_owned()
    };
    let threshold = (&params.threshold, "THRESHOLD", "The level where compression starts", true);
    let ratio = (&params.ratio, "RATIO", "How much the level over the threshold is turned down. 4:1 lets 1 dB through for every 4 dB over; ∞:1 holds it at the threshold", true);
    let attack = (&params.attack, "ATTACK", "How fast the gain reduction starts. Slower attacks let the start of each hit through", true);
    let release = (&params.release, "RELEASE", "How fast the gain reduction lets go. Auto release adapts it to the material", !auto_release);
    let makeup = (&params.makeup, "MAKEUP", makeup_hover.as_str(), !auto_makeup);
    let mix = (&params.mix, "MIX", "The compressed sound against the dry one, for parallel compression", true);
    let rows: Vec<Vec<(&FloatParam, &str, &str, bool)>> = if advanced {
        vec![
            vec![
                threshold,
                ratio,
                (&params.knee, "KNEE", "How gradually compression starts around the threshold. 0 dB is a hard knee", true),
                attack,
                release,
                makeup,
            ],
            vec![
                mix,
                (&params.link, "STEREO LINK", "At 100 % both channels get the same gain reduction, so the stereo image holds still. Lower lets each side compress on its own", true),
                (&params.lookahead, "LOOKAHEAD", "Delays the sound so the compressor can react before a peak arrives. Adds this much latency", true),
                (&params.sidechain_hpf_freq, "SC FILTER", "The sidechain high-pass filter's cutoff, so the bass doesn't pump the compressor. Turn on SC filter to use it", params.sidechain_hpf.value()),
            ],
        ]
    } else {
        vec![vec![threshold, ratio, attack, release, makeup, mix]]
    };
    let row_height = (rect.height() - 12.0) / rows.len() as f32;
    let cell = rect.width() / 6.0;
    for (r, row) in rows.into_iter().enumerate() {
        for (i, (param, label, hover, enabled)) in row.into_iter().enumerate() {
            let area = Rect::from_min_size(
                Pos2::new(rect.left() + cell * i as f32, rect.top() + 8.0 + row_height * r as f32),
                Vec2::new(cell, row_height),
            );
            knob(ui, setter, param, label, hover, enabled, area);
        }
    }
}

fn toggles(ui: &mut egui::Ui, setter: &ParamSetter, rect: Rect, params: &CompressorParams, shared: &Shared) {
    ui.painter().rect_filled(rect, 6.0, PANEL);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(12.0)));
    let ui = &mut child;
    ui.spacing_mut().item_spacing = Vec2::new(4.0, 7.0);

    let detection = params.detection.value();
    choice(
        ui,
        "Detection",
        "Peak reacts to every peak. RMS follows the average level, which is gentler on drums and smoother on a mix",
        [("PEAK", detection == DetectionParam::Peak), ("RMS", detection == DetectionParam::Rms)],
        |i| set(setter, &params.detection, if i == 0 { DetectionParam::Peak } else { DetectionParam::Rms }),
    );
    switch(ui, setter, &params.auto_release, "Auto release", "Recovers fast from short peaks and slowly from long stretches of compression, instead of the Release knob");
    switch(ui, setter, &params.auto_makeup, "Auto makeup", "Sets the makeup gain from the threshold and ratio, instead of the Makeup knob");
    let external = params.sidechain.value();
    let hover = if shared.sidechain_connected.load(Ordering::Relaxed) {
        "What drives the compressor: its own input, or the sidechain input your host routes to it"
    } else {
        "What drives the compressor: its own input, or the sidechain input. Route a track to the sidechain in your host"
    };
    choice(ui, "Sidechain", hover, [("INT", !external), ("EXT", external)], |i| set(setter, &params.sidechain, i == 1));
    switch(ui, setter, &params.sidechain_hpf, "SC filter", "A high-pass filter on the sidechain, so the bass doesn't drive the compressor");
    switch(ui, setter, &params.listen, "SC listen", "Hear the sidechain, after its filter, instead of the output");
}

/// The simple view's switches, and a warning when a control it hides is shaping the sound.
fn simple_toggles(ui: &mut egui::Ui, setter: &ParamSetter, rect: Rect, params: &CompressorParams) {
    ui.painter().rect_filled(rect, 6.0, PANEL);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(12.0)));
    let ui = &mut child;
    ui.spacing_mut().item_spacing = Vec2::new(4.0, 7.0);

    switch(ui, setter, &params.auto_release, "Auto release", "Recovers fast from short peaks and slowly from long stretches of compression, instead of the Release knob");
    switch(ui, setter, &params.auto_makeup, "Auto makeup", "Sets the makeup gain from the threshold and ratio, instead of the Makeup knob");
    let hidden = params.hidden_changes();
    if !hidden.is_empty() {
        let text = format!("Also set in Advanced: {}", hidden.join(", "));
        let label = egui::Label::new(RichText::new(text).size(11.0).color(REDUCTION)).truncate().sense(Sense::click());
        if ui.add(label).on_hover_text("These controls are hidden here but still shape the sound. Click to show them").clicked() {
            params.advanced_view.store(true, Ordering::Relaxed);
        }
    }
}

fn choice(ui: &mut egui::Ui, label: &str, hover: &str, options: [(&str, bool); 2], mut pick: impl FnMut(usize)) {
    ui.horizontal(|ui| {
        ui.add_sized([96.0, 22.0], egui::Label::new(RichText::new(label).color(TEXT))).on_hover_text(hover);
        for (i, (text, selected)) in options.into_iter().enumerate() {
            let response = ui.add_sized([80.0, 22.0], egui::Button::selectable(selected, text)).on_hover_text(hover);
            // "ON" alone says nothing to a screen reader, so name what it switches.
            response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, format!("{label}: {text}")));
            if response.clicked() && !selected {
                pick(i);
            }
        }
    });
}

fn switch(ui: &mut egui::Ui, setter: &ParamSetter, param: &BoolParam, label: &str, hover: &str) {
    let on = param.value();
    choice(ui, label, hover, [("ON", on), ("OFF", !on)], |i| set(setter, param, i == 0));
}

/// A knob with its name and value under it. Drag up and down to turn it (hold Shift for fine
/// steps), double-click to reset it.
fn knob(ui: &mut egui::Ui, setter: &ParamSetter, param: &FloatParam, label: &str, hover: &str, enabled: bool, area: Rect) {
    let size = 44.0;
    let knob_rect = Rect::from_center_size(Pos2::new(area.center().x, area.top() + size / 2.0), Vec2::splat(size));
    let id = ui.scope_id().with(label);
    let response = ui.interact(knob_rect, id, Sense::click_and_drag()).on_hover_text(hover);

    if response.double_clicked() {
        set(setter, param, param.default_plain_value());
    } else if response.drag_started() {
        setter.begin_set_parameter(param);
        let start = param.unmodulated_normalized_value();
        ui.data_mut(|d| d.insert_temp(id, start));
    } else if response.dragged() {
        // Accumulate the drag separately, since the parameter rounds to its step size.
        let fine = ui.input(|i| i.modifiers.shift);
        let delta = -response.drag_delta().y / if fine { 1000.0 } else { 200.0 };
        let normalized = ui.data_mut(|d| {
            let value = d.get_temp_mut_or(id, param.unmodulated_normalized_value());
            *value = (*value + delta).clamp(0.0, 1.0);
            *value
        });
        setter.set_parameter_normalized(param, normalized);
    }
    if response.drag_stopped() {
        setter.end_set_parameter(param);
    }
    response.widget_info(|| egui::WidgetInfo::slider(enabled, param.value() as f64, format!("{label}, {param}")));
    keyboard(ui, &response, setter, param, knob_rect);

    let painter = ui.painter();
    let centre = knob_rect.center();
    let radius = size / 2.0 - 3.0;
    let (start, sweep) = (0.75 * PI, 1.5 * PI);
    let arc = |from: f32, to: f32| -> Vec<Pos2> {
        (0..=32)
            .map(|i| centre + Vec2::angled(start + sweep * (from + (to - from) * i as f32 / 32.0)) * radius)
            .collect()
    };
    let value = param.unmodulated_normalized_value();
    // Knobs whose range has zero inside it, like Makeup, fill from zero.
    let zero = param.preview_normalized(0.0);
    let origin = if zero > 0.0 && zero < 1.0 && param.preview_plain(zero) == 0.0 { zero } else { 0.0 };
    let accent = if !enabled {
        DIM
    } else if value < origin {
        REDUCTION
    } else {
        ACCENT
    };
    painter.add(Shape::line(arc(0.0, 1.0), Stroke::new(4.0, GRID)));
    painter.add(Shape::line(arc(origin.min(value), origin.max(value)), Stroke::new(4.0, accent)));
    let hovered = response.hovered() || response.dragged();
    painter.circle_filled(centre, radius - 6.0, Color32::from_gray(if hovered { 70 } else { 55 }));
    let angle = start + sweep * value;
    painter.line_segment(
        [centre + Vec2::angled(angle) * (radius - 14.0), centre + Vec2::angled(angle) * (radius - 7.0)],
        Stroke::new(3.0, if enabled { Color32::WHITE } else { DIM }),
    );

    painter.text(
        Pos2::new(area.center().x, knob_rect.bottom() + 5.0),
        Align2::CENTER_TOP,
        label,
        FontId::proportional(12.0),
        if enabled { Color32::from_gray(225) } else { DIM },
    );
    painter.text(
        Pos2::new(area.center().x, knob_rect.bottom() + 21.0),
        Align2::CENTER_TOP,
        param.to_string(),
        FontId::proportional(12.0),
        if enabled { LABEL } else { DIM },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accessibility::{contrast, delta_e, simulate, smallest_grey_for};

    fn rgb(c: Color32) -> [u8; 3] {
        [c.r(), c.g(), c.b()]
    }

    #[test]
    fn text_colours_pass_aa_on_every_panel() {
        let panels = [BACKGROUND, PANEL, GRAPH].map(rgb);
        for (name, colour) in [("LABEL", LABEL), ("TEXT", TEXT), ("DIM", DIM), ("ACCENT", ACCENT), ("REDUCTION", REDUCTION)] {
            for panel in panels {
                let ratio = contrast(rgb(colour), panel);
                assert!(ratio >= 4.5, "{name} on {panel:?}: {ratio:.2}");
            }
        }
        // DIM stays as quiet as it can while still passing.
        assert_eq!(smallest_grey_for(4.5, &panels), Some(DIM.r()));
    }

    /// The pairs that mean different things: the dot above or below the threshold, and a knob
    /// filled up or down from zero.
    #[test]
    fn colours_that_mean_different_things_differ_for_colour_blind_eyes() {
        for (a, b) in [(LEVEL, REDUCTION), (ACCENT, REDUCTION)] {
            for kind in ["protan", "deutan", "tritan"] {
                let d = delta_e(simulate(rgb(a), kind), simulate(rgb(b), kind));
                assert!(d > 15.0, "{kind}: {d:.1}");
            }
        }
    }
}
