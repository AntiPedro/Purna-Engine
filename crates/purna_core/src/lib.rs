// Adapted from yuxbie/engine (Sentez Engine), owner's permission
//! Purna Engine core: the Instance tree (Roblox-style DataModel), services and typed properties.
//!
//! This crate is engine-agnostic: it holds the data model only.

use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;
pub mod games;
mod project;
pub mod schema;
mod starter;
pub mod templates;
pub use project::ProjectError;

/// Names of the top-level services shown in the Explorer, in display order.
pub const SERVICES: &[&str] = &[
    "Workspace",
    "Players",
    "Lighting",
    "ReplicatedFirst",
    "ReplicatedStorage",
    "ServerScriptService",
    "ServerStorage",
    "StarterGui",
    "StarterPack",
    "StarterPlayer",
    "Teams",
    "SoundService",
];

/// Errors produced by [`DataModel`] operations.
#[derive(Debug, Error, PartialEq)]
pub enum CoreError {
    /// The id does not refer to a live instance.
    #[error("instance {0:?} does not exist")]
    NoSuchInstance(InstanceId),
    /// Services and the root cannot be destroyed or reparented.
    #[error("services cannot be destroyed or moved")]
    ProtectedInstance,
    #[error("{parent:?} cannot contain {child:?}")]
    InvalidParent { parent: ClassName, child: ClassName },
    /// Reparenting would make an instance its own ancestor.
    #[error("cannot parent an instance to itself or its descendant")]
    Cycle,
    #[error("metadata names must contain 1–100 non-control characters")]
    InvalidKey,
    /// The class has no such property.
    #[error("class {class} has no property {name}")]
    NoSuchProperty { class: &'static str, name: String },
    /// The value type does not match the property type.
    #[error("property {0} expects a different value type")]
    TypeMismatch(String),
}

/// Handle to an instance inside a [`DataModel`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InstanceId(usize);

/// The class of an instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ClassName {
    DataModel,
    Workspace,
    Players,
    Lighting,
    ReplicatedFirst,
    ReplicatedStorage,
    ServerScriptService,
    ServerStorage,
    StarterGui,
    StarterPack,
    StarterPlayer,
    Teams,
    SoundService,
    LocalScript,
    Player,
    Frame,
    TextLabel,
    TextButton,
    ImageLabel,
    Folder,
    Model,
    Part,
    MeshPart,
    Humanoid,
    Attachment,
    SpawnLocation,
    Camera,
    Terrain,
    ScreenGui,
    Script,
    ModuleScript,
    Constraint,
    Vehicle,
    PointLight,
    SpotLight,
    WedgePart,
    CornerWedgePart,
    TrussPart,
    Seat,
    VehicleSeat,
    Tool,
    Accessory,
    HumanoidDescription,
    Animator,
    Animation,
    AnimationController,
    Sky,
    Atmosphere,
    BloomEffect,
    ColorCorrectionEffect,
    SunRaysEffect,
    DepthOfFieldEffect,
    BlurEffect,
    Clouds,
    WeldConstraint,
    Weld,
    Motor6D,
    HingeConstraint,
    BallSocketConstraint,
    PrismaticConstraint,
    SpringConstraint,
    RopeConstraint,
    RodConstraint,
    AlignPosition,
    AlignOrientation,
    LinearVelocity,
    AngularVelocity,
    VectorForce,
    Torque,
    IntValue,
    NumberValue,
    StringValue,
    BoolValue,
    ObjectValue,
    Color3Value,
    Vector3Value,
    CFrameValue,
    RemoteEvent,
    RemoteFunction,
    BindableEvent,
    BindableFunction,
    TextBox,
    ImageButton,
    ScrollingFrame,
    UIListLayout,
    UIGridLayout,
    UICorner,
    UIStroke,
    UIPadding,
    UIScale,
    UIAspectRatioConstraint,
    UIGradient,
    BillboardGui,
    SurfaceGui,
    SurfaceLight,
    ClickDetector,
    ProximityPrompt,
    Decal,
    Texture,
    SurfaceAppearance,
    ParticleEmitter,
    Beam,
    Trail,
    Fire,
    Smoke,
    Sparkles,
    Sound,
    SoundGroup,
}

