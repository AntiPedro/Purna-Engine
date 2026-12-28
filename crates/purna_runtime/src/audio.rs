//! Sound output of the player: mirrors every `Sound` in the place onto the audio device.
//! The simulation owns `Playing`, `TimePosition` and looping rules; this only follows them.
use purna_core::{gui, ClassName as C, DataModel, InstanceId, Value};
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use std::{collections::HashMap, fs::File, path::Path};

/// Largest sound file the player loads.
const MAX_FILE: u64 = 32 << 20;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Keep,
    Start,
    Pause,
    Stop,
}

/// What to do with a voice; `last` is the `TimePosition` it was last seen at.
fn action(last: Option<f32>, playing: bool, position: f32) -> Action {
    match (last, playing) {
        (None, true) => Action::Start,
        // The position went back: the sound was stopped and played again.
        (Some(before), true) if position + 0.05 < before => Action::Start,
        (Some(_), true) => Action::Keep,
        (Some(_), false) if position > 0. => Action::Pause,
        (Some(_), false) => Action::Stop,
        (None, false) => Action::Keep,
    }
}

mod effects;
struct Voice {
    controls: effects::Controls,
    /// `None` when the file cannot be played; kept so it is reported once.
    sink: Option<Sink>,
    position: f32,
}

pub type Assets = &'static [(&'static str, &'static [u8])];
#[derive(Default)]
pub struct Audio {
    output: std::cell::OnceCell<Option<(OutputStream, OutputStreamHandle)>>,
    voices: HashMap<InstanceId, Voice>,
    emitters: Emitters,
    warnings: Vec<String>,
    listener: Option<[f32; 3]>,
}

#[derive(Default)]
struct Emitters {
    tree: u64,
    ids: Vec<InstanceId>,
}

impl Emitters {
    fn update(&mut self, m: &DataModel) {
        if self.tree != m.tree_revision() && !m.only_part_appends_since(self.tree) {
            self.ids.clear();
            let mut stack = vec![m.root()];
            while let Some(id) = stack.pop() {
                match m.class(id) {
                    Some(C::ServerStorage | C::ReplicatedStorage) => continue,
                    Some(C::Sound) => self.ids.push(id),
                    _ => {}
                }
                stack.extend_from_slice(m.children(id));
            }
        }
        self.tree = m.tree_revision();
    }
}
#[test]
fn sound_membership_follows_hierarchy() {
    let mut d = DataModel::new();
    let ws = d.service(C::Workspace);
    let part = d.create(C::Part, ws).unwrap();
    let id = d.create(C::Sound, part).unwrap();
    let mut emitters = Emitters::default();
    emitters.update(&d);
    assert!(emitters.ids.contains(&id));
    d.create(C::Part, ws).unwrap();
    emitters.update(&d);
    assert!(emitters.ids.contains(&id));
    d.destroy(part).unwrap();
    emitters.update(&d);
    assert!(!emitters.ids.contains(&id));
}

fn open(
    handle: &OutputStreamHandle,
    path: &str,
    looped: bool,
    root: &Path,
    assets: Assets,
    controls: effects::Controls,
) -> Result<Sink, String> {
    let file = Path::new(path);
    // Only files inside the game folder.
    if !file
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_)))
    {
        return Err("SoundId must be a path inside the game folder".into());
    }
    let data = if let Some((_, bytes)) = assets.iter().find(|(name, _)| *name == path) {
        bytes.to_vec()
    } else {
        let root = if root.as_os_str().is_empty() {
            Path::new(".")
        } else {
            root
        };
        let resolved = root.join(file).canonicalize().map_err(|e| e.to_string())?;
        if !resolved.starts_with(root.canonicalize().map_err(|e| e.to_string())?) {
            return Err("SoundId leaves the project directory".into());
        }
        let file = File::open(resolved).map_err(|e| e.to_string())?;
        use std::io::Read;
        let mut data = Vec::new();
        file.take(MAX_FILE + 1)
            .read_to_end(&mut data)
            .map_err(|e| e.to_string())?;
        if data.len() as u64 > MAX_FILE {
            return Err("sound file is too large".into());
        }
        data
    };
    let source = Decoder::new(std::io::Cursor::new(data)).map_err(|e| e.to_string())?;
    let sink = Sink::try_new(handle).map_err(|e| e.to_string())?;
    let source = source.convert_samples::<f32>();
    if looped {
        sink.append(effects::Rack::new(source.repeat_infinite(), controls));
    } else {
        sink.append(effects::Rack::new(source, controls));
    }
    Ok(sink)
}

