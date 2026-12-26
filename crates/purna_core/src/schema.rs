// Adapted from yuxbie/engine (Sentez Engine), owner's permission
//! Read-only reflection. Purna's typed property definitions remain the write contract.
use serde_json::Value;
use std::{collections::HashMap, sync::LazyLock};
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Support {
    Full,
    Partial,
    Placeholder,
}
/// Classes implemented natively after the imported catalog was written.
const NATIVE: &[&str] = &[
    "Water",
    "WedgePart",
    "CornerWedgePart",
    "TrussPart",
    "HingeConstraint",
    "BallSocketConstraint",
    "PrismaticConstraint",
    "SpringConstraint",
    "RopeConstraint",
    "RodConstraint",
    "LinearVelocity",
    "AngularVelocity",
    "VectorForce",
    "Torque",
    "AlignPosition",
    "AlignOrientation",
];
/// Classes with native behaviour that is simpler than Roblox's.
const PARTIAL: &[&str] = &[
    "BodyThrust",
    "BodyGyro",
    "BodyColors",
    "ForceField",
    "Explosion",
    "Highlight",
    "SelectionBox",
    "SelectionSphere",
    "SurfaceSelection",
    "BoxHandleAdornment",
    "SphereHandleAdornment",
    "CylinderHandleAdornment",
    "ConeHandleAdornment",
    "LineHandleAdornment",
    "PyramidHandleAdornment",
    "ParabolaAdornment",
    "ImageHandleAdornment",
    "ChorusSoundEffect",
    "AudioChorus",
    "CompressorSoundEffect",
    "AudioCompressor",
    "DistortionSoundEffect",
    "AudioDistortion",
    "EchoSoundEffect",
    "AudioEcho",
    "EqualizerSoundEffect",
    "AudioEqualizer",
    "FlangeSoundEffect",
    "AudioFlanger",
    "ReverbSoundEffect",
    "AudioReverb",
    "TremoloSoundEffect",
    "AudioTremolo",
    "AudioFader",
    "AudioLimiter",
    "AudioFilter",
    "DoubleConstrainedValue",
    "ManualWeld",
    "ManualGlue",
    "Glue",
    "Snap",
    "RigidConstraint",
    "CylindricalConstraint",
    "PlaneConstraint",
    "BlockMesh",
    "CylinderMesh",
    "SpecialMesh",
    "KeyframeSequence",
    "Keyframe",
    "KeyframeMarker",
    "NumberPose",
    "Pose",
    "CurveAnimation",
    "FloatCurve",
    "Vector3Curve",
    "RotationCurve",
    "EulerRotationCurve",
    "MarkerCurve",
    "ValueCurve",
    "NetworkSettings",
    "UnreliableRemoteEvent",
    "ColorGradingEffect",
    "IntConstrainedValue",
    "BodyForce",
    "BodyVelocity",
    "BodyAngularVelocity",
    "BodyPosition",
    "TextBox",
    "ImageButton",
    "ScrollingFrame",
    "UIListLayout",
    "UIGridLayout",
    "UICorner",
    "UIStroke",
    "UIPadding",
    "UIScale",
    "UIAspectRatioConstraint",
    "UIGradient",
    "UISizeConstraint",
    "UITextSizeConstraint",
    "BillboardGui",
    "SurfaceGui",
    "Sky",
    "Clouds",
    "DepthOfFieldEffect",
    "HumanoidDescription",
    "SurfaceAppearance",
    "Team",
    "Teams",
    "SoundService",
    "Terrain",
];
/// Full means complete for the native Purna class contract, not API parity.
pub fn support(name: &str) -> Support {
    if matches!(
        name,
        "Vehicle"
            | "Motor6D"
            | "SurfaceLight"
            | "BloomEffect"
            | "ColorCorrectionEffect"
            | "BlurEffect"
            | "SunRaysEffect"
            | "AnimationController"
    ) || PARTIAL.contains(&name)
    {
        return Support::Partial;
    }
    if NATIVE.contains(&name) {
        return Support::Full;
    }
    match API
        .classes
        .get(name)
        .and_then(|c| c["purna_support"].as_str())
    {
        Some("full") => Support::Full,
        Some("partial") => Support::Partial,
        _ => Support::Placeholder,
    }
}
#[derive(serde::Deserialize)]
pub struct Slider {
    pub property: String,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}