impl ClassName {
    pub fn properties(self) -> impl Iterator<Item = &'static PropDef> {
        const COMMON: &[PropDef] = &[
            p(
                "PredictionMode",
                "Data",
                PropKind::Enum(&["Automatic", "Enabled", "Disabled"], 0),
            ),
            p("Archivable", "Behavior", PropKind::Bool(true)),
        ];
        COMMON.iter().chain(self.schema())
    }
    /// Classes users can insert from the Explorer context menu.
    pub const INSERTABLE: &'static [ClassName] = &[
        ClassName::Part,
        ClassName::MeshPart,
        ClassName::WedgePart,
        ClassName::CornerWedgePart,
        ClassName::TrussPart,
        ClassName::Seat,
        ClassName::VehicleSeat,
        ClassName::Tool,
        ClassName::Accessory,
        ClassName::HumanoidDescription,
        ClassName::Animator,
        ClassName::Animation,
        ClassName::AnimationController,
        ClassName::Sky,
        ClassName::Atmosphere,
        ClassName::BloomEffect,
        ClassName::ColorCorrectionEffect,
        ClassName::SunRaysEffect,
        ClassName::DepthOfFieldEffect,
        ClassName::BlurEffect,
        ClassName::Clouds,
        ClassName::WeldConstraint,
        ClassName::Weld,
        ClassName::Motor6D,
        ClassName::HingeConstraint,
        ClassName::BallSocketConstraint,
        ClassName::PrismaticConstraint,
        ClassName::SpringConstraint,
        ClassName::RopeConstraint,
        ClassName::RodConstraint,
        ClassName::AlignPosition,
        ClassName::AlignOrientation,
        ClassName::LinearVelocity,
        ClassName::AngularVelocity,
        ClassName::VectorForce,
        ClassName::Torque,
        ClassName::IntValue,
        ClassName::NumberValue,
        ClassName::StringValue,
        ClassName::BoolValue,
        ClassName::ObjectValue,
        ClassName::Color3Value,
        ClassName::Vector3Value,
        ClassName::CFrameValue,
        ClassName::RemoteEvent,
        ClassName::RemoteFunction,
        ClassName::BindableEvent,
        ClassName::BindableFunction,
        ClassName::TextBox,
        ClassName::ImageButton,
        ClassName::ScrollingFrame,
        ClassName::UIListLayout,
        ClassName::UIGridLayout,
        ClassName::UICorner,
        ClassName::UIStroke,
        ClassName::UIPadding,
        ClassName::UIScale,
        ClassName::UIAspectRatioConstraint,
        ClassName::UIGradient,
        ClassName::BillboardGui,
        ClassName::SurfaceGui,
        ClassName::SurfaceLight,
        ClassName::ClickDetector,
        ClassName::ProximityPrompt,
        ClassName::Decal,
        ClassName::Texture,
        ClassName::SurfaceAppearance,
        ClassName::ParticleEmitter,
        ClassName::Beam,
        ClassName::Trail,
        ClassName::Fire,
        ClassName::Smoke,
        ClassName::Sparkles,
        ClassName::Sound,
        ClassName::SoundGroup,
        ClassName::Attachment,
        ClassName::Constraint,
        ClassName::Vehicle,
        ClassName::PointLight,
        ClassName::SpotLight,
        ClassName::Humanoid,
        ClassName::Model,
        ClassName::Folder,
        ClassName::Script,
        ClassName::ModuleScript,
        ClassName::LocalScript,
        ClassName::Frame,
        ClassName::TextLabel,
        ClassName::TextButton,
        ClassName::ImageLabel,
        ClassName::SpawnLocation,
        ClassName::Camera,
        ClassName::ScreenGui,
    ];

    /// The class name as shown to users.
    pub fn name(self) -> &'static str {
        match self {
            ClassName::WedgePart => "WedgePart",
            ClassName::CornerWedgePart => "CornerWedgePart",
            ClassName::TrussPart => "TrussPart",
            ClassName::Seat => "Seat",
            ClassName::VehicleSeat => "VehicleSeat",
            ClassName::Tool => "Tool",
            ClassName::Accessory => "Accessory",
            ClassName::HumanoidDescription => "HumanoidDescription",
            ClassName::Animator => "Animator",
            ClassName::Animation => "Animation",
            ClassName::AnimationController => "AnimationController",
            ClassName::Sky => "Sky",
            ClassName::Atmosphere => "Atmosphere",
            ClassName::BloomEffect => "BloomEffect",
            ClassName::ColorCorrectionEffect => "ColorCorrectionEffect",
            ClassName::SunRaysEffect => "SunRaysEffect",
            ClassName::DepthOfFieldEffect => "DepthOfFieldEffect",
            ClassName::BlurEffect => "BlurEffect",
            ClassName::Clouds => "Clouds",
            ClassName::WeldConstraint => "WeldConstraint",
            ClassName::Weld => "Weld",
            ClassName::Motor6D => "Motor6D",
            ClassName::HingeConstraint => "HingeConstraint",
            ClassName::BallSocketConstraint => "BallSocketConstraint",
            ClassName::PrismaticConstraint => "PrismaticConstraint",
            ClassName::SpringConstraint => "SpringConstraint",
            ClassName::RopeConstraint => "RopeConstraint",
            ClassName::RodConstraint => "RodConstraint",
            ClassName::AlignPosition => "AlignPosition",
            ClassName::AlignOrientation => "AlignOrientation",
            ClassName::LinearVelocity => "LinearVelocity",
            ClassName::AngularVelocity => "AngularVelocity",
            ClassName::VectorForce => "VectorForce",
            ClassName::Torque => "Torque",
            ClassName::IntValue => "IntValue",
            ClassName::NumberValue => "NumberValue",
            ClassName::StringValue => "StringValue",
            ClassName::BoolValue => "BoolValue",
            ClassName::ObjectValue => "ObjectValue",
            ClassName::Color3Value => "Color3Value",
            ClassName::Vector3Value => "Vector3Value",
            ClassName::CFrameValue => "CFrameValue",
            ClassName::RemoteEvent => "RemoteEvent",
            ClassName::RemoteFunction => "RemoteFunction",
            ClassName::BindableEvent => "BindableEvent",
            ClassName::BindableFunction => "BindableFunction",
            ClassName::TextBox => "TextBox",
            ClassName::ImageButton => "ImageButton",
            ClassName::ScrollingFrame => "ScrollingFrame",
            ClassName::UIListLayout => "UIListLayout",
            ClassName::UIGridLayout => "UIGridLayout",
            ClassName::UICorner => "UICorner",
            ClassName::UIStroke => "UIStroke",
            ClassName::UIPadding => "UIPadding",
            ClassName::UIScale => "UIScale",
            ClassName::UIAspectRatioConstraint => "UIAspectRatioConstraint",
            ClassName::UIGradient => "UIGradient",
            ClassName::BillboardGui => "BillboardGui",
            ClassName::SurfaceGui => "SurfaceGui",
            ClassName::SurfaceLight => "SurfaceLight",
            ClassName::ClickDetector => "ClickDetector",
            ClassName::ProximityPrompt => "ProximityPrompt",
            ClassName::Decal => "Decal",
            ClassName::Texture => "Texture",
            ClassName::SurfaceAppearance => "SurfaceAppearance",
            ClassName::ParticleEmitter => "ParticleEmitter",
            ClassName::Beam => "Beam",
            ClassName::Trail => "Trail",
            ClassName::Fire => "Fire",
            ClassName::Smoke => "Smoke",
            ClassName::Sparkles => "Sparkles",
            ClassName::Sound => "Sound",
            ClassName::SoundGroup => "SoundGroup",
            ClassName::DataModel => "DataModel",
            ClassName::Workspace => "Workspace",
            ClassName::Players => "Players",
            ClassName::Lighting => "Lighting",
            ClassName::ReplicatedFirst => "ReplicatedFirst",
            ClassName::ReplicatedStorage => "ReplicatedStorage",
            ClassName::ServerScriptService => "ServerScriptService",
            ClassName::ServerStorage => "ServerStorage",
            ClassName::StarterGui => "StarterGui",
            ClassName::StarterPack => "StarterPack",
            ClassName::StarterPlayer => "StarterPlayer",
            ClassName::Teams => "Teams",
            ClassName::SoundService => "SoundService",
            ClassName::LocalScript => "LocalScript",
            ClassName::Player => "Player",
            ClassName::Frame => "Frame",
            ClassName::TextLabel => "TextLabel",
            ClassName::TextButton => "TextButton",
            ClassName::ImageLabel => "ImageLabel",
            ClassName::Folder => "Folder",
            ClassName::Model => "Model",
            ClassName::Part => "Part",
            ClassName::Humanoid => "Humanoid",
            ClassName::Attachment => "Attachment",
            ClassName::MeshPart => "MeshPart",
            ClassName::SpawnLocation => "SpawnLocation",
            ClassName::Camera => "Camera",
            ClassName::Terrain => "Terrain",
            ClassName::ScreenGui => "ScreenGui",
            ClassName::Script => "Script",
            ClassName::ModuleScript => "ModuleScript",
            ClassName::Constraint => "Constraint",
            ClassName::Vehicle => "Vehicle",
            ClassName::PointLight => "PointLight",
            ClassName::SpotLight => "SpotLight",
        }
    }

    /// Whether this class is a service (or the root) that cannot be destroyed.
    pub fn is_service(self) -> bool {
        matches!(
            self,
            ClassName::DataModel
                | ClassName::Workspace
                | ClassName::Players
                | ClassName::Lighting
                | ClassName::ReplicatedFirst
                | ClassName::ReplicatedStorage
                | ClassName::ServerScriptService
                | ClassName::ServerStorage
                | ClassName::StarterGui
                | ClassName::StarterPack
                | ClassName::StarterPlayer
                | ClassName::Teams
                | ClassName::SoundService
        )
    }

    /// Additional serialized classes without a complete runtime implementation.
    pub fn data_category(self) -> Option<&'static str> {
        use ClassName::*;
        match self {
            WedgePart | CornerWedgePart | TrussPart | Seat | VehicleSeat | Tool | Accessory => {
                Some("Parts")
            }
            HumanoidDescription | Animator | Animation | AnimationController => Some("Character"),
            Sky
            | Atmosphere
            | BloomEffect
            | ColorCorrectionEffect
            | SunRaysEffect
            | DepthOfFieldEffect
            | BlurEffect
            | Clouds => Some("Lighting"),
            WeldConstraint | Weld | Motor6D | HingeConstraint | BallSocketConstraint
            | PrismaticConstraint | SpringConstraint | RopeConstraint | RodConstraint
            | AlignPosition | AlignOrientation | LinearVelocity | AngularVelocity | VectorForce
            | Torque => Some("Physics"),
            IntValue | NumberValue | StringValue | BoolValue | ObjectValue | Color3Value
            | Vector3Value | CFrameValue => Some("Values"),
            RemoteEvent | RemoteFunction | BindableEvent | BindableFunction => Some("Events"),
            TextBox
            | ImageButton
            | ScrollingFrame
            | UIListLayout
            | UIGridLayout
            | UICorner
            | UIStroke
            | UIPadding
            | UIScale
            | UIAspectRatioConstraint
            | UIGradient => Some("GUI"),
            BillboardGui | SurfaceGui => Some("GUI"),
            SurfaceLight | ClickDetector | ProximityPrompt | Decal | Texture
            | SurfaceAppearance | ParticleEmitter | Beam | Trail | Fire | Smoke | Sparkles => {
                Some("Effects")
            }
            Sound | SoundGroup => Some("Sound"),
            _ => None,
        }
    }
    /// Public mutations cannot add services, or insert objects into leaf instances.
    pub fn accepts_child(self, child: Self) -> bool {
        use ClassName::*;
        match child {
            WedgePart | CornerWedgePart | TrussPart | Seat | VehicleSeat | Tool | Accessory => {
                return matches!(
                    self,
                    Workspace | Model | Folder | ReplicatedStorage | ServerStorage | StarterPack
                )
            }
            HumanoidDescription | Animator | Animation | AnimationController => {
                return matches!(self, Model | Humanoid | Folder | ReplicatedStorage)
            }
            Sky
            | Atmosphere
            | BloomEffect
            | ColorCorrectionEffect
            | SunRaysEffect
            | DepthOfFieldEffect
            | BlurEffect
            | Clouds => return matches!(self, Lighting | Terrain),
            WeldConstraint | Weld | Motor6D | HingeConstraint | BallSocketConstraint
            | PrismaticConstraint | SpringConstraint | RopeConstraint | RodConstraint
            | AlignPosition | AlignOrientation | LinearVelocity | AngularVelocity | VectorForce
            | Torque => {
                return matches!(
                    self,
                    Part | MeshPart | SpawnLocation | Attachment | Model | Folder
                )
            }
            IntValue | NumberValue | StringValue | BoolValue | ObjectValue | Color3Value
            | Vector3Value | CFrameValue => {
                return matches!(
                    self,
                    Workspace
                        | Folder
                        | Model
                        | Part
                        | MeshPart
                        | ReplicatedStorage
                        | ServerStorage
                        | ServerScriptService
                        | Player
                )
            }
            RemoteEvent | RemoteFunction | BindableEvent | BindableFunction => {
                return matches!(
                    self,
                    Workspace
                        | ReplicatedStorage
                        | ServerStorage
                        | Folder
                        | Model
                        | Part
                        | ServerScriptService
                )
            }
            TextBox
            | ImageButton
            | ScrollingFrame
            | UIListLayout
            | UIGridLayout
            | UICorner
            | UIStroke
            | UIPadding
            | UIScale
            | UIAspectRatioConstraint
            | UIGradient => {
                return matches!(
                    self,
                    ScreenGui
                        | Frame
                        | TextButton
                        | TextLabel
                        | ImageLabel
                        | ImageButton
                        | ScrollingFrame
                        | BillboardGui
                        | SurfaceGui
                        | TextBox
                )
            }
            BillboardGui | SurfaceGui => {
                return matches!(self, StarterGui | Part | MeshPart | SpawnLocation)
            }
            SurfaceLight | ClickDetector | ProximityPrompt | Decal | Texture
            | SurfaceAppearance | ParticleEmitter | Beam | Trail | Fire | Smoke | Sparkles => {
                return matches!(self, Part | MeshPart | Attachment | SpawnLocation)
            }
            Sound | SoundGroup => {
                return matches!(self, SoundService | Part | MeshPart | Folder | Workspace)
            }
            _ => {}
        }
        match self {
            Players => child == Player,
            StarterPlayer if child == Model => true,
            Player | StarterPlayer | Teams | SoundService => {
                matches!(child, Folder | Script | LocalScript | ModuleScript)
            }
            ScreenGui | Frame | TextLabel | TextButton | ImageLabel | TextBox | ImageButton
            | ScrollingFrame | BillboardGui | SurfaceGui => matches!(
                child,
                Frame
                    | TextLabel
                    | TextButton
                    | ImageLabel
                    | Folder
                    | Script
                    | LocalScript
                    | ModuleScript
            ),
            Model | Folder | Part | MeshPart if matches!(child, PointLight | SpotLight) => true,
            Model if child == Humanoid => true,
            Workspace => {
                !child.is_service()
                    && !matches!(
                        child,
                        Player
                            | Frame
                            | TextLabel
                            | TextButton
                            | ImageLabel
                            | ScreenGui
                            | Attachment
                            | Humanoid
                            | Constraint
                            | Vehicle
                    )
            }
            Model | Folder | ReplicatedStorage | ServerStorage | StarterPack => matches!(
                child,
                Model
                    | Folder
                    | Part
                    | MeshPart
                    | SpawnLocation
                    | Camera
                    | Script
                    | LocalScript
                    | ModuleScript
            ),
            StarterGui => matches!(
                child,
                ScreenGui | Folder | Script | LocalScript | ModuleScript
            ),
            ServerScriptService | ReplicatedFirst => {
                matches!(child, Folder | Script | LocalScript | ModuleScript)
            }
            Part | MeshPart => matches!(
                child,
                Script | LocalScript | ModuleScript | Attachment | Humanoid | Vehicle
            ),
            SpawnLocation => matches!(child, Script | LocalScript | ModuleScript | Attachment),
            Attachment => child == Constraint,
            Humanoid | Constraint | Vehicle | PointLight | SpotLight => false,
            DataModel | Camera | Terrain | Script | LocalScript | ModuleScript | Lighting => false,
            _ => false,
        }
    }

    /// The editable properties of this class, in display order.
    pub fn schema(self) -> &'static [PropDef] {
        match self {
            ClassName::NumberValue => {
                const PROPS: &[PropDef] = &[p("Value", "Data", PropKind::Number(0.))];
                PROPS
            }
            ClassName::IntValue => {
                const PROPS: &[PropDef] = &[p("Value", "Data", PropKind::Number(0.))];
                PROPS
            }
            ClassName::BoolValue => {
                const PROPS: &[PropDef] = &[p("Value", "Data", PropKind::Bool(false))];
                PROPS
            }
            ClassName::StringValue => {
                const PROPS: &[PropDef] = &[p("Value", "Data", PropKind::Text(""))];
                PROPS
            }
            ClassName::Color3Value => {
                const PROPS: &[PropDef] = &[p("Value", "Data", PropKind::Color3([1.; 3]))];
                PROPS
            }
            ClassName::Vector3Value => {
                const PROPS: &[PropDef] = &[p("Value", "Data", PropKind::Vector3([0.; 3]))];
                PROPS
            }
            ClassName::Part | ClassName::MeshPart => PART_PROPS,
            ClassName::SpawnLocation => SPAWN_PROPS,
            ClassName::Humanoid => HUMANOID_PROPS,
            ClassName::Attachment => ATTACHMENT_PROPS,
            ClassName::Camera => CAMERA_PROPS,
            ClassName::ScreenGui
            | ClassName::Frame
            | ClassName::TextLabel
            | ClassName::TextButton
            | ClassName::ImageLabel => GUI_PROPS,
            ClassName::Script | ClassName::LocalScript => SCRIPT_PROPS,
            ClassName::ModuleScript => MODULE_PROPS,
            ClassName::Constraint => CONSTRAINT_PROPS,
            ClassName::Vehicle => VEHICLE_PROPS,
            ClassName::Lighting => LIGHTING_PROPS,
            ClassName::PointLight | ClassName::SpotLight => LOCAL_LIGHT,
            ClassName::StarterPlayer => RIG_PROPS,
            _ => &[],
        }
    }
}

