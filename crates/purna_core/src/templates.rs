// Adapted from yuxbie/engine (Sentez Engine), owner's permission
use crate::{ClassName as C, CoreError, DataModel, Value};
#[derive(Clone, Copy, Debug)]
pub enum Template {
    Baseplate,
    Classic,
    Flat,
    Empty,
}
pub const ALL: [(&str, Template); 4] = [
    ("Baseplate", Template::Baseplate),
    ("Classic Baseplate", Template::Classic),
    ("Flat Terrain", Template::Flat),
    ("Empty", Template::Empty),
];
impl Template {
    pub fn instantiate(self) -> Result<DataModel, CoreError> {
        let mut m = DataModel::new();
        let ws = m.service(C::Workspace);
        let light = m.service(C::Lighting);
        if matches!(self, Self::Baseplate) {
            m.set_property(light, "Brightness", Value::Number(3.))?;
            m.set_property(light, "Ambient", Value::Color3([70. / 255.; 3]))?;
        }
        if matches!(self, Self::Classic) {
            m.set_property(light, "Ambient", Value::Color3([138. / 255.; 3]))?;
        }
        for id in m.children(ws).to_vec() {
            match (self, m.class(id)) {
                (Self::Empty, _)
                | (Self::Flat, Some(C::Part | C::SpawnLocation))
                | (Self::Classic, Some(C::SpawnLocation)) => m.destroy(id)?,
                (Self::Baseplate, Some(C::SpawnLocation)) => {
                    m.set_property(id, "Size", Value::Vector3([12., 1., 12.]))?;
                    m.set_property(id, "Position", Value::Vector3([0., 0.5, 0.]))?;
                }
                (Self::Baseplate, Some(C::Part)) => {
                    m.set_property(id, "Size", Value::Vector3([2048., 16., 2048.]))?;
                    m.set_property(id, "Position", Value::Vector3([0., -8., 0.]))?;
                    m.set_property(id, "Color", Value::Color3([91. / 255.; 3]))?;
                }
                (Self::Classic, Some(C::Part)) => m.set_property(
                    id,
                    "Color",
                    Value::Color3([99., 95., 98.].map(|x| x / 255.)),
                )?,
                _ => (),
            }
        }
        Ok(m)
    }
}
/// Ready-to-play starting points offered by the editor's File > New menu.
pub const STARTERS: [&str; 6] = [
    "Empty World",
    "Obby",
    "Coin Run",
    "Motion Run",
    "Patrol Lab",
    "Pixel Orchard 2D",
];

/// A starter project and the files (sounds) that belong next to it.
pub struct Starter {
    pub model: DataModel,
    pub files: &'static [(&'static str, &'static [u8])],
}

const COIN_RUN_FILES: &[(&str, &[u8])] = &[
    (
        "coin.wav",
        include_bytes!("../../../examples/coin_run/coin.wav"),
    ),
    (
        "hurt.wav",
        include_bytes!("../../../examples/coin_run/hurt.wav"),
    ),
    (
        "win.wav",
        include_bytes!("../../../examples/coin_run/win.wav"),
    ),
];

pub fn starter(index: usize) -> Result<Starter, CoreError> {
    let (model, files): (_, &'static [(&str, &[u8])]) = match index {
        1 => (obby(false)?, &[]),
        3 => (obby(true)?, &[]),
        4 => (patrol()?, &[]),
        5 => (
            crate::games::from_cpp_sources(&[(
                "Orchard.client.cpp",
                include_str!("../../../examples/pixel_orchard/Orchard.client.cpp"),
            )])?,
            &[
                (
                    "orchard.png",
                    include_bytes!("../../../examples/pixel_orchard/orchard.png"),
                ),
                (
                    "orchard.csv",
                    include_bytes!("../../../examples/pixel_orchard/orchard.csv"),
                ),
                (
                    "coin.wav",
                    include_bytes!("../../../examples/coin_run/coin.wav"),
                ),
            ],
        ),
        2 => (
            crate::games::from_cpp_sources(&[
                (
                    "game.server.cpp",
                    include_str!("../../../examples/coin_run/game.server.cpp"),
                ),
                (
                    "hud.client.cpp",
                    include_str!("../../../examples/coin_run/hud.client.cpp"),
                ),
            ])?,
            COIN_RUN_FILES,
        ),
        _ => (Template::Baseplate.instantiate()?, &[]),
    };
    Ok(Starter { model, files })
}