#[derive(serde::Deserialize)]
pub struct Layout {
    pub slider: Vec<Slider>,
    pub category_order: Vec<String>,
    pub collapsed: Vec<String>,
    pub hidden: Vec<String>,
    pub priority: Vec<String>,
    pub category_override: HashMap<String, String>,
}
pub static LAYOUT: LazyLock<Layout> =
    LazyLock::new(|| toml::from_str(include_str!("../../../data/config/properties.toml")).unwrap());
pub struct Catalog {
    pub classes: HashMap<String, Value>,
    pub enums: HashMap<String, Value>,
    defaults: Value,
    overrides: Value,
    icons: toml::Value,
}
fn index(text: &str, key: &str) -> HashMap<String, Value> {
    let mut data: Value = serde_json::from_str(text).unwrap();
    data[key]
        .as_array_mut()
        .unwrap()
        .drain(..)
        .map(|v| (v["name"].as_str().unwrap().to_owned(), v))
        .collect()
}
pub static API: LazyLock<Catalog> = LazyLock::new(|| Catalog {
    classes: index(include_str!("../../../data/schema/classes.json"), "classes"),
    enums: index(include_str!("../../../data/schema/enums.json"), "enums"),
    defaults: serde_json::from_str(include_str!("../../../data/schema/defaults.json")).unwrap(),
    overrides: serde_json::from_str(include_str!("../../../data/schema/default-overrides.json"))
        .unwrap(),
    icons: toml::from_str(include_str!("../../../data/theme/class_icons.toml")).unwrap(),
});
impl Catalog {
    fn lineage<'a>(&'a self, name: &str) -> impl Iterator<Item = &'a Value> {
        std::iter::successors(self.classes.get(name), |c| {
            self.classes.get(c["superclass"].as_str()?)
        })
        .take(self.classes.len())
    }
    pub fn is_a(&self, name: &str, base: &str) -> bool {
        self.lineage(name).any(|c| c["name"] == base)
    }
    pub fn member(&self, name: &str, key: &str) -> Option<&Value> {
        self.lineage(name)
            .find_map(|c| c["members"].as_array()?.iter().find(|m| m["name"] == key))
    }
    pub fn default_value(&self, name: &str, key: &str) -> Option<&Value> {
        self.lineage(name).find_map(|c| {
            let n = c["name"].as_str()?;
            self.overrides[n].get(key).or_else(|| {
                self.defaults["classes"][n]
                    .get(key)?
                    .as_object()?
                    .values()
                    .next()
            })
        })
    }
    pub fn icon(&self, name: &str) -> Option<&str> {
        let icons = &self.icons;
        icons["icon"]
            .as_array()?
            .iter()
            .find(|v| v["class"].as_str() == Some(name))
            .or_else(|| {
                icons["family"]
                    .as_array()?
                    .iter()
                    .find(|v| self.is_a(name, v["base"].as_str().unwrap_or_default()))
            })
            .unwrap_or(&icons["fallback"])["icon"]
            .as_str()
    }
}
#[test]
fn reflection() {
    assert_eq!(API.classes.len(), 955);
    assert_eq!(API.enums.len(), 664);
    assert!(API.is_a("Part", "BasePart"));
    assert!(API.member("Part", "Anchored").is_some());
    assert_eq!(API.default_value("Humanoid", "WalkSpeed").unwrap(), 16);
    assert!(API.icon("Part").is_some());
    assert!(LAYOUT.hidden.iter().any(|k| k == "Source"));
    assert_eq!(support("Animator"), Support::Partial);
    assert_eq!(support("VideoFrame"), Support::Placeholder);
}