/// Type (and default) of a property.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PropKind {
    Bool(bool),
    Number(f64),
    Text(&'static str),
    Vector3([f32; 3]),
    Color3([f32; 3]),
    /// Options and the default option index.
    Enum(&'static [&'static str], usize),
}

/// A property definition: the single source of truth the Properties panel is generated from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropDef {
    pub name: &'static str,
    pub category: &'static str,
    pub kind: PropKind,
}

impl PropDef {
    /// The default value for this property.
    pub fn default_value(&self) -> Value {
        match self.kind {
            PropKind::Bool(b) => Value::Bool(b),
            PropKind::Number(n) => Value::Number(n),
            PropKind::Text(s) => Value::Text(s.to_owned()),
            PropKind::Vector3(v) => Value::Vector3(v),
            PropKind::Color3(c) => Value::Color3(c),
            PropKind::Enum(_, i) => Value::Enum(i),
        }
    }

    fn accepts(&self, v: &Value) -> bool {
        match v {
            Value::Number(n) if !(*n as f32).is_finite() => return false,
            Value::Vector3(a) | Value::Color3(a) if !a.iter().all(|n| n.is_finite()) => {
                return false
            }
            _ => (),
        }
        match (&self.kind, v) {
            (PropKind::Bool(_), Value::Bool(_))
            | (PropKind::Number(_), Value::Number(_))
            | (PropKind::Text(_), Value::Text(_))
            | (PropKind::Vector3(_), Value::Vector3(_))
            | (PropKind::Color3(_), Value::Color3(_)) => true,
            (PropKind::Enum(opts, _), Value::Enum(i)) => *i < opts.len(),
            _ => false,
        }
    }
}

