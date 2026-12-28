//! Offline inventory of class methods, not a conformance score.
use purna_core::schema::API;

// The schema can assign the same name to unrelated receivers.
// Keep the receiver list explicit even when a host operation is shared.
fn supported(class: &str, name: &str) -> bool {
    match class {
        "Instance" | "Object" => matches!(
            name,
            "IsA"
                | "GetPropertyChangedSignal"
                | "GetChildren"
                | "GetDescendants"
                | "FindFirstChild"
                | "WaitForChild"
                | "FindFirstChildOfClass"
                | "FindFirstChildWhichIsA"
                | "FindFirstAncestor"
                | "FindFirstAncestorOfClass"
                | "FindFirstAncestorWhichIsA"
                | "IsDescendantOf"
                | "IsAncestorOf"
                | "GetFullName"
                | "Clone"
                | "Destroy"
                | "AddTag"
                | "RemoveTag"
                | "HasTag"
                | "GetTags"
                | "GetAttribute"
                | "GetAttributes"
                | "SetAttribute"
        ),
        "Players" => matches!(name, "GetPlayers" | "GetPlayerFromCharacter"),
        "WorldRoot" => matches!(
            name,
            "Raycast"
                | "Spherecast"
                | "Shapecast"
                | "Blockcast"
                | "GetPartsInPart"
                | "GetPartBoundsInBox"
                | "GetPartBoundsInRadius"
        ),
        "BasePart" => matches!(
            name,
            "GetMass"
                | "GetVelocityAtPosition"
                | "ApplyImpulse"
                | "ApplyAngularImpulse"
                | "ApplyImpulseAtPosition"
        ),
        "ServiceProvider" => name == "GetService",
        "CollectionService" => matches!(
            name,
            "GetTags" | "GetTagged" | "HasTag" | "AddTag" | "RemoveTag"
        ),
        "RunService" => matches!(
            name,
            "IsServer" | "IsClient" | "IsEdit" | "IsRunning" | "Present2D"
        ),
        "UserInputService" => matches!(name, "IsKeyDown" | "WasKeyPressed" | "GetMouseDelta"),
        "TweenService" => name == "Create",
        "TweenBase" => matches!(name, "Play" | "Pause" | "Cancel"),
        "Debris" => name == "AddItem",
        "BindableEvent" => name == "Fire",
        "BindableFunction" => name == "Invoke",
        "RemoteEvent" | "UnreliableRemoteEvent" => {
            matches!(name, "FireServer" | "FireClient" | "FireAllClients")
        }
        "RemoteFunction" => matches!(name, "InvokeServer" | "InvokeClient"),
        "ProximityPrompt" => matches!(name, "InputHoldBegin" | "InputHoldEnd"),
        "Tool" => matches!(name, "Activate" | "Deactivate"),
        "Seat" | "VehicleSeat" => name == "Sit",
        "Humanoid" => matches!(
            name,
            "TakeDamage"
                | "MoveTo"
                | "ApplyDescription"
                | "GetAppliedDescription"
                | "EquipTool"
                | "UnequipTools"
                | "AddAccessory"
                | "RemoveAccessories"
                | "GetAccessories"
                | "LoadAnimation"
                | "GetPlayingAnimationTracks"
        ),
        "Animator" => matches!(
            name,
            "LoadAnimation" | "GetPlayingAnimationTracks" | "StepAnimations"
        ),
        "AnimationController" => name == "LoadAnimation",
        "TextBox" => matches!(name, "CaptureFocus" | "ReleaseFocus" | "IsFocused"),
        "AnimationTrack" => matches!(name, "Play" | "Stop" | "AdjustSpeed" | "AdjustWeight"),
        "Sound" => matches!(name, "Play" | "Stop" | "Pause" | "Resume"),
        "SoundService" => matches!(name, "PlayLocalSound" | "SetListener" | "GetListener"),
        "Teams" => name == "GetTeams",
        "Terrain" => matches!(
            name,
            "FillBlock" | "FillBall" | "FillCylinder" | "Clear" | "CountCells"
        ),
        "Team" => name == "GetPlayers",
        "ParticleEmitter" => matches!(name, "Emit" | "Clear" | "GetParticleCount"),
        "HttpService" => matches!(
            name,
            "GenerateGUID" | "UrlEncode" | "JSONEncode" | "JSONDecode"
        ),
        _ => false,
    }
}
const TESTS: &str = concat!(
    include_str!("../../purna_script/src/tests.rs"),
    include_str!("../../purna_script/src/cpp_tests.rs"),
    include_str!("../../purna_script/src/class_tests.rs")
);

fn inventory() -> (usize, Vec<(String, bool)>) {
    let mut total = 0;
    let mut bound = Vec::new();
    for (class, data) in &API.classes {
        for member in data["members"].as_array().into_iter().flatten() {
            if member["kind"] != "Function" {
                continue;
            }
            total += 1;
            let name = member["name"].as_str().expect("schema method name");
            if supported(class, name) {
                let covered = TESTS.contains(&format!(".{name}("))
                    || TESTS.contains(&format!(".Call(\"{name}\""))
                    || TESTS.contains(&format!(", \"{name}\""))
                    || TESTS.contains(&format!(" {name}("));
                bound.push((format!("{class}.{name}"), covered));
            }
        }
    }
    bound.sort();
    (total, bound)
}

pub fn report() {
    use purna_core::schema::{support, Support};
    let mut full = 0;
    let mut partial = 0;
    let mut placeholder = 0;
    for class in API.classes.keys() {
        match support(class) {
            Support::Full => full += 1,
            Support::Partial => partial += 1,
            Support::Placeholder => placeholder += 1,
        }
    }
    println!("Catalog classes: {}. Native contract full: {full}, partial: {partial}, placeholder: {placeholder}. Editor insertable: {}",API.classes.len(),purna_core::ClassName::INSERTABLE.len());
    let (total, methods) = inventory();
    println!(
        "Bound (including partial): {}/{total}; direct C++ test calls: {}/{}",
        methods.len(),
        methods.iter().filter(|m| m.1).count(),
        methods.len()
    );
    for (method, tested) in methods {
        println!(
            "{method}\tC++ test call: {}",
            if tested { "yes" } else { "not found" }
        );
    }
}

#[test]
fn distinguishes_class_owners() {
    let (n, methods) = inventory();
    assert!(n >= 3462);
    assert!(methods.contains(&("Players.GetPlayers".into(), true)));
    assert!(!methods.iter().any(|m| m.0 == "VideoFrame.Play"));
    for method in [
        "Tool.Activate",
        "Tool.Deactivate",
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
        "Animator.StepAnimations",
        "AnimationTrack.AdjustWeight",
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
            "{method} is bound and has a C++ test call"
        );
    }
}
