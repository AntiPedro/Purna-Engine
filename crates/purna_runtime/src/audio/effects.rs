//! Ordered per-voice inserts. Only parameter snapshots cross the audio thread boundary.
use super::*;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
enum Effect {
    Gain(f32),
    Drive(f32),
    Equalizer(f32, f32, f32),
    Filter(f32, bool),
    Tremolo(f32, f32, f32),
    Dynamics(f32, f32, f32, f32, f32),
    Delay {
        seconds: f32,
        feedback: f32,
        dry: f32,
        wet: f32,
        depth: f32,
        rate: f32,
    },
    Room(f32, f32, f32),
}
fn db(x: f32) -> f32 {
    10f32.powf(x.clamp(-80., 24.) / 20.)
}
impl Effect {
    fn read(m: &DataModel, id: InstanceId) -> Option<Self> {
        use Effect::*;
        let n = |k: &str| gui::number(m, id, k, 0.).clamp(-1e6, 1e6);
        let kind = m.class(id)?;
        if !gui::flag(m, id, "Enabled", true) || gui::flag(m, id, "Bypass", false) {
            return None;
        }
        Some(match kind {
            C::AudioFader => Gain(n("Volume").clamp(0., 10.)),
            C::DistortionSoundEffect | C::AudioDistortion => Drive(n("Level").clamp(0., 1.) * 24.),
            C::EqualizerSoundEffect | C::AudioEqualizer => {
                Equalizer(db(n("LowGain")), db(n("MidGain")), db(n("HighGain")))
            }
            C::AudioFilter => Filter(
                n("Frequency").clamp(20., 20000.),
                gui::choice(m, id, "FilterType", 0) == 1,
            ),
            C::TremoloSoundEffect | C::AudioTremolo => Tremolo(
                n("Frequency").clamp(0., 40.),
                n("Depth").clamp(0., 1.),
                n("Duty").clamp(0.01, 0.99),
            ),
            C::AudioLimiter => Dynamics(db(n("MaxLevel")), 1., 0., n("Release"), 1.),
            C::CompressorSoundEffect | C::AudioCompressor => Dynamics(
                db(n("Threshold")),
                1. - 1. / n("Ratio").clamp(1., 100.),
                n("Attack"),
                n("Release"),
                db(n("GainMakeup") + n("MakeupGain")),
            ),
            C::EchoSoundEffect | C::AudioEcho => Delay {
                seconds: (n("Delay") + n("DelayTime")).clamp(0.001, 2.),
                feedback: n("Feedback").clamp(0., 0.97),
                dry: db(n("DryLevel")),
                wet: db(n("WetLevel")),
                depth: 0.,
                rate: 0.,
            },
            C::ChorusSoundEffect | C::AudioChorus | C::FlangeSoundEffect | C::AudioFlanger => {
                let chorus = matches!(kind, C::ChorusSoundEffect | C::AudioChorus);
                let mix = n("Mix").clamp(0., 1.);
                Delay {
                    seconds: if chorus { 0.024 } else { 0.004 },
                    feedback: if chorus { 0. } else { 0.45 },
                    dry: 1. - mix,
                    wet: mix,
                    depth: n("Depth").clamp(0., 1.) * 0.8,
                    rate: n("Rate").clamp(0., 20.),
                }
            }
            C::ReverbSoundEffect | C::AudioReverb => Room(
                n("DecayTime").clamp(0.1, 10.),
                db(n("DryLevel")),
                db(n("WetLevel")),
            ),
            _ => return None,
        })
    }
}
type Chain = Vec<(InstanceId, Effect)>;
#[derive(Default, Clone)]
pub(super) struct Controls(Arc<Mutex<Chain>>);
impl Controls {
    pub(super) fn sync(&self, m: &DataModel, id: InstanceId) -> f32 {
        let mut chain = Chain::new();
        let mut gain = 1.;
        let group = match m.property(id, "SoundGroup") {
            Some(Value::Text(path)) if !path.is_empty() => m.resolve_path(path),
            _ => m.parent(id),
        };
        let mut current = Some(id);
        while let Some(node) = current {
            if node != id {
                if m.class(node) != Some(C::SoundGroup) {
                    break;
                }
                gain *= gui::number(m, node, "Volume", 1.).clamp(0., 10.);
            }
            let start = chain.len();
            for &child in m.children(node) {
                if chain.len() >= 32 {
                    break;
                }
                if let Some(effect) = Effect::read(m, child) {
                    chain.push((child, effect));
                }
            }
            chain[start..].sort_by(|a, b| {
                gui::number(m, a.0, "Priority", 0.).total_cmp(&gui::number(m, b.0, "Priority", 0.))
            });
            current = if node == id {
                group.filter(|g| *g != id)
            } else {
                m.parent(node)
            };
        }
        if let Ok(mut target) = self.0.lock() {
            if *target != chain {
                *target = chain;
            }
        }
        gain.min(10.)
    }
}
#[derive(Default)]
struct DelayLine {
    samples: Vec<f32>,
    cursor: usize,
}
impl DelayLine {
    fn tick(&mut self, input: f32, length: usize, delay: f32, feedback: f32) -> f32 {
        let len = length.clamp(2, 192000);
        if self.samples.len() != len {
            self.samples.resize(len, 0.);
            self.cursor %= len;
        }
        let read = (self.cursor as f32 - delay.clamp(1., len as f32)).rem_euclid(len as f32);
        let i = read as usize % len;
        let wet = self.samples[i] + (self.samples[(i + 1) % len] - self.samples[i]) * read.fract();
        self.samples[self.cursor] = (input + feedback * wet).clamp(-16., 16.);
        self.cursor = (self.cursor + 1) % len;
        wet
    }
}
#[derive(Default)]
struct Channel {
    low: f32,
    mid: f32,
    phase: f32,
    envelope: f32,
    lines: [DelayLine; 3],
}
impl Channel {
    fn process(&mut self, x: f32, fx: Effect, sr: f32) -> f32 {
        use Effect::*;
        let pole = |hz: f32| 1. - (-std::f32::consts::TAU * hz / sr).exp();
        match fx {
            Gain(g) => x * g,
            Drive(g) => x * (1. + g) / (1. + g * x.abs()),
            Filter(hz, high) => {
                self.low += pole(hz) * (x - self.low);
                if high {
                    x - self.low
                } else {
                    self.low
                }
            }
            Equalizer(l, m, h) => {
                self.low += pole(250.) * (x - self.low);
                self.mid += pole(4000.) * (x - self.mid);
                l * self.low + m * (self.mid - self.low) + h * (x - self.mid)
            }
            Tremolo(rate, depth, duty) => {
                self.phase = (self.phase + rate / sr).fract();
                let wave = if self.phase < duty {
                    self.phase / duty
                } else {
                    (1. - self.phase) / (1. - duty)
                };
                x * (1. - depth * wave)
            }
            Dynamics(threshold, slope, attack, release, gain) => {
                let time = if x.abs() > self.envelope {
                    attack
                } else {
                    release
                };
                let blend = if time <= 0. {
                    1.
                } else {
                    1. - (-1. / (sr * time)).exp()
                };
                self.envelope += (x.abs() - self.envelope) * blend;
                x * gain * (threshold / self.envelope.max(threshold)).powf(slope)
            }
            Delay {
                seconds,
                feedback,
                dry,
                wet,
                depth,
                rate,
            } => {
                self.phase = (self.phase + rate / sr).fract();
                let delay =
                    seconds * sr * (1. + depth * (self.phase * std::f32::consts::TAU).sin());
                let out = self.lines[0].tick(
                    x,
                    (seconds * sr * (1. + depth)).ceil() as usize + 1,
                    delay,
                    feedback,
                );
                dry * x + wet * out
            }
            Room(decay, dry, wet) => {
                let mut sum = 0.;
                for (line, seconds) in self.lines.iter_mut().zip([0.0297, 0.0371, 0.0437]) {
                    let delay = sr * seconds;
                    sum += line.tick(
                        x,
                        delay.ceil() as usize + 1,
                        delay,
                        0.001f32.powf(seconds / decay),
                    );
                }
                dry * x + wet * sum / 3.
            }
        }
    }
}
pub(super) struct Rack<S> {
    source: S,
    controls: Controls,
    params: Chain,
    states: Vec<Vec<Channel>>,
    index: usize,
}
impl<S> Rack<S> {
    pub(super) fn new(source: S, controls: Controls) -> Self {
        Self {
            source,
            controls,
            params: vec![],
            states: vec![],
            index: 0,
        }
    }
}
impl<S: Source<Item = f32>> Iterator for Rack<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let mut x = self.source.next()?;
        let channels = self.channels() as usize;
        if self.index == 0 {
            if let Ok(chain) = self.controls.0.try_lock() {
                if *chain != self.params {
                    if !chain
                        .iter()
                        .map(|v| v.0)
                        .eq(self.params.iter().map(|v| v.0))
                    {
                        self.states.clear();
                        self.states.resize_with(chain.len(), Vec::new);
                    }
                    self.params.clone_from(&chain);
                }
            }
        }
        let channel = self.index % channels;
        self.index = (self.index + 1) % (channels * 128);
        let rate = self.sample_rate() as f32;
        for ((_, effect), state) in self.params.iter().zip(&mut self.states) {
            if state.len() != channels {
                state.resize_with(channels, Channel::default);
            }
            x = state[channel].process(x, *effect, rate).clamp(-16., 16.);
        }
        Some(x)
    }
}
impl<S: Source<Item = f32>> Source for Rack<S> {
    fn current_frame_len(&self) -> Option<usize> {
        self.source.current_frame_len()
    }
    fn channels(&self) -> u16 {
        self.source.channels()
    }
    fn sample_rate(&self) -> u32 {
        self.source.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.source.total_duration()
    }
}