/// A property value.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Value {
    Bool(bool),
    Number(f64),
    Text(String),
    Vector3([f32; 3]),
    Color3([f32; 3]),
    /// Index into the property's option list.
    Enum(usize),
}

pub const MATERIALS: &[&str] = &[
    "Plastic",
    "Wood",
    "Metal",
    "Concrete",
    "Grass",
    "Glass",
    "Neon",
    "Brick",
    "Marble",
    "Asphalt",
    "Basalt",
    "Cardboard",
    "Carpet",
    "CeramicTiles",
    "ClayRoofTiles",
    "Cobblestone",
    "CorrodedMetal",
    "CrackedLava",
    "DiamondPlate",
    "Fabric",
    "Foil",
    "Glacier",
    "Granite",
    "Ground",
    "Ice",
    "LeafyGrass",
    "Leather",
    "Limestone",
    "Mud",
    "Pavement",
    "Pebble",
    "Plaster",
    "Rock",
    "RoofShingles",
    "Rubber",
    "Salt",
    "Sand",
    "Sandstone",
    "Slate",
    "Snow",
    "WoodPlanks",
];
const SHAPES: &[&str] = &["Block", "Sphere", "Cylinder", "Wedge", "CornerWedge"];

const fn p(name: &'static str, category: &'static str, kind: PropKind) -> PropDef {
    PropDef {
        name,
        category,
        kind,
    }
}

