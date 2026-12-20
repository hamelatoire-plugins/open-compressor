//! Host compatibility checks: the plugin driven the way a host drives it (ADRs 0017 and 0018).

use super::*;
use nice_plug::context::process::SendEventError;
use std::cell::Cell;

const BLOCKS: [usize; 8] = [1, 7, 64, 100, 441, 480, 512, 4096];

/// Records what the plugin asks of the host.
struct Host {
    transport: Transport,
    latency: Cell<u32>,
    latency_calls: Cell<usize>,
    restarts: Cell<usize>,
}

impl Host {
    fn new(sample_rate: f32) -> Self {
        Self { transport: Transport::new(sample_rate), latency: Cell::new(0), latency_calls: Cell::new(0), restarts: Cell::new(0) }
    }

    fn set_latency(&self, samples: u32) {
        self.latency.set(samples);
        self.latency_calls.set(self.latency_calls.get() + 1);
    }
}

impl ActivateContext<OpenCompressor> for Host {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Clap
    }
    fn execute(&self, _: ()) {}
    fn set_latency_samples(&self, samples: u32) {
        self.set_latency(samples);
    }
    fn set_current_voice_capacity(&self, _: u32) {}
}

impl ProcessContext<OpenCompressor> for Host {
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Clap
    }
    fn execute_background(&self, _: ()) {}
    fn execute_gui(&self, _: ()) {}
    fn transport(&self) -> &Transport {
        &self.transport
    }
    fn next_event(&mut self) -> Option<PluginNoteEvent<OpenCompressor>> {
        None
    }
    fn try_send_event(&mut self, _: PluginNoteEvent<OpenCompressor>) -> Result<(), (PluginNoteEvent<OpenCompressor>, SendEventError)> {
        Ok(())
    }
    fn set_latency_samples(&self, samples: u32) {
        self.set_latency(samples);
    }
    fn request_restart(&self) {
        self.restarts.set(self.restarts.get() + 1);
    }
    fn set_current_voice_capacity(&self, _: u32) {}
}

fn set_plain<P: Param>(param: &P, value: P::Plain) {
    // SAFETY: the parameter outlives the call, and nothing else reads it meanwhile.
    unsafe { param.as_ptr()._internal_set_normalized_value(param.preview_normalized(value)) };
}

fn activate(plugin: &mut OpenCompressor, host: &mut Host, sample_rate: f32) {
    let p = &plugin.params;
    for smoothed in [&p.threshold, &p.makeup, &p.mix, &p.link] {
        smoothed.smoothed.reset(smoothed.value());
    }
    let config = BufferConfig { sample_rate, min_buffer_size: None, max_buffer_size: 4096, process_mode: ProcessMode::Realtime };
    assert!(plugin.activate(&OpenCompressor::AUDIO_IO_LAYOUTS[0], &config, host));
}

/// Runs the two channels through `process` in blocks of `block` samples.
fn process(plugin: &mut OpenCompressor, host: &mut Host, audio: &mut [Vec<f32>; 2], block: usize) {
    let [left, right] = audio;
    for (l, r) in left.chunks_mut(block).zip(right.chunks_mut(block)) {
        let mut buffer = Buffer::default();
        // SAFETY: both slices have the length given.
        unsafe { buffer.set_slices(l.len(), |slices| *slices = vec![l, r]) };
        let mut aux = AuxiliaryBuffers { inputs: &mut [], outputs: &mut [] };
        plugin.process(&mut buffer, &mut aux, host);
    }
}

/// Bursts and quiet stretches, so the compressor attacks and releases.
fn signal(frames: usize) -> [Vec<f32>; 2] {
    let left: Vec<f32> = (0..frames).map(|i| if (i / 3_000) % 2 == 0 { 0.9 } else { 0.05 } * (i as f32 * 0.037).sin()).collect();
    let right = left.iter().map(|x| -0.6 * x).collect();
    [left, right]
}

fn busy_plugin() -> OpenCompressor {
    let plugin = OpenCompressor::default();
    let p = &plugin.params;
    set_plain(&p.threshold, -30.0);
    set_plain(&p.auto_release, true);
    set_plain(&p.detection, DetectionParam::Rms);
    set_plain(&p.mix, 0.7);
    set_plain(&p.sidechain_hpf, true);
    set_plain(&p.lookahead, 3.0);
    plugin
}

#[test]
fn the_host_block_size_does_not_change_the_output() {
    for sample_rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        let run = |block: usize| {
            let mut plugin = busy_plugin();
            let mut host = Host::new(sample_rate);
            activate(&mut plugin, &mut host, sample_rate);
            let mut audio = signal(24_000);
            process(&mut plugin, &mut host, &mut audio, block);
            audio
        };
        let whole = run(24_000);
        assert!(whole[0].iter().all(|x| x.is_finite()));
        for block in BLOCKS {
            assert_eq!(run(block), whole, "{sample_rate} Hz, blocks of {block}");
        }
    }
}

#[test]
fn latency_is_only_reported_from_activate() {
    let rate = 48_000.0;
    let mut plugin = OpenCompressor::default();
    let mut host = Host::new(rate);
    activate(&mut plugin, &mut host, rate);
    assert_eq!((host.latency.get(), host.latency_calls.get()), (0, 1));

    // Moving the knob changes nothing until the host restarts the plugin, which it is asked to
    // do once, after the knob has held still.
    set_plain(&plugin.params.lookahead, 5.0);
    let mut audio = signal(12_000);
    process(&mut plugin, &mut host, &mut audio, 512);
    assert_eq!(host.restarts.get(), 0, "asked before the knob settled");
    assert!(plugin.shared.lookahead_pending.load(Ordering::Relaxed));
    // The audio is the same as with no lookahead at all.
    let mut untouched = signal(12_000);
    let mut fresh = OpenCompressor::default();
    activate(&mut fresh, &mut Host::new(rate), rate);
    process(&mut fresh, &mut Host::new(rate), &mut untouched, 512);
    assert_eq!(audio, untouched);
    process(&mut plugin, &mut host, &mut signal(48_000), 512);
    assert_eq!(host.restarts.get(), 1);
    assert_eq!(host.latency_calls.get(), 1, "latency reported outside activate");

    activate(&mut plugin, &mut host, rate);
    assert_eq!(host.latency.get(), 240);
    process(&mut plugin, &mut host, &mut signal(48_000), 512);
    assert_eq!(host.restarts.get(), 1);
    assert!(!plugin.shared.lookahead_pending.load(Ordering::Relaxed));
}

#[test]
fn a_knob_put_back_needs_no_restart() {
    let rate = 48_000.0;
    let mut plugin = OpenCompressor::default();
    let mut host = Host::new(rate);
    activate(&mut plugin, &mut host, rate);
    set_plain(&plugin.params.lookahead, 5.0);
    process(&mut plugin, &mut host, &mut signal(4_800), 512);
    set_plain(&plugin.params.lookahead, 0.0);
    process(&mut plugin, &mut host, &mut signal(48_000), 512);
    assert_eq!(host.restarts.get(), 0);
}
