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
pub const STARTERS: [&str; 3] = ["Empty World", "Obby", "Coin Run"];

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
        1 => (obby()?, &[]),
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

fn obby() -> Result<DataModel, CoreError> {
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
        Ok::<_, CoreError>(())
    };
    block("Start", [0., 0., 0.], [12., 1., 12.], [0.3, 0.5, 0.9], true)?;
    for i in 1..=6 {
        let n = i as f32;
        let x = if i % 2 == 0 { 2. } else { -2. };
        block(
            &format!("Step{i}"),
            [x, n * 0.6, -4. - n * 7.],
            [4., 1., 4.],
            [0.6, 0.35, 0.95],
            true,
        )?;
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
        Value::Text("Reach the green platform".into()),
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