const PART_PROPS: &[PropDef] = &[
    p("CastShadow", "Appearance", PropKind::Bool(true)),
    p("Color", "Appearance", PropKind::Color3([0.63, 0.65, 0.68])),
    p("Material", "Appearance", PropKind::Enum(MATERIALS, 0)),
    p("Transparency", "Appearance", PropKind::Number(0.0)),
    p("Position", "Transform", PropKind::Vector3([0.0, 0.6, 0.0])),
    p("Rotation", "Transform", PropKind::Vector3([0.0, 0.0, 0.0])),
    p("Size", "Transform", PropKind::Vector3([4.0, 1.0, 2.0])),
    p("Shape", "Data", PropKind::Enum(SHAPES, 0)),
    p("Visible", "Appearance", PropKind::Bool(true)),
    p("Locked", "Behavior", PropKind::Bool(false)),
    p("Anchored", "Behavior", PropKind::Bool(false)),
    p("CanCollide", "Behavior", PropKind::Bool(true)),
    p("CanTouch", "Behavior", PropKind::Bool(true)),
    p("CollisionGroup", "Collision", PropKind::Text("Default")),
    p("CanQuery", "Collision", PropKind::Bool(true)),
    p("UseMaterialPhysics", "Physics", PropKind::Bool(false)),
    p("Massless", "Physics", PropKind::Bool(false)),
    p("Density", "Physics", PropKind::Number(1.0)),
    p("Friction", "Physics", PropKind::Number(0.5)),
    p("Elasticity", "Physics", PropKind::Number(0.0)),
    p(
        "AssemblyLinearVelocity",
        "Physics",
        PropKind::Vector3([0.0; 3]),
    ),
    p(
        "AssemblyAngularVelocity",
        "Physics",
        PropKind::Vector3([0.0; 3]),
    ),
];
const HUMANOID_PROPS: &[PropDef] = &[
    p("MoveDirection", "Character", PropKind::Vector3([0.; 3])),
    p("Jump", "Character", PropKind::Bool(false)),
    p("Sprinting", "Character", PropKind::Bool(false)),
    p("Crouching", "Character", PropKind::Bool(false)),
    p("Health", "Character", PropKind::Number(100.)),
    p("WalkSpeed", "Character", PropKind::Number(16.)),
    p("JumpPower", "Character", PropKind::Number(32.)),
];
const ATTACHMENT_PROPS: &[PropDef] = &[p("Position", "Transform", PropKind::Vector3([0.; 3]))];
const SPAWN_PROPS: &[PropDef] = &[
    p("Visible", "Appearance", PropKind::Bool(true)),
    p("Locked", "Behavior", PropKind::Bool(false)),
    p("Position", "Transform", PropKind::Vector3([0.0, 0.6, 0.0])),
    p("Size", "Transform", PropKind::Vector3([6.0, 1.0, 6.0])),
    p("Enabled", "Behavior", PropKind::Bool(true)),
];
const CAMERA_PROPS: &[PropDef] = &[
    p("Position", "Transform", PropKind::Vector3([0.; 3])),
    p("Rotation", "Transform", PropKind::Vector3([0.; 3])),
    p("FieldOfView", "Camera", PropKind::Number(70.0)),
];
const GUI_PROPS: &[PropDef] = &[
    p("Text", "Appearance", PropKind::Text("")),
    p("Enabled", "Behavior", PropKind::Bool(true)),
];
const CONSTRAINT_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Target", "Joint", PropKind::Text("")),
    p(
        "Kind",
        "Joint",
        PropKind::Enum(
            &[
                "Weld",
                "BallSocket",
                "Hinge",
                "Prismatic",
                "Rope",
                "Spring",
                "Rod",
            ],
            0,
        ),
    ),
    p("Axis", "Joint", PropKind::Vector3([1., 0., 0.])),
    p("Length", "Joint", PropKind::Number(4.)),
    p("Stiffness", "Joint", PropKind::Number(150.)),
    p("Damping", "Joint", PropKind::Number(12.)),
];
const VEHICLE_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("WheelRadius", "Suspension", PropKind::Number(0.55)),
    p("Travel", "Suspension", PropKind::Number(0.6)),
    p("Force", "Drive", PropKind::Number(0.)),
    p("Steer", "Drive", PropKind::Number(0.)),
    p("Brake", "Drive", PropKind::Number(0.)),
];
const MODULE_PROPS: &[PropDef] = &[p("Source", "Data", PropKind::Text("return {}"))];
const RIG_PROPS: &[PropDef] = &[
    p("WalkSpeed", "Character", PropKind::Number(16.)),
    p("JumpPower", "Character", PropKind::Number(32.)),
];
const SCRIPT_PROPS: &[PropDef] = &[
    p("Disabled", "Behavior", PropKind::Bool(false)),
    p(
        "RunContext",
        "Behavior",
        PropKind::Enum(&["Automatic", "Server", "Client"], 0),
    ),
    p("Source", "Data", PropKind::Text("print(\"Hello, Purna!\")")),
];
const LOCAL_LIGHT: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Position", "Transform", PropKind::Vector3([0., 5., 0.])),
    p("Rotation", "Transform", PropKind::Vector3([-90., 0., 0.])),
    p("Brightness", "Light", PropKind::Number(3.)),
    p("Range", "Light", PropKind::Number(16.)),
    p("Angle", "Light", PropKind::Number(60.)),
    p("Color", "Light", PropKind::Color3([1., 0.91, 0.75])),
];
const LIGHTING_PROPS: &[PropDef] = &[
    p("ShadowSoftness", "Appearance", PropKind::Number(0.6)),
    p("Brightness", "Appearance", PropKind::Number(2.0)),
    p("ClockTime", "Appearance", PropKind::Number(14.0)),
    p(
        "Ambient",
        "Appearance",
        PropKind::Color3([0.27, 0.27, 0.27]),
    ),
    p("FogEnd", "Appearance", PropKind::Number(100_000.0)),
];

#[derive(Clone, Debug, PartialEq)]
struct Node {
    mesh: Option<Geometry>,
    class: ClassName,
    name: String,
    parent: Option<InstanceId>,
    children: Vec<InstanceId>,
    attributes: BTreeMap<String, Value>,
    tags: BTreeSet<String>,
    props: BTreeMap<&'static str, Value>,
}

/// The tree of all instances (Roblox `game`).
#[derive(Clone, Debug)]
pub struct DataModel {
    nodes: Vec<Option<Node>>,
    revision: u64,
    tree_revision: u64,
    changes: std::collections::VecDeque<(u64, InstanceId)>,
    versions: Vec<u64>,
    journal: Option<BTreeMap<usize, Option<Node>>>,
}

impl Default for DataModel {
    fn default() -> Self {
        Self::new()
    }
}

impl DataModel {
    /// Creates a model with all services plus a default Baseplate, SpawnLocation, Camera and Terrain.
    pub fn new() -> Self {
        let mut m = DataModel {
            nodes: Vec::new(),
            revision: 0,
            tree_revision: 0,
            versions: Vec::new(),
            changes: Default::default(),
            journal: None,
        };
        let root = m.alloc(ClassName::DataModel, "game", None);
        for class in [
            ClassName::Workspace,
            ClassName::Players,
            ClassName::Lighting,
            ClassName::ReplicatedFirst,
            ClassName::ReplicatedStorage,
            ClassName::ServerScriptService,
            ClassName::ServerStorage,
            ClassName::StarterGui,
            ClassName::StarterPack,
            ClassName::StarterPlayer,
            ClassName::Teams,
            ClassName::SoundService,
        ] {
            m.alloc(class, class.name(), Some(root));
        }
        let ws = m.service(ClassName::Workspace);
        for class in [
            ClassName::Camera,
            ClassName::Terrain,
            ClassName::SpawnLocation,
        ] {
            let _ = m.create(class, ws);
        }
        if let Ok(base) = m.create(ClassName::Part, ws) {
            let _ = m.set_name(base, "Baseplate");
            let _ = m.set_property(base, "Size", Value::Vector3([512.0, 20.0, 512.0]));
            let _ = m.set_property(base, "Position", Value::Vector3([0.0, -10.0, 0.0]));
            let _ = m.set_property(base, "Anchored", Value::Bool(true));
        }
        let sss = m.service(ClassName::ServerScriptService);
        let _ = m.create(ClassName::Script, sss);
        starter::install(&mut m);
        m
    }