fn distance_gain(m: &DataModel, id: InstanceId, listener: Option<[f32; 3]>) -> f32 {
    let Some(eye) = listener else { return 1. };
    if !m
        .parent(id)
        .and_then(|p| m.class(p))
        .is_some_and(|c| c.is_base_part() || c == C::Attachment)
    {
        return 1.;
    }
    let Some(origin) = crate::particle_origin(m, id) else {
        return 1.;
    };
    let distance = origin
        .into_iter()
        .zip(eye)
        .map(|(a, b)| (a - b).powi(2))
        .sum::<f32>()
        .sqrt();
    let min = gui::number(m, id, "RollOffMinDistance", 10.).max(0.001);
    let max = gui::number(m, id, "RollOffMaxDistance", 10000.).max(min + 0.001);
    if distance <= min {
        return 1.;
    }
    if distance >= max {
        return 0.;
    }
    let linear = (max - distance) / (max - min);
    match gui::choice(m, id, "RollOffMode", 0) {
        1 => linear,
        2 => linear * linear,
        3 => (min / distance).min(linear * linear),
        _ => min / distance,
    }
}
impl Audio {
    pub fn take_warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.warnings)
    }
    pub fn set_listener(&mut self, eye: [f32; 3]) {
        self.listener = Some(eye);
    }
    pub fn sync(&mut self, m: &DataModel) {
        self.sync_in(m, Path::new("."), &[], false)
    }
    pub fn sync_in(&mut self, m: &DataModel, root: &Path, assets: Assets, paused: bool) {
        if paused {
            for sink in self.voices.values().filter_map(|v| v.sink.as_ref()) {
                sink.pause();
            }
            return;
        }

        let mut seen = std::collections::HashSet::new();
        self.emitters.update(m);
        for &id in &self.emitters.ids {
            seen.insert(id);
            let playing = gui::flag(m, id, "Playing", false);
            let position = gui::number(m, id, "TimePosition", 0.);
            let last = self.voices.get(&id).map(|v| v.position);
            match action(last, playing, position) {
                Action::Start => {
                    let Some(Value::Text(path)) = m.property(id, "SoundId") else {
                        continue;
                    };
                    let looped = gui::flag(m, id, "Looped", false);
                    if path.is_empty() {
                        continue;
                    }
                    let controls = effects::Controls::default();
                    controls.sync(m, id);
                    let embedded = assets.iter().any(|(name, _)| *name == path);
                    let sink = if !embedded && !root.join(path).is_file() {
                        Err("file not found in the project folder".to_string())
                    } else if let Some((_, handle)) =
                        self.output.get_or_init(|| OutputStream::try_default().ok())
                    {
                        open(handle, path, looped, root, assets, controls.clone())
                    } else {
                        Err("no audio output device".to_string())
                    }
                    .map_err(|e| {
                        let message = format!("Sound '{path}': {e}");
                        eprintln!("{message}");
                        if self.warnings.len() < 128 {
                            self.warnings.push(message);
                        }
                    })
                    .ok();
                    self.voices.insert(
                        id,
                        Voice {
                            sink,
                            position,
                            controls,
                        },
                    );
                }
                Action::Stop => {
                    self.voices.remove(&id);
                }
                Action::Pause => {
                    if let Some(sink) = self.voices.get(&id).and_then(|v| v.sink.as_ref()) {
                        sink.pause();
                    }
                }
                Action::Keep => {}
            }
            if let Some(voice) = self.voices.get_mut(&id) {
                voice.position = position;
                let gain = voice.controls.sync(m, id) * distance_gain(m, id, self.listener);
                if let Some(sink) = &voice.sink {
                    sink.set_volume((gain * gui::number(m, id, "Volume", 0.5)).clamp(0., 10.));
                    sink.set_speed(gui::number(m, id, "PlaybackSpeed", 1.).clamp(0.01, 20.));
                    if playing {
                        sink.play();
                    }
                }
            }
        }
        // Destroyed sounds fall silent.
        self.voices.retain(|id, _| seen.contains(id));
    }
}

#[test]
fn voices_follow_the_simulation() {
    assert_eq!(action(None, false, 0.), Action::Keep);
    assert_eq!(action(None, true, 0.), Action::Start);
    assert_eq!(action(Some(0.), true, 0.1), Action::Keep);
    assert_eq!(action(Some(1.), true, 0.), Action::Start);
    assert_eq!(action(Some(1.), false, 1.), Action::Pause);
    assert_eq!(action(Some(1.), false, 0.), Action::Stop);
}

#[test]
fn silent_scene_never_opens_native_audio() {
    let mut audio = Audio::default();
    let mut d = DataModel::new();
    d.create(C::Sound, d.service(C::SoundService)).unwrap();
    audio.sync(&d);
    assert!(audio.output.get().is_none());
}

#[test]
fn distance_gain_is_local_to_attached_sounds() {
    let mut m = DataModel::new();
    let part = m.create(C::Part, m.service(C::Workspace)).unwrap();
    m.set_property(part, "Position", Value::Vector3([0.; 3]))
        .unwrap();
    let sound = m.create(C::Sound, part).unwrap();
    m.set_property(sound, "RollOffMinDistance", Value::Number(2.))
        .unwrap();
    m.set_property(sound, "RollOffMaxDistance", Value::Number(10.))
        .unwrap();
    for (mode, want) in [(0, 1. / 3.), (1, 0.5), (2, 0.25), (3, 0.25)] {
        m.set_property(sound, "RollOffMode", Value::Enum(mode))
            .unwrap();
        assert_eq!(distance_gain(&m, sound, Some([0.; 3])), 1.);
        assert!((distance_gain(&m, sound, Some([6., 0., 0.])) - want).abs() < 0.001);
        assert_eq!(distance_gain(&m, sound, Some([10., 0., 0.])), 0.);
    }
    m.reparent(sound, m.service(C::SoundService)).unwrap();
    assert_eq!(distance_gain(&m, sound, Some([100.; 3])), 1.);
}

#[test]
fn missing_audio_warns_once_without_opening_device() {
    let mut m = DataModel::new();
    let sound = m.create(C::Sound, m.service(C::Workspace)).unwrap();
    m.set_property(sound, "SoundId", Value::Text("absent-42.ogg".into()))
        .unwrap();
    m.set_property(sound, "Playing", Value::Bool(true)).unwrap();
    let mut audio = Audio::default();
    audio.sync(&m);
    audio.sync(&m);
    let warnings = audio.take_warnings();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("absent-42.ogg"));
    assert!(audio.output.get().is_none());
}
