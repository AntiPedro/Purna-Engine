//! Editable starter instances. The runtime only loads the saved scene's sources.
use super::{ClassName as C, DataModel, Value};

pub(super) fn install(d: &mut DataModel) {
    let starter = d.service(C::StarterPlayer);
    let character = d.alloc(C::Folder, "StarterCharacterScripts", Some(starter));
    let player = d.alloc(C::Folder, "StarterPlayerScripts", Some(starter));
    let template = d.alloc(C::Model, "StarterCharacter", Some(starter));
    d.alloc(C::Humanoid, "Humanoid", Some(template));
    let ink = [34., 45., 70.];
    let sea = [26., 165., 157.];
    let gold = [255., 188., 87.];
    let mut part = |name: &str, size: [f32; 3], color: [f32; 3], pos: [f32; 3]| {
        let id = d.alloc(C::Part, name, Some(template));
        let root = name == "HumanoidRootPart";
        if let Ok(node) = d.node_mut(id) {
            for (key, value) in [
                ("Position", Value::Vector3(pos)),
                ("Size", Value::Vector3(size)),
                ("Color", Value::Color3(color.map(|x| x / 255.))),
                ("Visible", Value::Bool(!root)),
                ("CanTouch", Value::Bool(root)),
                ("CanCollide", Value::Bool(root)),
                ("Anchored", Value::Bool(!root)),
            ] {
                node.props.insert(key, value);
            }
        }
    };
    part("HumanoidRootPart", [2., 4., 2.], ink, [0.; 3]);
    part("LowerTorso", [1.45, 0.55, 0.78], ink, [0., -0.12, 0.]);
    part("UpperTorso", [1.55, 0.85, 0.8], sea, [0., 0.57, 0.]);
    part("Head", [1.04; 3], gold, [0., 1.52, 0.]);
    for (side, x) in [("Left", -1.), ("Right", 1.)] {
        for (bone, size, color, pos) in [
            ("UpperArm", [0.45, 0.7, 0.65], sea, [x, 0.67, 0.]),
            ("LowerArm", [0.44, 0.52, 0.55], ink, [x, 0.07, 0.]),
            ("Hand", [0.44, 0.33, 0.55], gold, [x, -0.35, 0.]),
            ("UpperLeg", [0.66, 0.74, 0.7], ink, [x * 0.38, -0.74, 0.]),
            ("LowerLeg", [0.64, 0.65, 0.66], sea, [x * 0.38, -1.42, 0.]),
            ("Foot", [0.66, 0.28, 0.9], ink, [x * 0.38, -1.86, -0.12]),
        ] {
            part(&format!("{side}{bone}"), size, color, pos);
        }
    }
    let avatar = d.alloc(C::ModuleScript, "Avatar", Some(player));
    d.set_property(
        avatar,
        "Source",
        Value::Text(include_str!("avatar.hpp").into()),
    )
    .expect("avatar module");
    let animate = d.alloc(C::LocalScript, "Animate", Some(character));
    d.set_property(
        animate,
        "Source",
        Value::Text(include_str!("animate.cpp").into()),
    )
    .expect("animation script");
}