    /// Globally unique change token, safe across snapshots and project swaps.
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// Hierarchy or name change token, independent of motion.
    pub fn tree_revision(&self) -> u64 {
        self.tree_revision
    }
    /// Last mutation of this arena slot (including deletion).
    pub fn version(&self, id: InstanceId) -> Option<u64> {
        self.versions.get(id.0).copied()
    }
    /// Unique slots changed after a consumer token. None requires a full resync
    /// (history overflow or a different snapshot lineage).
    pub fn changed_since(&self, token: u64) -> Option<BTreeSet<InstanceId>> {
        let start = self.changes.binary_search_by_key(&token, |e| e.0).ok()?;
        Some(self.changes.range(start + 1..).map(|e| e.1).collect())
    }
    fn touch(&mut self, id: InstanceId, structure: bool) {
        use std::sync::atomic::{AtomicU64, Ordering};
        static CLOCK: AtomicU64 = AtomicU64::new(1);
        if let Some(log) = &mut self.journal {
            log.entry(id.0)
                .or_insert_with(|| self.nodes.get(id.0).cloned().flatten());
        }
        self.revision = CLOCK.fetch_add(1, Ordering::Relaxed);
        if structure {
            self.tree_revision = self.revision;
        }
        if self.versions.len() <= id.0 {
            self.versions.resize(id.0 + 1, 0);
        }
        self.versions[id.0] = self.revision;
        if self.changes.len() == 16384 {
            self.changes.pop_front();
        }
        self.changes.push_back((self.revision, id));
    }
    /// Begin a reversible edit; repeated calls during drag keep the original state.
    pub fn begin_edit(&mut self) {
        self.journal.get_or_insert_with(BTreeMap::new);
    }
    /// Return only slots changed since begin_edit.
    pub fn end_edit(&mut self) -> Patch {
        Patch(
            self.journal
                .take()
                .unwrap_or_default()
                .into_iter()
                .filter(|(i, old)| self.nodes.get(*i).and_then(Option::as_ref) != old.as_ref())
                .collect(),
        )
    }
    fn alloc(&mut self, class: ClassName, name: &str, parent: Option<InstanceId>) -> InstanceId {
        let id = InstanceId(self.nodes.len());
        let props = class
            .properties()
            .map(|d| (d.name, d.default_value()))
            .collect();
        self.touch(id, true);
        if let Some(p) = parent {
            self.touch(p, true);
        }
        self.nodes.push(Some(Node {
            mesh: None,
            class,
            name: name.to_owned(),
            parent,
            children: Vec::new(),
            attributes: BTreeMap::new(),
            tags: BTreeSet::new(),
            props,
        }));
        if let Some(Some(pn)) = parent.and_then(|p| self.nodes.get_mut(p.0)) {
            pn.children.push(id);
        }
        id
    }

    fn node(&self, id: InstanceId) -> Result<&Node, CoreError> {
        self.nodes
            .get(id.0)
            .and_then(Option::as_ref)
            .ok_or(CoreError::NoSuchInstance(id))
    }

    fn node_mut(&mut self, id: InstanceId) -> Result<&mut Node, CoreError> {
        if id.0 < self.nodes.len() {
            self.touch(id, false);
        }
        self.nodes
            .get_mut(id.0)
            .and_then(Option::as_mut)
            .ok_or(CoreError::NoSuchInstance(id))
    }

    /// The root (`game`).
    pub fn root(&self) -> InstanceId {
        InstanceId(0)
    }

    /// Finds the service instance of the given class.
    ///
    /// # Panics
    /// Panics if `class` is not a service (programmer error).
    pub fn service(&self, class: ClassName) -> InstanceId {
        assert!(class.is_service(), "{} is not a service", class.name());
        self.children(self.root())
            .iter()
            .copied()
            .find(|c| self.class(*c) == Some(class))
            .expect("all services are created in DataModel::new")
    }

    /// Creates a new instance with default properties under `parent`.
    pub fn create(
        &mut self,
        class: ClassName,
        parent: InstanceId,
    ) -> Result<InstanceId, CoreError> {
        self.validate_parent(class, parent)?;
        Ok(self.alloc(class, class.name(), Some(parent)))
    }

    fn validate_parent(&self, child: ClassName, id: InstanceId) -> Result<(), CoreError> {
        let parent = self.node(id)?.class;
        if !parent.accepts_child(child) {
            return Err(CoreError::InvalidParent { parent, child });
        }
        Ok(())
    }

    pub fn child(&self, id: InstanceId, name: &str) -> Option<InstanceId> {
        self.children(id)
            .iter()
            .copied()
            .find(|&i| self.name(i) == Some(name))
    }
    /// Clone a detached subtree, skipping non-archivable descendants.
    pub fn clone_tree(&mut self, id: InstanceId) -> Result<InstanceId, CoreError> {
        let original = self.node(id)?;
        if original.class.is_service()
            || self.property(id, "Archivable") == Some(&Value::Bool(false))
        {
            return Err(CoreError::ProtectedInstance);
        }
        let root = InstanceId(self.nodes.len());
        let mut queue = vec![(id, None)];
        while let Some((source, parent)) = queue.pop() {
            let mut node = self.node(source)?.clone();
            let next = InstanceId(self.nodes.len());
            if let Some(p) = parent {
                self.node_mut(p)?.children.push(next);
            }
            for child in node.children.drain(..).rev() {
                if self.property(child, "Archivable") != Some(&Value::Bool(false)) {
                    queue.push((child, Some(next)));
                }
            }
            node.parent = parent;
            self.touch(next, true);
            self.nodes.push(Some(node));
        }
        Ok(root)
    }
    /// Destroys an instance and all its descendants.
    pub fn destroy(&mut self, id: InstanceId) -> Result<(), CoreError> {
        let node = self.node(id)?;
        if node.class.is_service() {
            return Err(CoreError::ProtectedInstance);
        }
        if let Some(parent) = node.parent {
            self.node_mut(parent)?.children.retain(|c| *c != id);
        }
        let mut stack = vec![id];
        while let Some(cur) = stack.pop() {
            self.touch(cur, true);
            if let Some(n) = self.nodes.get_mut(cur.0).and_then(Option::take) {
                stack.extend(n.children);
            }
        }
        Ok(())
    }

    /// Moves `id` under `new_parent`.
    pub fn reparent(&mut self, id: InstanceId, new_parent: InstanceId) -> Result<(), CoreError> {
        if self.node(id)?.class.is_service() {
            return Err(CoreError::ProtectedInstance);
        }
        self.validate_parent(self.node(id)?.class, new_parent)?;
        let mut cur = Some(new_parent);
        while let Some(c) = cur {
            if c == id {
                return Err(CoreError::Cycle);
            }
            cur = self.node(c)?.parent;
        }
        if let Some(old) = self.node(id)?.parent {
            self.node_mut(old)?.children.retain(|c| *c != id);
        }
        self.node_mut(new_parent)?.children.push(id);
        self.node_mut(id)?.parent = Some(new_parent);
        self.tree_revision = self.revision;
        Ok(())
    }

    /// Children in order (empty for unknown ids).
    pub fn children(&self, id: InstanceId) -> &[InstanceId] {
        self.node(id).map(|n| n.children.as_slice()).unwrap_or(&[])
    }

    /// Parent of `id`.
    pub fn parent(&self, id: InstanceId) -> Option<InstanceId> {
        self.node(id).ok().and_then(|n| n.parent)
    }

    /// Class of `id`.
    pub fn class(&self, id: InstanceId) -> Option<ClassName> {
        self.node(id).ok().map(|n| n.class)
    }

    /// Name of `id`.
    pub fn name(&self, id: InstanceId) -> Option<&str> {
        self.node(id).ok().map(|n| n.name.as_str())
    }

    /// Renames an instance.
    pub fn set_name(&mut self, id: InstanceId, name: &str) -> Result<(), CoreError> {
        self.node_mut(id)?.name = name.to_owned();
        self.tree_revision = self.revision;
        Ok(())
    }

