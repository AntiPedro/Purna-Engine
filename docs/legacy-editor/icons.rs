use bevy_egui::egui::{self, Color32, Ui};
pub fn icon(ui: &Ui, key: &str, size: f32) -> egui::Image<'static> {
    // Small vector strokes stay crisp at both Explorer and ribbon sizes.
    let glyph = match key {
        "SoundService" => Some((
            "M3 10H7L12 5V19L7 14H3ZM16 9Q19 12 16 15M19 5Q25 12 19 19",
            [78, 172, 225],
        )),
        "Teams" => Some(("M4 21V4Q8 1 13 5T21 5V15Q17 18 12 14T4 14", [224, 109, 139])),
        "StarterPlayer" | "Player" | "Humanoid" | "Rig" => Some((
            "M9 3H15V8H9ZM4 11H20V16H16V21H8V16H4ZM12 17V21",
            [237, 182, 72],
        )),
        "StarterCharacterScripts" | "StarterPlayerScripts" => Some((
            "M3 7H12M3 12H9M3 17H10M15 10L12 14L15 18M18 10L21 14L18 18",
            [239, 186, 83],
        )),
        "Frame" => Some(("M5 2V22M19 2V22M2 5H22M2 19H22", [236, 132, 173])),
        "TextLabel" => Some(("M4 8V4H20V8M12 4V20M8 20H16", [222, 134, 193])),
        "TextButton" => Some(("M3 6H21V18H3ZM9 9H15M12 9V15", [222, 134, 193])),
        "ImageLabel" => Some((
            "M3 4H21V20H3ZM4 18L10 11L14 15L17 12L21 16M15 8H16",
            [222, 134, 193],
        )),
        "Duplicate" => Some(("M9 9H21V21H9ZM5 15H3V3H15V5", [204, 212, 223])),
        "Group" => Some((
            "M2 2H22V22H2ZM6 6H12V12H6ZM13 13H18V18H13Z",
            [204, 212, 223],
        )),
        "Ungroup" => Some((
            "M3 3H10V10H3ZM14 14H21V21H14ZM4 14V20H10M14 4H20V10",
            [204, 212, 223],
        )),
        "Movement" => Some((
            "M12 2V22M2 12H22M8 6L12 2L16 6M8 18L12 22L16 18M6 8L2 12L6 16M18 8L22 12L18 16",
            [129, 208, 171],
        )),
        "Command Bar" => Some(("M4 5L11 12L4 19M13 19H21", [171, 191, 214])),
        _ => None,
    };
    if let Some((path, [r, g, b])) = glyph {
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="{path}" stroke="#fff" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round" fill="none"/></svg>"##
        );
        return egui::Image::from_bytes(format!("bytes://purna/{key}.svg"), svg.into_bytes())
            .tint(Color32::from_rgb(r, g, b))
            .fit_to_exact_size(egui::Vec2::splat(size));
    }
    let src = match key {
        "Purna" => egui::include_image!("../../../assets/brand/logo.png"),
        "Select" => egui::include_image!("../../../assets/icons/Select.svg"),
        "Move" => egui::include_image!("../../../assets/icons/Move.svg"),
        "Scale" => egui::include_image!("../../../assets/icons/Scale.svg"),
        "Rotate" => egui::include_image!("../../../assets/icons/Rotate.svg"),
        "Transform" => egui::include_image!("../../../assets/icons/Transform.svg"),
        "Local" | "Global" => egui::include_image!("../../../assets/icons/Local.svg"),
        "Part" | "Model" => egui::include_image!("../../../assets/icons/Part.svg"),
        "GUI" | "ScreenGui" | "StarterGui" => egui::include_image!("../../../assets/icons/GUI.svg"),
        "Script" | "LocalScript" | "ModuleScript" | "ServerScriptService" => {
            egui::include_image!("../../../assets/icons/Script.svg")
        }
        "Lock" => egui::include_image!("../../../assets/icons/Lock.svg"),
        "Anchor" => egui::include_image!("../../../assets/icons/Anchor.svg"),
        "Explorer" => egui::include_image!("../../../assets/icons/Explorer.svg"),
        "Properties" => egui::include_image!("../../../assets/icons/Properties.svg"),
        "Assets" | "Folder" | "StarterPack" => {
            egui::include_image!("../../../assets/icons/Assets.svg")
        }
        "Output" => egui::include_image!("../../../assets/icons/Output.svg"),
        "Animate" | "Play" => egui::include_image!("../../../assets/icons/Play.svg"),
        "Pause" => egui::include_image!("../../../assets/icons/Pause.svg"),
        "Stop" => egui::include_image!("../../../assets/icons/Stop.svg"),
        "CameraService" | "Camera" => egui::include_image!("../../../assets/icons/Camera.svg"),
        "Lighting" => egui::include_image!("../../../assets/icons/Lighting.svg"),
        "Terrain" => egui::include_image!("../../../assets/icons/Terrain.svg"),
        "SpawnLocation" => egui::include_image!("../../../assets/icons/SpawnLocation.svg"),
        "Players" => {
            egui::include_image!("../../../assets/icons/Players.svg")
        }
        "ServerStorage" | "ReplicatedStorage" | "ReplicatedFirst" => {
            egui::include_image!("../../../assets/icons/ServerStorage.svg")
        }
        _ => egui::include_image!("../../../assets/icons/Local.svg"),
    };
    let color = match key {
        "Purna" => Color32::WHITE,
        "Part" | "ModuleScript" => Color32::from_rgb(176, 134, 252),
        "GUI" | "Stop" => Color32::from_rgb(240, 105, 148),
        "Script" => Color32::from_rgb(159, 206, 89),
        "Players" | "Terrain" | "SpawnLocation" | "ServerScriptService" | "ServerStorage" => {
            Color32::from_rgb(87, 200, 138)
        }
        "Lighting" | "StarterGui" | "StarterPack" => Color32::from_rgb(242, 183, 73),
        "LocalScript" | "Play" | "Workspace" | "ReplicatedStorage" | "ReplicatedFirst" => {
            Color32::from_rgb(74, 149, 255)
        }
        _ => ui.visuals().text_color(),
    };
    egui::Image::new(src)
        .tint(color)
        .fit_to_exact_size(egui::Vec2::splat(size))
}