fn patrol() -> Result<DataModel, CoreError> {
    let mut m = Template::Baseplate.instantiate()?;
    let ws = m.service(C::Workspace);
    let guard = m.create(C::Model, ws)?;
    m.set_name(guard, "Guard")?;
    let h = m.create(C::Humanoid, guard)?;
    m.set_property(h, "WalkSpeed", Value::Number(10.))?;
    for (parent, name, pos, size, color, solid) in [
        (
            guard,
            "HumanoidRootPart",
            [-10., 2.05, -14.],
            [1.5, 4., 1.5],
            [0.12, 0.32, 0.76],
            true,
        ),
        (
            guard,
            "Head",
            [-10., 4.7, -14.],
            [1.4; 3],
            [1., 0.68, 0.25],
            false,
        ),
        (
            ws,
            "West",
            [-10., 0.1, -14.],
            [4., 0.2, 4.],
            [0.1, 0.8, 0.6],
            false,
        ),
        (
            ws,
            "East",
            [10., 0.1, -14.],
            [4., 0.2, 4.],
            [1., 0.45, 0.1],
            false,
        ),
        (
            ws,
            "Barrier",
            [0., 3., -14.],
            [4., 6., 6.],
            [0.22, 0.28, 0.4],
            true,
        ),
    ] {
        let id = m.create(C::Part, parent)?;
        m.set_name(id, name)?;
        for (k, v) in [
            ("Position", Value::Vector3(pos)),
            ("Size", Value::Vector3(size)),
            ("Color", Value::Color3(color)),
            ("CanCollide", Value::Bool(solid)),
            ("Anchored", Value::Bool(true)),
        ] {
            m.set_property(id, k, v)?;
        }
    }
    let scripts = m.service(C::ServerScriptService);
    for id in m.children(scripts).to_vec() {
        m.destroy(id)?;
    }
    let script = m.create(C::Script, scripts)?;
    m.set_name(script, "Patrol")?;
    m.set_property(
        script,
        "Source",
        Value::Text(include_str!("templates/patrol.cpp").into()),
    )?;
    Ok(m)
}

fn obby(moving: bool) -> Result<DataModel, CoreError> {
    let mut m = Template::Empty.instantiate()?;
    let ws = m.service(C::Workspace);
    let mut block = |name: &str, pos: [f32; 3], size: [f32; 3], color: [f32; 3], solid: bool| {
        let id = m.create(C::Part, ws)?;
        m.set_name(id, name)?;
        for (key, value) in [
            ("Position", Value::Vector3(pos)),
            ("Size", Value::Vector3(size)),
            ("Color", Value::Color3(color)),
            ("Anchored", Value::Bool(true)),
            ("CanCollide", Value::Bool(solid)),
        ] {
            m.set_property(id, key, value)?;
        }
        Ok::<_, CoreError>(id)
    };
    block("Start", [0., 0., 0.], [12., 1., 12.], [0.3, 0.5, 0.9], true)?;
    let mut steps = Vec::new();
    for i in 1..=6 {
        let n = i as f32;
        let x = if i % 2 == 0 { 2. } else { -2. };
        let pos = [x, n * 0.6, -4. - n * 7.];
        let step = block(
            &format!("Step{i}"),
            pos,
            [4., 1., 4.],
            [0.6, 0.35, 0.95],
            true,
        )?;
        steps.push((step, pos));
    }
    block(
        "Finish",
        [0., 4.2, -55.],
        [8., 1., 8.],
        [0.15, 0.8, 0.45],
        true,
    )?;
    block(
        "Lava",
        [0., -6., -28.],
        [60., 1., 80.],
        [0.95, 0.2, 0.1],
        false,
    )?;
    if moving {
        let effect = m.create(C::ColorGradingEffect, m.service(C::Lighting))?;
        m.set_property(effect, "Exposure", Value::Number(0.25))?;
        for (step, [x, y, z]) in steps {
            let track = m.create(C::KeyframeSequence, step)?;
            m.set_property(track, "Duration", Value::Number(4.))?;
            m.set_property(track, "Interpolation", Value::Enum(6))?;
            for (time, offset) in [(0., x), (2., -x), (4., x)] {
                let key = m.create(C::Keyframe, track)?;
                m.set_property(key, "Time", Value::Number(time))?;
                let pose = m.create(C::Pose, key)?;
                m.set_property(pose, "Vector", Value::Vector3([offset, y, z]))?;
            }
        }
    }
    let spawn = m.create(C::SpawnLocation, ws)?;
    m.set_property(spawn, "Size", Value::Vector3([6., 1., 6.]))?;
    m.set_property(spawn, "Position", Value::Vector3([0., 1., 2.]))?;
    let gui = m.create(C::ScreenGui, m.service(C::StarterGui))?;
    m.set_name(gui, "HUD")?;
    let label = m.create(C::TextLabel, gui)?;
    m.set_name(label, "Message")?;
    m.set_property(label, "Position", Value::UDim2([0.3, 0., 0.03, 0.]))?;
    m.set_property(label, "Size", Value::UDim2([0.4, 0., 0., 40.]))?;
    m.set_property(
        label,
        "Text",
        Value::Text(
            if moving {
                "Time your jumps to reach the green platform"
            } else {
                "Reach the green platform"
            }
            .into(),
        ),
    )?;
    let scripts = m.service(C::ServerScriptService);
    for id in m.children(scripts).to_vec() {
        m.destroy(id)?;
    }
    let script = m.create(C::Script, scripts)?;
    m.set_name(script, "Obby")?;
    m.set_property(
        script,
        "Source",
        Value::Text(include_str!("templates/obby.cpp").into()),
    )?;
    Ok(m)
}

#[test]
fn starters_survive_save_and_load() {
    for (index, name) in STARTERS.iter().enumerate() {
        let starter = starter(index).unwrap();
        let text = starter.model.to_purna().unwrap();
        let loaded = DataModel::from_purna(&text).unwrap();
        assert_eq!(loaded.to_purna().unwrap(), text, "{name}");
    }
}

#[test]
fn workspace_counts() {
    for ((_, t), count) in ALL.into_iter().zip([4, 3, 2, 0]) {
        let source = t.instantiate().unwrap();
        let m = DataModel::from_purna(&source.to_purna().unwrap()).unwrap();
        assert_eq!(m.children(m.service(C::Workspace)).len(), count);
    }
}