    pub fn attributes(&self, id: InstanceId) -> Result<&BTreeMap<String, Value>, CoreError> {
        Ok(&self.node(id)?.attributes)
    }
    pub fn tags(&self, id: InstanceId) -> Result<&BTreeSet<String>, CoreError> {
        Ok(&self.node(id)?.tags)
    }

    fn metadata_key(key: &str) -> Result<&str, CoreError> {
        let key = key.trim();
        if key.is_empty() || key.chars().count() > 100 || key.chars().any(char::is_control) {
            return Err(CoreError::InvalidKey);
        }
        Ok(key)
    }
    /// Passing None removes the attribute.
    pub fn set_attribute(
        &mut self,
        id: InstanceId,
        key: &str,
        value: Option<Value>,
    ) -> Result<(), CoreError> {
        let key = Self::metadata_key(key)?;
        let attributes = &mut self.node_mut(id)?.attributes;
        if let Some(value) = value {
            attributes.insert(key.to_owned(), value);
        } else {
            attributes.remove(key);
        }
        Ok(())
    }
    pub fn set_tag(&mut self, id: InstanceId, key: &str, active: bool) -> Result<(), CoreError> {
        let key = Self::metadata_key(key)?;
        let tags = &mut self.node_mut(id)?.tags;
        if active {
            tags.insert(key.to_owned());
        } else {
            tags.remove(key);
        }
        Ok(())
    }
    pub fn tagged(&self, key: &str) -> Vec<InstanceId> {
        self.nodes
            .iter()
            .enumerate()
            .filter_map(|(i, node)| node.as_ref()?.tags.contains(key).then_some(InstanceId(i)))
            .collect()
    }

    /// Reads a property.
    pub fn property(&self, id: InstanceId, name: &str) -> Option<&Value> {
        self.node(id).ok().and_then(|n| n.props.get(name))
    }

    /// Writes a property after checking name and type against the class schema.
    pub fn set_property(
        &mut self,
        id: InstanceId,
        name: &str,
        value: Value,
    ) -> Result<(), CoreError> {
        if self.property(id, name) == Some(&value) {
            return Ok(());
        }
        let node = self.node(id)?;
        let def = node
            .class
            .properties()
            .find(|d| d.name == name)
            .ok_or_else(|| CoreError::NoSuchProperty {
                class: node.class.name(),
                name: name.to_owned(),
            })?;
        if !def.accepts(&value) {
            return Err(CoreError::TypeMismatch(name.to_owned()));
        }
        self.node_mut(id)?.props.insert(def.name, value);
        Ok(())
    }

    /// Number of live instances (including the root).
    pub fn len(&self) -> usize {
        self.nodes.iter().flatten().count()
    }

