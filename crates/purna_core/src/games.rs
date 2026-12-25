//! Self-contained example projects. Game logic lives in editable Script instances.
use super::{ClassName as C, CoreError, DataModel, Value};
pub const NAMES: [&str; 6] = [
    "Obby",
    "Coin Rush",
    "Gate Puzzle",
    "Relay Run",
    "Laser Dash",
    "Color Code",
];
fn block(
    d: &mut DataModel,
    name: &str,
    pos: [f32; 3],
    size: [f32; 3],
    color: [f32; 3],
    trigger: bool,
) -> Result<(), CoreError> {
    let id = d.create(C::Part, d.service(C::Workspace))?;
    d.set_name(id, name)?;
    for (key, value) in [
        ("Position", Value::Vector3(pos)),
        ("Size", Value::Vector3(size)),
        ("Color", Value::Color3(color)),
        ("Anchored", Value::Bool(true)),
        ("CanCollide", Value::Bool(!trigger)),
    ] {
        d.set_property(id, key, value)?;
    }
    if trigger {
        d.set_property(id, "Material", Value::Enum(6))?;
        d.set_property(id, "Shape", Value::Enum(1))?;
    }
    Ok(())
}
pub fn example(index: usize) -> Result<DataModel, CoreError> {
    let mut d = DataModel::new();
    let hud = d.create(C::ScreenGui, d.service(C::StarterGui))?;
    d.set_name(hud, "HUD")?;
    let gold = [1., 0.72, 0.08];
    let jade = [0.12, 0.82, 0.49];
    let blue = [0.21, 0.48, 0.96];
    let src = match index {
        0 => {
            for i in 1..=10 {
                let n = i as f32;
                block(
                    &mut d,
                    &format!("Step{i}"),
                    [0., n, -6. * n],
                    [4., 1., 4.],
                    if i == 10 {
                        jade
                    } else if i % 2 == 0 {
                        blue
                    } else {
                        [0.55, 0.3, 0.98]
                    },
                    false,
                )?;
            }
            include_str!("games/obby.cpp")
        }
        1 => {
            for (i, x) in [-5., 4., -3., 5., 0.].into_iter().enumerate() {
                block(
                    &mut d,
                    &format!("Coin{}", i + 1),
                    [x, 2., -7. * (i + 1) as f32],
                    [1.6; 3],
                    gold,
                    true,
                )?;
            }
            include_str!("games/coin_rush.cpp")
        }
        3 => {
            for (i, x) in [-6., 6., -6., 6.].into_iter().enumerate() {
                block(
                    &mut d,
                    &format!("Beacon{}", i + 1),
                    [x, 2., -8. * (i + 1) as f32],
                    [2.; 3],
                    if i == 0 { gold } else { blue },
                    true,
                )?;
            }
            include_str!("games/relay_run.cpp")
        }
        4 => {
            block(
                &mut d,
                "Laser",
                [0., 1., -13.],
                [12., 2., 1.],
                [1., 0.1, 0.15],
                false,
            )?;
            block(&mut d, "Finish", [0., 2., -26.], [2.; 3], jade, true)?;
            include_str!("games/laser_dash.cpp")
        }
        5 => {
            for (i, color) in [blue, gold, jade].into_iter().enumerate() {
                block(
                    &mut d,
                    &format!("Pad{}", i + 1),
                    [8. * (i as f32 - 1.), 2., -10.],
                    [3.; 3],
                    color,
                    true,
                )?;
            }
            include_str!("games/color_code.cpp")
        }
        _ => {
            block(&mut d, "Key", [-8., 2., -8.], [2.; 3], gold, true)?;
            block(
                &mut d,
                "Door",
                [0., 3., -18.],
                [8., 6., 1.],
                [0.9, 0.2, 0.25],
                false,
            )?;
            for x in [-10., 10.] {
                block(&mut d, "Wall", [x, 3., -18.], [12., 6., 1.], blue, false)?;
            }
            block(&mut d, "Goal", [0., 2., -25.], [2.; 3], jade, true)?;
            include_str!("games/gate_puzzle.cpp")
        }
    };
    let script = d.children(d.service(C::ServerScriptService))[0];
    d.set_name(script, "GameLoop")?;
    d.set_property(script, "Source", Value::Text(src.into()))?;
    Ok(d)
}

/// A game kept as plain C++ files: `*.server.cpp` become server `Script`s and `*.client.cpp`
/// `LocalScript`s in `StarterPlayerScripts`, on top of the default place.
pub fn from_cpp_dir(dir: &std::path::Path) -> Result<DataModel, Box<dyn std::error::Error>> {
    let mut files: Vec<_> = std::fs::read_dir(dir)?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    // Directory order is platform dependent.
    files.sort();
    let mut sources = Vec::new();
    for path in files {
        let Some(file) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if file.ends_with(".server.cpp") || file.ends_with(".client.cpp") {
            sources.push((file.to_owned(), std::fs::read_to_string(&path)?));
        }
    }
    if sources.is_empty() {
        return Err("no *.server.cpp or *.client.cpp files".into());
    }
    Ok(from_cpp_sources(&sources)?)
}

/// The default place with its starter script replaced by the given `(file name, source)` pairs.
pub fn from_cpp_sources<N: AsRef<str>, S: AsRef<str>>(
    files: &[(N, S)],
) -> Result<DataModel, CoreError> {
    let mut d = DataModel::new();
    let server = d.service(C::ServerScriptService);
    for id in d.children(server).to_vec() {
        d.destroy(id)?;
    }
    let starter = d.service(C::StarterPlayer);
    let client = d.child(starter, "StarterPlayerScripts").unwrap_or(starter);
    for (file, source) in files {
        let file = file.as_ref();
        let (name, class, parent) = if let Some(name) = file.strip_suffix(".server.cpp") {
            (name, C::Script, server)
        } else if let Some(name) = file.strip_suffix(".client.cpp") {
            (name, C::LocalScript, client)
        } else {
            continue;
        };
        let id = d.create(class, parent)?;
        d.set_name(id, name)?;
        d.set_property(id, "Source", Value::Text(source.as_ref().to_owned()))?;
    }
    Ok(d)
}
