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