    /// Always false: the root and services always exist.
    pub fn is_empty(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn services_exist_in_order() {
        let m = DataModel::new();
        let names: Vec<_> = m
            .children(m.root())
            .iter()
            .filter_map(|c| m.name(*c))
            .collect();
        assert_eq!(names, SERVICES);
    }

    #[test]
    fn default_workspace_content() {
        let m = DataModel::new();
        let ws = m.service(ClassName::Workspace);
        let names: Vec<_> = m.children(ws).iter().filter_map(|c| m.name(*c)).collect();
        assert_eq!(names, ["Camera", "Terrain", "SpawnLocation", "Baseplate"]);
    }

    #[test]
    fn destroy_removes_descendants_and_protects_services() {
        let mut m = DataModel::new();
        let ws = m.service(ClassName::Workspace);
        let model = m.create(ClassName::Model, ws).unwrap();
        let part = m.create(ClassName::Part, model).unwrap();
        m.destroy(model).unwrap();
        assert_eq!(m.class(part), None);
        assert_eq!(m.destroy(ws), Err(CoreError::ProtectedInstance));
    }

    #[test]
    fn tags_are_unique_and_removed_with_descendants() {
        let mut m = DataModel::new();
        let folder = m
            .create(ClassName::Folder, m.service(ClassName::Workspace))
            .unwrap();
        let id = m.create(ClassName::Part, folder).unwrap();
        m.set_tag(id, "Goal", true).unwrap();
        m.set_tag(id, " Goal ", true).unwrap();
        assert_eq!(m.tagged("Goal"), [id]);
        assert_eq!(m.set_tag(id, "  ", true), Err(CoreError::InvalidKey));
        m.destroy(folder).unwrap();
        assert!(m.tagged("Goal").is_empty());
    }

    #[test]
    fn session_copy_is_independent() {
        let model = DataModel::new();
        let mut session = model.clone();
        let gui = session
            .create(ClassName::ScreenGui, session.service(ClassName::StarterGui))
            .unwrap();
        assert_eq!(session.property(gui, "Enabled"), Some(&Value::Bool(true)));
        assert_eq!(model.class(gui), None);
    }

    #[test]
    fn invalid_parents_leave_tree_intact() {
        use ClassName::*;
        let mut m = crate::DataModel::new();
        let ws = m.service(Workspace);
        let script = m.create(Script, ws).unwrap();
        let part = m.create(Part, ws).unwrap();
        let before = m.children(ws).to_vec();
        let count = m.len();
        for &child in ClassName::INSERTABLE {
            assert_eq!(
                m.create(child, script),
                Err(CoreError::InvalidParent {
                    parent: Script,
                    child
                })
            );
        }
        assert!(m.reparent(part, script).is_err());
        assert!(m.create(Workspace, ws).is_err());
        assert!(m.create(Folder, m.root()).is_err());
        assert_eq!(m.children(ws), before);
        assert_eq!(m.parent(part), Some(ws));
        assert_eq!(m.len(), count);
    }

    #[test]
    fn reparent_rejects_cycles() {
        let mut m = DataModel::new();
        let ws = m.service(ClassName::Workspace);
        let a = m.create(ClassName::Model, ws).unwrap();
        let b = m.create(ClassName::Model, a).unwrap();
        assert_eq!(m.reparent(a, b), Err(CoreError::Cycle));
        m.reparent(b, ws).unwrap();
        assert_eq!(m.parent(b), Some(ws));
        assert!(!m.children(a).contains(&b));
    }

    #[test]
    fn properties_are_validated_against_schema() {
        let mut m = DataModel::new();
        let ws = m.service(ClassName::Workspace);
        let part = m.create(ClassName::Part, ws).unwrap();
        assert_eq!(
            m.property(part, "Size"),
            Some(&Value::Vector3([4.0, 1.0, 2.0]))
        );
        m.set_property(part, "Anchored", Value::Bool(true)).unwrap();
        assert_eq!(
            m.set_property(part, "Anchored", Value::Number(1.0)),
            Err(CoreError::TypeMismatch("Anchored".into()))
        );
        assert!(matches!(
            m.set_property(part, "Nope", Value::Bool(true)),
            Err(CoreError::NoSuchProperty { .. })
        ));
        assert_eq!(
            m.set_property(part, "Material", Value::Enum(99)),
            Err(CoreError::TypeMismatch("Material".into()))
        );
    }
}

/// A reversible command stores only touched arena slots, including parent links.
pub struct Patch(Vec<(usize, Option<Node>)>);
impl Patch {
    pub fn between(before: DataModel, after: &DataModel) -> Self {
        let n = before.nodes.len().max(after.nodes.len());
        Self(
            before
                .nodes
                .into_iter()
                .chain(std::iter::repeat_with(|| None))
                .take(n)
                .enumerate()
                .filter(|(i, v)| v.as_ref() != after.nodes.get(*i).and_then(Option::as_ref))
                .collect(),
        )
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn apply(&mut self, d: &mut DataModel) {
        for (i, old) in &mut self.0 {
            if *i >= d.nodes.len() {
                d.nodes.resize(*i + 1, None)
            }
            d.touch(InstanceId(*i), true);
            std::mem::swap(old, &mut d.nodes[*i]);
        }
    }
}
impl DataModel {
    pub fn locked(&self, id: InstanceId) -> bool {
        self.property(id, "Locked") == Some(&Value::Bool(true))
            || self.parent(id).is_some_and(|p| self.locked(p))
    }
    pub fn protected_tree(&self, id: InstanceId) -> bool {
        self.locked(id) || self.children(id).iter().any(|&i| self.protected_tree(i))
    }
    pub fn place_new(&mut self, id: InstanceId) {
        if !matches!(self.class(id), Some(ClassName::Part | ClassName::MeshPart)) {
            return;
        }
        let Some(Value::Vector3(size)) = self.property(id, "Size").cloned() else {
            return;
        };
        let _ = self.set_property(id, "Position", Value::Vector3([0., size[1] * 0.5, 0.]));
    }
}
#[test]
fn patch_roundtrip() {
    let mut d = DataModel::new();
    let before = d.clone();
    let id = d
        .create(ClassName::Part, d.service(ClassName::Workspace))
        .unwrap();
    d.place_new(id);
    let mut patch = Patch::between(before.clone(), &d);
    patch.apply(&mut d);
    assert_eq!(d.to_purna().unwrap(), before.to_purna().unwrap());
    patch.apply(&mut d);
    assert_eq!(
        d.property(id, "Position"),
        Some(&Value::Vector3([0., 0.5, 0.]))
    );
}

pub type Geometry = std::sync::Arc<Vec<[f32; 3]>>;
impl DataModel {
    pub fn geometry(&self, id: InstanceId) -> Option<&Geometry> {
        self.node(id).ok()?.mesh.as_ref()
    }
    pub fn set_geometry(&mut self, id: InstanceId, v: Geometry) -> Result<(), CoreError> {
        if self.class(id) != Some(ClassName::MeshPart)
            || v.len() > 300000
            || v.is_empty()
            || !v.len().is_multiple_of(3)
            || !v.iter().flatten().all(|x| x.is_finite())
        {
            return Err(CoreError::TypeMismatch("MeshPart vertices".into()));
        }
        self.node_mut(id)?.mesh = Some(v);
        Ok(())
    }
}
#[test]
fn mesh_roundtrip() {
    let mut d = DataModel::new();
    let id = d
        .create(ClassName::MeshPart, d.service(ClassName::Workspace))
        .unwrap();
    d.set_geometry(id, vec![[0.; 3]; 3].into()).unwrap();
    let s = d.to_purna().unwrap();
    assert_eq!(DataModel::from_purna(&s).unwrap().to_purna().unwrap(), s);
}

#[test]
fn journal_is_sparse_and_reversible() -> Result<(), CoreError> {
    let mut m = DataModel::new();
    let ws = m.service(ClassName::Workspace);
    m.begin_edit();
    let id = m.create(ClassName::Part, ws)?;
    let tree = m.tree_revision();
    m.set_name(id, "sample")?;
    assert_ne!(tree, m.tree_revision());
    let mut patch = m.end_edit();
    assert_eq!(patch.0.len(), 2);
    patch.apply(&mut m);
    assert_eq!(m.child(ws, "sample"), None);
    patch.apply(&mut m);
    assert_eq!(m.child(ws, "sample"), Some(id));
    let rev = m.revision();
    m.begin_edit();
    m.set_property(id, "Position", Value::Vector3([3.; 3]))?;
    assert_ne!(m.revision(), rev);
    assert_eq!(m.end_edit().0.len(), 1);
    Ok(())
}

/// Detached clipboard snapshot independent of live arena slot indices.
pub struct Subtree(Vec<(usize, Node)>);
impl DataModel {
    /// Copy an archivable subtree in parent-before-child order.
    pub fn copy_subtree(&self, id: InstanceId) -> Result<Subtree, CoreError> {
        if self.node(id)?.class.is_service()
            || self.property(id, "Archivable") == Some(&Value::Bool(false))
        {
            return Err(CoreError::ProtectedInstance);
        }
        let mut stack = vec![(id, 0)];
        let mut rows = Vec::new();
        while let Some((current, parent)) = stack.pop() {
            let mut node = self.node(current)?.clone();
            for child in node.children.drain(..).rev() {
                if self.property(child, "Archivable") != Some(&Value::Bool(false)) {
                    stack.push((child, rows.len()));
                }
            }
            node.parent = None;
            rows.push((parent, node));
        }
        Ok(Subtree(rows))
    }
    /// Paste a saved subtree under a schema-compatible parent, assigning fresh IDs.
    pub fn paste_subtree(
        &mut self,
        parent: InstanceId,
        snapshot: &Subtree,
    ) -> Result<InstanceId, CoreError> {
        if self.locked(parent) {
            return Err(CoreError::ProtectedInstance);
        }
        let root = InstanceId(self.nodes.len());
        self.validate_parent(snapshot.0[0].1.class, parent)?;
        for (index, (offset, original)) in snapshot.0.iter().enumerate() {
            let target = if index == 0 {
                parent
            } else {
                InstanceId(root.0 + offset)
            };
            let id = InstanceId(self.nodes.len());
            let mut copy = original.clone();
            copy.parent = Some(target);
            if index == 0 {
                let base = copy
                    .name
                    .trim_end_matches(|c: char| c.is_ascii_digit())
                    .to_string();
                let mut n = 2;
                let names: std::collections::HashSet<_> = self
                    .children(target)
                    .iter()
                    .filter_map(|&i| self.name(i))
                    .collect();
                while names.contains(copy.name.as_str()) {
                    copy.name = format!("{base}{n}");
                    n += 1;
                }
            }
            self.node_mut(target)?.children.push(id);
            self.touch(id, true);
            self.nodes.push(Some(copy));
        }
        Ok(root)
    }
}
#[test]
fn clipboard_survives_source_deletion() -> Result<(), CoreError> {
    let mut m = DataModel::new();
    let ws = m.service(ClassName::Workspace);
    let folder = m.create(ClassName::Folder, ws)?;
    m.create(ClassName::Part, folder)?;
    let snapshot = m.copy_subtree(folder)?;
    m.destroy(folder)?;
    let pasted = m.paste_subtree(ws, &snapshot)?;
    assert!(m.child(pasted, "Part").is_some());
    Ok(())
}
