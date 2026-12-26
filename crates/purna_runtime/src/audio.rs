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
        let file = File::open(root.join(file)).map_err(|e| e.to_string())?;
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

impl Audio {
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

        let mut seen = Vec::new();
        let mut stack = vec![m.root()];
        while let Some(id) = stack.pop() {
            stack.extend_from_slice(m.children(id));
            if m.class(id) != Some(C::Sound) {
                continue;
            }
            seen.push(id);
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
                    let Some((_, handle)) = self.output.get_or_init(|| {
                        OutputStream::try_default()
                            .map_err(|e| eprintln!("No audio output: {e}"))
                            .ok()
                    }) else {
                        return;
                    };
                    let controls = effects::Controls::default();
                    controls.sync(m, id);
                    let sink = open(handle, path, looped, root, assets, controls.clone())
                        .map_err(|e| eprintln!("Sound '{path}': {e}"))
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
                let gain = voice.controls.sync(m, id);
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
