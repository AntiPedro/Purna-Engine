use egui::{Color32, Ui};
pub fn icon(ui: &Ui, key: &str, size: f32) -> egui::Image<'static> {
    // Small vector strokes stay crisp at both Explorer and ribbon sizes.
    let glyph = match key {
        "PointLight" => Some((
            "M8 8H16V16H8ZM12 1V5M12 19V23M1 12H5M19 12H23M4 4L6 6M18 18L20 20M18 6L20 4M4 20L6 18",
            [255, 203, 80],
        )),
        "SpotLight" => Some(("M4 4L10 2L13 7L7 10ZM8 11L10 21L22 15L14 8", [255, 188, 68])),
        "SurfaceLight" => Some((
            "M3 4H21V8H3ZM6 11L4 20M12 11V21M18 11L20 20",
            [255, 205, 92],
        )),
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
        "WedgePart" => Some(("M3 19H21L21 5ZM3 19L12 12", [168, 138, 245])),
        "CornerWedgePart" => Some(("M4 19H20L14 5ZM4 19L14 13L20 19", [168, 138, 245])),
        "TrussPart" => Some((
            "M5 3H19V21H5ZM5 9H19M5 15H19M5 3L19 9M19 3L5 9M5 9L19 15M19 9L5 15",
            [168, 138, 245],
        )),
        "Constraint" | "HingeConstraint" | "BallSocketConstraint" | "PrismaticConstraint"
        | "SpringConstraint" | "RopeConstraint" | "RodConstraint" | "Motor6D" => {
            Some(("M8 8H4V16H8M16 8H20V16H16M7 12H17", [235, 165, 62]))
        }
        "Vehicle" => Some((
            "M3 17V11L7 5H17L21 11V17H3ZM3 11H21M5 17V20M19 17V20",
            [155, 197, 245],
        )),
        "Attachment" => Some(("M12 2V22M2 12H22M6 6H18V18H6Z", [255, 184, 88])),
        "SoundService" | "SoundGroup" => Some((
            "M3 10H7L12 5V19L7 14H3ZM16 9Q19 12 16 15M19 5Q25 12 19 19",
            [78, 172, 225],
        )),
        "Sound" => Some((
            "M4 10H8L13 5V19L8 14H4ZM16 9Q19 12 16 15",
            [92, 194, 248],
        )),
        "Teams" => Some(("M4 21V4Q8 1 13 5T21 5V15Q17 18 12 14T4 14", [224, 109, 139])),
        "StarterPlayer" | "Rig" | "HumanoidDescription" => Some((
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
        "TextBox" => Some(("M3 5H21V19H3ZM7 9V15M10 9H17", [244, 146, 210])),
        "ImageLabel" => Some((
            "M3 4H21V20H3ZM4 18L10 11L14 15L17 12L21 16M15 8H16",
            [222, 134, 193],
        )),
        "ImageButton" => Some((
            "M3 4H21V20H3ZM4 17L10 10L14 14L17 11L21 15M15 7H16",
            [244, 146, 210],
        )),
        "ScrollingFrame" => Some((
            "M3 4H17V20H3ZM20 5V19M19 8H21V14H19Z",
            [236, 132, 173],
        )),
        "UIListLayout" => Some(("M4 6H20M4 12H20M4 18H20", [214, 154, 240])),
        "UIGridLayout" => Some((
            "M4 4H10V10H4ZM14 4H20V10H14ZM4 14H10V20H4ZM14 14H20V20H14Z",
            [214, 154, 240],
        )),
        "UICorner" => Some(("M4 18V10Q4 4 10 4H18", [214, 154, 240])),
        "UIStroke" => Some(("M4 4H20V20H4ZM7 7H17V17H7Z", [214, 154, 240])),
        "UIPadding" => Some(("M3 3H21V21H3ZM7 7H17V17H7ZM3 12H7M17 12H21", [214, 154, 240])),
        "UIScale" | "UIAspectRatioConstraint" | "UIGradient" => {
            Some(("M4 20L20 4M14 4H20V10M10 20H4V14", [214, 154, 240]))
        }
        "BillboardGui" => Some((
            "M3 4H21V15H3ZM12 15V21M8 21H16",
            [245, 140, 185],
        )),
        "SurfaceGui" => Some((
            "M4 6L18 3V17L4 20ZM8 9L14 8M8 13L14 12",
            [245, 140, 185],
        )),
        "Decal" => Some((
            "M4 4H16L20 8V20H4ZM15 4V9H20M8 14L12 10L16 14",
            [115, 210, 175],
        )),
        "Texture" => Some((
            "M3 3H21V21H3ZM9 3V21M15 3V21M3 9H21M3 15H21",
            [115, 210, 175],
        )),
        "SurfaceAppearance" => Some((
            "M12 3L21 8V16L12 21L3 16V8ZM12 3V21",
            [115, 210, 175],
        )),
        "ParticleEmitter" => Some((
            "M12 18V12M12 8V4M6 14L3 11M18 14L21 11M7 7L5 5M17 7L19 5",
            [255, 154, 92],
        )),
        "Fire" => Some((
            "M12 2C15 6 18 9 18 14A6 6 0 0 1 6 14C6 10 8 8 10 6C10 9 12 10 12 10C14 8 12 4 12 2Z",
            [255, 118, 66],
        )),
        "Smoke" => Some((
            "M7 18H17A4 4 0 0 0 18 10A5 5 0 0 0 8 9A4 4 0 0 0 7 18Z",
            [178, 188, 202],
        )),
        "Sparkles" => Some((
            "M12 2L14 9L21 11L14 13L12 20L10 13L3 11L10 9Z",
            [255, 225, 102],
        )),
        "Beam" => Some((
            "M3 16Q12 4 21 16M3 19Q12 7 21 19",
            [118, 214, 255],
        )),
        "Trail" => Some((
            "M3 17C8 17 10 7 15 7C18 7 19 10 21 10M3 20C9 20 11 11 16 11",
            [142, 224, 255],
        )),
        "Animator" | "AnimationController" => Some((
            "M5 5V19L12 14L19 19V5L12 10Z",
            [132, 214, 168],
        )),
        "Animation" => Some((
            "M6 4H18V20H6ZM10 9L16 12L10 15Z",
            [132, 214, 168],
        )),
        "Sky" | "Clouds" => Some((
            "M6 17H18A4 4 0 0 0 18 9A5 5 0 0 0 8 9A4 4 0 0 0 6 17Z",
            [135, 202, 255],
        )),
        "Atmosphere" => Some((
            "M3 8H21M5 13H19M7 18H17",
            [155, 212, 255],
        )),
        "BloomEffect" | "SunRaysEffect" => Some((
            "M12 6A6 6 0 1 0 12 18A6 6 0 1 0 12 6ZM12 1V4M12 20V23M1 12H4M20 12H23",
            [255, 214, 118],
        )),
        "ColorCorrectionEffect" | "DepthOfFieldEffect" | "BlurEffect" => Some((
            "M8 14A5 5 0 1 0 12 6A5 5 0 1 0 16 14A5 5 0 1 0 8 14Z",
            [196, 152, 255],
        )),
        "Tool" => Some((
            "M3 21L12 12M11 4L15 2L22 9L20 13L17 11L13 7Z",
            [255, 170, 70],
        )),
        "Seat" => Some(("M6 3V14H18V21M6 14V21M18 14V10", [150, 200, 255])),
        "VehicleSeat" => Some((
            "M4 3V13H10V20M4 13V20M13 14A4 4 0 1 0 21 14A4 4 0 1 0 13 14Z",
            [150, 200, 255],
        )),
        "Accessory" => Some(("M4 17H20M6 17V12Q6 5 12 5T18 12V17M12 5V3", [240, 160, 200])),
        "WeldConstraint" | "Weld" => Some((
            "M10 14L14 10M7 11L4.5 13.5A3.5 3.5 0 0 0 9.5 18.5L12 16M17 13L19.5 10.5A3.5 3.5 0 0 0 14.5 5.5L12 8",
            [235, 165, 62],
        )),
        "ClickDetector" => Some(("M5 3L19 11L12 13L16 20L13 21.5L9 14.5L5 18Z", [255, 184, 88])),
        "ProximityPrompt" => Some((
            "M3 5H21V19H3ZM15 9H10V15H15M10 12H14",
            [255, 184, 88],
        )),
        "RemoteEvent" => Some(("M13 2L5 13H12L11 22L19 11H12Z", [255, 214, 90])),
        "RemoteFunction" => Some(("M4 8H17L14 5M20 16H7L10 19", [255, 214, 90])),
        "BindableEvent" => Some(("M13 2L5 13H12L11 22L19 11H12Z", [120, 210, 140])),
        "BindableFunction" => Some(("M4 8H17L14 5M20 16H7L10 19", [120, 210, 140])),
        "IntValue" | "NumberValue" => Some((
            "M9 3L7 21M17 3L15 21M4 9H20M3 15H19",
            [138, 198, 106],
        )),
        "StringValue" => Some(("M4 8V4H20V8M12 4V20M8 20H16", [138, 198, 106])),
        "BoolValue" => Some((
            "M7 6H17A6 6 0 0 1 17 18H7A6 6 0 0 1 7 6ZM17 9A3 3 0 1 0 17.01 9",
            [138, 198, 106],
        )),
        "ObjectValue" => Some((
            "M12 2L21 7V17L12 22L3 17V7ZM3 7L12 12L21 7M12 12V22",
            [138, 198, 106],
        )),
        "Color3Value" => Some((
            "M12 3C16 8 19 11 19 15A7 7 0 0 1 5 15C5 11 8 8 12 3Z",
            [138, 198, 106],
        )),
        "Vector3Value" => Some(("M12 12V3M12 12L20 17M12 12L4 17", [138, 198, 106])),
        "CFrameValue" => Some(("M12 12V3M12 12L20 17M12 12L4 17M3 3H7M3 3V7", [138, 198, 106])),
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
        "Players" => egui::include_image!("../../../assets/icons/Players.svg"),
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
