use egui::{Color32, Ui};
pub fn icon(ui: &Ui, key: &str, size: f32) -> egui::Image<'static> {
    // Small vector strokes stay crisp at both Explorer and ribbon sizes.
    let glyph = match key {
        "PointLight" => Some((
            "M8 8H16V16H8ZM12 1V5M12 19V23M1 12H5M19 12H23M4 4L6 6M18 18L20 20M18 6L20 4M4 20L6 18",
            [255, 203, 80],
        )),
        "SpotLight" => Some(("M4 4L10 2L13 7L7 10ZM8 11L10 21L22 15L14 8", [255, 188, 68])),
        "Model" => Some((
            "M2 11H10V20H2ZM14 11H22V20H14ZM8 2H16V8H8Z",
            [172, 203, 243],
        )),
        "Player" => Some(("M9 2H15V8H9ZM4 20V14L8 11H16L20 14V20Z", [106, 204, 236])),
        "Humanoid" => Some((
            "M10 2H14V6H10ZM3 9H21M12 7V15M12 15L6 22M12 15L18 22",
            [241, 185, 79],
        )),
        "ModuleScript" => Some((
            "M5 2H15L20 7V22H5ZM14 2V8H20M10 12L8 15L10 18M14 12L16 15L14 18",
            [185, 140, 252],
        )),
        "LocalScript" => Some((
            "M5 2H15L20 7V22H5ZM14 2V8H20M9 12H16V17H9Z",
            [112, 180, 255],
        )),
        "MeshPart" => Some((
            "M2 6L12 1L22 6V18L12 23L2 18ZM2 6L12 12L22 6M12 12V23M2 18L12 12L22 18",
            [183, 143, 238],
        )),
        "Constraint" => Some(("M8 8H4V16H8M16 8H20V16H16M7 12H17", [235, 165, 62])),
        "Vehicle" => Some((
            "M3 17V11L7 5H17L21 11V17H3ZM3 11H21M5 17V20M19 17V20",
            [155, 197, 245],
        )),
        "Attachment" => Some(("M12 2V22M2 12H22M6 6H18V18H6Z", [255, 184, 88])),
        "SoundService" => Some((
            "M3 10H7L12 5V19L7 14H3ZM16 9Q19 12 16 15M19 5Q25 12 19 19",
            [78, 172, 225],
        )),
        "Teams" => Some(("M4 21V4Q8 1 13 5T21 5V15Q17 18 12 14T4 14", [224, 109, 139])),
        "StarterPlayer" | "Rig" => Some((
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
