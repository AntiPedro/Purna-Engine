//! Offline inventory of class methods, not a conformance score.
use purna_core::schema::API;

const OBJECT: &str = include_str!("../../purna_script/src/object.rs");
const SERVICES: &str = include_str!("../../purna_script/src/services.rs");
const TESTS: &str = concat!(
    include_str!("../../purna_script/src/tests.rs"),
    include_str!("../../purna_script/src/class_tests.rs")
);

fn inventory() -> (usize, Vec<(String, bool)>) {
    let mut total = 0;
    let mut bound = Vec::new();
    let registrations: Vec<_> = ["m.add_method(", "m.add_function("]
        .into_iter()
        .flat_map(|prefix| OBJECT.split(prefix).skip(1))
        .filter_map(|s| s.trim_start().strip_prefix('"')?.split('"').next())
        .collect();
    for (class, data) in &API.classes {
        for member in data["members"].as_array().into_iter().flatten() {
            if member["kind"] != "Function" {
                continue;
            }
            total += 1;
            let name = member["name"].as_str().expect("schema method name");
            // Object userdata is shared by classes. Don't credit unrelated classes
            // with same-named functions (e.g. Team.GetPlayers).
            let implemented = match (class.as_str(), name) {
                ("Instance", "WaitForChild") => OBJECT.contains("key == \"WaitForChild\""),
                (
                    "Instance" | "Object" | "ServiceProvider" | "Players" | "BasePart"
                    | "WorldRoot",
                    _,
                ) => registrations.contains(&name),
                (
                    "BindableEvent" | "BindableFunction" | "RemoteEvent" | "RemoteFunction"
                    | "ProximityPrompt",
                    _,
                ) => {
                    registrations.contains(&name)
                        || (matches!(name, "InvokeServer" | "InvokeClient")
                            && OBJECT.contains("\"remoteInvokeFn\""))
                }
                ("Tool" | "Seat" | "VehicleSeat" | "Accessory" | "Humanoid", _) => {
                    SERVICES.contains(&format!("{name}=function(id"))
                }
                ("Sound" | "SoundService" | "Animator" | "ParticleEmitter", _) => {
                    SERVICES.contains(&format!("{name}=function(id"))
                }
                ("HttpService", _) => SERVICES.contains(&format!("function http:{name}(")),
                ("AnimationTrack", _) => SERVICES.contains(&format!("function tr:{name}(")),
                ("Debris", _) => SERVICES.contains(&format!("function debris:{name}(")),
                ("RunService", _) => SERVICES.contains(&format!("function run:{name}(")),
                ("CollectionService", _) => {
                    SERVICES.contains(&format!("function collection:{name}("))
                }
                ("TweenBase", _) => SERVICES.contains(&format!("function self:{name}(")),
                ("TweenService", _) => SERVICES.contains(&format!("function tween:{name}(")),
                ("UserInputService", _) => SERVICES.contains(&format!("function input:{name}(")),
                _ => false,
            };
            if implemented {
                let call = format!(":{name}(");
                let covered = TESTS
                    .match_indices(&call)
                    .any(|(i, _)| !TESTS[..i].ends_with(':'));
                bound.push((format!("{class}.{name}"), covered));
            }
        }
    }
    bound.sort();
    (total, bound)
}

pub fn report() {
    let (total, methods) = inventory();
    println!(
        "Bound (including partial): {}/{total}; direct Luau test calls: {}/{}",
        methods.len(),
        methods.iter().filter(|m| m.1).count(),
        methods.len()
    );
    for (method, tested) in methods {
        println!(
            "{method}\tLuau test call: {}",
            if tested { "yes" } else { "not found" }
        );
    }
}

#[test]
fn distinguishes_class_owners() {
    let (n, methods) = inventory();
    assert!(n >= 3462);
    assert!(methods.contains(&("Players.GetPlayers".into(), true)));
    assert!(!methods.iter().any(|m| m.0 == "Team.GetPlayers"));
    for method in [
        "Tool.Activate",
        "Humanoid.EquipTool",
        "Humanoid.AddAccessory",
        "Humanoid.LoadAnimation",
        "Sound.Play",
        "Sound.Pause",
        "Sound.Resume",
        "Sound.Stop",
        "SoundService.PlayLocalSound",
        "Animator.LoadAnimation",
        "Animator.GetPlayingAnimationTracks",
        "AnimationTrack.Play",
        "AnimationTrack.Stop",
        "AnimationTrack.AdjustSpeed",
        "ParticleEmitter.Emit",
        "HttpService.JSONEncode",
        "HttpService.JSONDecode",
        "HttpService.GenerateGUID",
    ] {
        assert!(
            methods.contains(&(method.into(), true)),
            "{method} is bound and has a Luau test call"
        );
    }
}