#[test]
fn every_insert_changes_a_signal_and_can_be_bypassed() {
    let mut m = DataModel::new();
    let sound = m.create(C::Sound, m.service(C::Workspace)).unwrap();
    let controls = Controls::default();
    let mut count = 0;
    for &kind in C::INSERTABLE.iter().filter(|k| k.is_sound_effect()) {
        count += 1;
        let id = m.create(kind, sound).unwrap();
        for (key, value) in [("Volume", 0.2), ("HighGain", -10.), ("MaxLevel", -12.)] {
            if m.property(id, key).is_some() {
                m.set_property(id, key, Value::Number(value)).unwrap();
            }
        }
        let fx = Effect::read(&m, id).unwrap();
        let mut state = Channel::default();
        let mut changed = false;
        for i in 0..20000 {
            let input = if i % 7 == 0 { 0.99 } else { -0.6 };
            let output = state.process(input, fx, 44100.);
            assert!(output.is_finite());
            changed |= (input - output).abs() > 0.0001;
        }
        assert!(changed, "{kind:?}");
        let audio = kind.name().starts_with("Audio");
        m.set_property(
            id,
            if audio { "Bypass" } else { "Enabled" },
            Value::Bool(audio),
        )
        .unwrap();
        controls.sync(&m, sound);
        assert!(controls.0.lock().unwrap().is_empty());
        m.destroy(id).unwrap();
    }
    assert_eq!(count, 19);
}
#[test]
fn echo_preserves_stereo_separation_and_delay() {
    let mut m = DataModel::new();
    let group = m.create(C::SoundGroup, m.service(C::SoundService)).unwrap();
    let sound = m.create(C::Sound, group).unwrap();
    let echo = m.create(C::AudioEcho, group).unwrap();
    m.set_property(echo, "DelayTime", Value::Number(0.01))
        .unwrap();
    m.set_property(group, "Volume", Value::Number(0.5)).unwrap();
    let controls = Controls::default();
    assert_eq!(controls.sync(&m, sound), 0.5);
    let mut signal = vec![0.; 100];
    signal[0] = 1.;
    let samples = rodio::buffer::SamplesBuffer::new(2, 1000, signal);
    let out: Vec<_> = Rack::new(samples, controls).collect();
    assert!(out[20] > 0.49 && out[40] > 0.19);
    assert!(out.iter().skip(1).step_by(2).all(|s| *s == 0.));
}
