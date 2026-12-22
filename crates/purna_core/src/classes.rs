// Adapted from yuxbie/engine (Sentez Engine), owner's permission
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
        COMMON.iter().chain(self.schema()).chain(self.extra())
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

    /// `ValueBase` descendants (IntValue, StringValue ...): one `Value` plus a `Changed` event.
    pub fn is_value_object(self) -> bool {
        use ClassName::*;
        matches!(
            self,
            IntValue
                | NumberValue
                | StringValue
                | BoolValue
                | ObjectValue
                | Color3Value
                | Vector3Value
                | CFrameValue
        )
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
    /// Classes with a physical body (position, size, collision): rendered, simulated and weldable.
    pub fn is_base_part(self) -> bool {
        matches!(
            self,
            ClassName::Part
                | ClassName::MeshPart
                | ClassName::WedgePart
                | ClassName::CornerWedgePart
                | ClassName::SpawnLocation
                | ClassName::Seat
                | ClassName::VehicleSeat
        )
    }
    /// Properties a class adds on top of the schema it shares with a base class.
    pub fn extra(self) -> &'static [PropDef] {
        match self {
            ClassName::Seat => SEAT_PROPS,
            ClassName::VehicleSeat => VEHICLE_SEAT_PROPS,
            _ => &[],
        }
    }
    /// Public mutations cannot add services, or insert objects into leaf instances.
    pub fn accepts_child(self, child: Self) -> bool {
        // Seats are parts: they take whatever a part takes.
        let base = if matches!(
            self,
            ClassName::Seat
                | ClassName::VehicleSeat
                | ClassName::WedgePart
                | ClassName::CornerWedgePart
        ) {
            ClassName::Part
        } else {
            self
        };
        base.accepts_child_of(child)
    }
    fn accepts_child_of(self, child: Self) -> bool {
        use ClassName::*;
        match child {
            WedgePart | CornerWedgePart | TrussPart | Seat | VehicleSeat | Tool | Accessory => {
                return matches!(
                    self,
                    Workspace | Model | Folder | ReplicatedStorage | ServerStorage | StarterPack
                )
            }
            HumanoidDescription | Animator | Animation | AnimationController => {
                return matches!(
                    self,
                    Model
                        | Humanoid
                        | AnimationController
                        | Folder
                        | ReplicatedStorage
                        | Workspace
                        | ServerStorage
                )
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
                        | Tool
                        | Accessory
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
                        | Tool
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
                return matches!(
                    self,
                    SoundService
                        | SoundGroup
                        | Part
                        | MeshPart
                        | SpawnLocation
                        | Model
                        | Tool
                        | Folder
                        | Workspace
                        | Attachment
                )
            }
            _ => {}
        }
        match self {
            Players => child == Player,
            Tool | Accessory => matches!(
                child,
                Part | MeshPart
                    | Model
                    | Folder
                    | Script
                    | LocalScript
                    | ModuleScript
                    | Attachment
                    | PointLight
                    | SpotLight
            ),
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
                    | TextBox
                    | ImageButton
                    | ScrollingFrame
                    | UIListLayout
                    | UIGridLayout
                    | UICorner
                    | UIStroke
                    | UIPadding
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
            Attachment => matches!(
                child,
                Constraint | PointLight | SpotLight | SurfaceLight | ParticleEmitter | Fire | Smoke | Sparkles | Sound
            ),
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
            ClassName::Part | ClassName::MeshPart | ClassName::Seat | ClassName::VehicleSeat => {
                PART_PROPS
            }
            ClassName::Tool => TOOL_PROPS,
            ClassName::Accessory => ACCESSORY_PROPS,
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
            ClassName::Motor6D => &[
                PropDef {
                    name: "Enabled",
                    category: "Behavior",
                    kind: PropKind::Bool(true),
                },
                PropDef {
                    name: "Target",
                    category: "Joint",
                    kind: PropKind::Text(""),
                },
                PropDef {
                    name: "Offset",
                    category: "Joint",
                    kind: PropKind::Vector3([0.; 3]),
                },
                PropDef {
                    name: "Rotation",
                    category: "Joint",
                    kind: PropKind::Vector3([0.; 3]),
                },
                PropDef {
                    name: "Duration",
                    category: "Animation",
                    kind: PropKind::Number(0.),
                },
            ],
            ClassName::WeldConstraint | ClassName::Weld => WELD_PROPS,
            ClassName::ClickDetector => CLICK_PROPS,
            ClassName::ProximityPrompt => PROMPT_PROPS,
            ClassName::Constraint => CONSTRAINT_PROPS,
            ClassName::Vehicle => VEHICLE_PROPS,
            ClassName::Lighting => LIGHTING_PROPS,
            ClassName::WedgePart => WEDGE_PROPS,
            ClassName::CornerWedgePart => CORNER_WEDGE_PROPS,
            ClassName::Sound => SOUND_PROPS,
            ClassName::SoundGroup => SOUND_GROUP_PROPS,
            ClassName::Decal => DECAL_PROPS,
            ClassName::Texture => TEXTURE_PROPS,
            ClassName::SurfaceAppearance => SURFACE_APPEARANCE_PROPS,
            ClassName::SurfaceLight => SURFACE_LIGHT_PROPS,
            ClassName::Animation => ANIMATION_PROPS,
            ClassName::Animator | ClassName::AnimationController => ANIMATOR_PROPS,
            ClassName::ParticleEmitter => PARTICLE_EMITTER_PROPS,
            ClassName::Fire => FIRE_PROPS,
            ClassName::Smoke => SMOKE_PROPS,
            ClassName::Sparkles => SPARKLES_PROPS,
            ClassName::Beam => BEAM_PROPS,
            ClassName::Trail => TRAIL_PROPS,
            ClassName::TextBox => TEXTBOX_PROPS,
            ClassName::ImageButton => IMAGEBUTTON_PROPS,
            ClassName::ScrollingFrame => SCROLLINGFRAME_PROPS,
            ClassName::UIListLayout => UI_LIST_LAYOUT_PROPS,
            ClassName::UIGridLayout => UI_GRID_LAYOUT_PROPS,
            ClassName::UICorner => UI_CORNER_PROPS,
            ClassName::UIStroke => UI_STROKE_PROPS,
            ClassName::UIPadding => UI_PADDING_PROPS,
            ClassName::BillboardGui => BILLBOARD_GUI_PROPS,
            ClassName::SurfaceGui => SURFACE_GUI_PROPS,
            ClassName::Sky => SKY_PROPS,
            ClassName::Atmosphere => ATMOSPHERE_PROPS,
            ClassName::BloomEffect => BLOOM_EFFECT_PROPS,
            ClassName::ColorCorrectionEffect => COLOR_CORRECTION_PROPS,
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

    pub(super) fn accepts(&self, v: &Value) -> bool {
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
    p("Sit", "Character", PropKind::Bool(false)),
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
    p("Visible", "Appearance", PropKind::Bool(true)),
    p("Position", "Data", PropKind::Vector3([0.05, 0.05, 0.])),
    p("Size", "Data", PropKind::Vector3([0.24, 0.08, 0.])),
    p(
        "BackgroundColor3",
        "Appearance",
        PropKind::Color3([0.14, 0.17, 0.24]),
    ),
    p("BackgroundTransparency", "Appearance", PropKind::Number(0.15)),
    p("TextColor3", "Appearance", PropKind::Color3([0.96, 0.97, 0.99])),
    p("TextSize", "Appearance", PropKind::Number(16.)),
    p("LayoutOrder", "Data", PropKind::Number(0.)),
    p("Image", "Appearance", PropKind::Text("")),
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
                "Cylindrical",
                "Planar",
            ],
            0,
        ),
    ),
    p("Axis", "Joint", PropKind::Vector3([1., 0., 0.])),
    p("Length", "Joint", PropKind::Number(4.)),
    p("Stiffness", "Joint", PropKind::Number(150.)),
    p("Damping", "Joint", PropKind::Number(12.)),
];
/// `Part0`/`Part1` hold the dotted full name of a part (`Workspace.Door.Hinge`), so they survive
/// saving and loading, which renumbers instance handles. Luau reads and writes them as Instances.
const WELD_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Part0", "Data", PropKind::Text("")),
    p("Part1", "Data", PropKind::Text("")),
];
const CLICK_PROPS: &[PropDef] = &[p(
    "MaxActivationDistance",
    "Behavior",
    PropKind::Number(32.),
)];
const PROMPT_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("ActionText", "Appearance", PropKind::Text("Interact")),
    p("ObjectText", "Appearance", PropKind::Text("")),
    p("KeyboardKeyCode", "Behavior", PropKind::Text("E")),
    p("HoldDuration", "Behavior", PropKind::Number(0.)),
    p("MaxActivationDistance", "Behavior", PropKind::Number(10.)),
];
const SEAT_PROPS: &[PropDef] = &[p("Disabled", "Behavior", PropKind::Bool(false))];
const VEHICLE_SEAT_PROPS: &[PropDef] = &[
    p("Disabled", "Behavior", PropKind::Bool(false)),
    p("MaxSpeed", "Vehicle", PropKind::Number(25.)),
    p("Torque", "Vehicle", PropKind::Number(10.)),
    p("TurnSpeed", "Vehicle", PropKind::Number(1.)),
    p("HeadsUpDisplay", "Vehicle", PropKind::Bool(true)),
    p("Throttle", "Vehicle", PropKind::Number(0.)),
    p("Steer", "Vehicle", PropKind::Number(0.)),
];
const ACCESSORY_TYPES: &[&str] = &[
    "Unknown", "Hat", "Hair", "Face", "Neck", "Shoulder", "Front", "Back", "Waist",
];
/// `Tool`s live in a Backpack folder or a character. `GripPos` offsets the Handle from the hand.
const TOOL_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("CanBeDropped", "Behavior", PropKind::Bool(true)),
    p("ManualActivationOnly", "Behavior", PropKind::Bool(false)),
    p("RequiresHandle", "Behavior", PropKind::Bool(true)),
    p("ToolTip", "Appearance", PropKind::Text("")),
    p("GripPos", "Grip", PropKind::Vector3([0.; 3])),
];
const ACCESSORY_PROPS: &[PropDef] = &[
    p("AccessoryType", "Data", PropKind::Enum(ACCESSORY_TYPES, 1)),
    p("AttachmentPos", "Grip", PropKind::Vector3([0.; 3])),
];
const VEHICLE_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("WheelRadius", "Suspension", PropKind::Number(0.55)),
    p("Travel", "Suspension", PropKind::Number(0.6)),
    p("Force", "Drive", PropKind::Number(0.)),
    p("Steer", "Drive", PropKind::Number(0.)),
    p("Brake", "Drive", PropKind::Number(0.)),
];
const MODULE_PROPS: &[PropDef] = &[p(
    "Source",
    "Data",
    PropKind::Text("#include <Purna.hpp>\nusing namespace Purna;\n\nauto Module = Dict{};\nreturn Module;\n"),
)];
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
    p(
        "Source",
        "Data",
        PropKind::Text("#include <Purna.hpp>\nusing namespace Purna;\n\nvoid OnStart() {\n    print(\"Hello, Purna C++!\");\n}\n"),
    ),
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

const FACES: &[&str] = &["Front", "Back", "Top", "Bottom", "Left", "Right"];
const FILL_DIRECTIONS: &[&str] = &["Vertical", "Horizontal"];
const H_ALIGNS: &[&str] = &["Left", "Center", "Right"];
const V_ALIGNS: &[&str] = &["Top", "Center", "Bottom"];
const SORT_ORDERS: &[&str] = &["LayoutOrder", "Name"];
const ALPHA_MODES: &[&str] = &["Overlay", "Transparency"];

const WEDGE_PROPS: &[PropDef] = &[
    p("CastShadow", "Appearance", PropKind::Bool(true)),
    p("Color", "Appearance", PropKind::Color3([0.63, 0.65, 0.68])),
    p("Material", "Appearance", PropKind::Enum(MATERIALS, 0)),
    p("Transparency", "Appearance", PropKind::Number(0.0)),
    p("Position", "Transform", PropKind::Vector3([0.0, 0.6, 0.0])),
    p("Rotation", "Transform", PropKind::Vector3([0.0, 0.0, 0.0])),
    p("Size", "Transform", PropKind::Vector3([4.0, 2.0, 4.0])),
    p("Shape", "Data", PropKind::Enum(SHAPES, 3)),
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
    p("AssemblyLinearVelocity", "Physics", PropKind::Vector3([0.0; 3])),
    p("AssemblyAngularVelocity", "Physics", PropKind::Vector3([0.0; 3])),
];
const CORNER_WEDGE_PROPS: &[PropDef] = &[
    p("CastShadow", "Appearance", PropKind::Bool(true)),
    p("Color", "Appearance", PropKind::Color3([0.63, 0.65, 0.68])),
    p("Material", "Appearance", PropKind::Enum(MATERIALS, 0)),
    p("Transparency", "Appearance", PropKind::Number(0.0)),
    p("Position", "Transform", PropKind::Vector3([0.0, 0.6, 0.0])),
    p("Rotation", "Transform", PropKind::Vector3([0.0, 0.0, 0.0])),
    p("Size", "Transform", PropKind::Vector3([4.0, 2.0, 4.0])),
    p("Shape", "Data", PropKind::Enum(SHAPES, 4)),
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
    p("AssemblyLinearVelocity", "Physics", PropKind::Vector3([0.0; 3])),
    p("AssemblyAngularVelocity", "Physics", PropKind::Vector3([0.0; 3])),
];
const SOUND_PROPS: &[PropDef] = &[
    p("SoundId", "Data", PropKind::Text("")),
    p("Volume", "Sound", PropKind::Number(0.5)),
    p("PlaybackSpeed", "Sound", PropKind::Number(1.0)),
    p("Looped", "Behavior", PropKind::Bool(false)),
    p("Playing", "Behavior", PropKind::Bool(false)),
    p("TimePosition", "Playback", PropKind::Number(0.0)),
    p("TimeLength", "Playback", PropKind::Number(1.0)),
    p("RollOffMaxDistance", "Emitter", PropKind::Number(100.0)),
    p("RollOffMinDistance", "Emitter", PropKind::Number(10.0)),
    p("SoundGroup", "Data", PropKind::Text("")),
];
const SOUND_GROUP_PROPS: &[PropDef] = &[p("Volume", "Sound", PropKind::Number(0.5))];
const DECAL_PROPS: &[PropDef] = &[
    p("Color3", "Appearance", PropKind::Color3([1., 1., 1.])),
    p("Texture", "Appearance", PropKind::Text("")),
    p("Transparency", "Appearance", PropKind::Number(0.0)),
    p("Face", "Data", PropKind::Enum(FACES, 2)),
    p("ZIndex", "Appearance", PropKind::Number(1.0)),
];
const TEXTURE_PROPS: &[PropDef] = &[
    p("Color3", "Appearance", PropKind::Color3([1., 1., 1.])),
    p("Texture", "Appearance", PropKind::Text("")),
    p("Transparency", "Appearance", PropKind::Number(0.0)),
    p("Face", "Data", PropKind::Enum(FACES, 2)),
    p("StudsPerTileU", "Appearance", PropKind::Number(2.0)),
    p("StudsPerTileV", "Appearance", PropKind::Number(2.0)),
    p("OffsetStudsU", "Appearance", PropKind::Number(0.0)),
    p("OffsetStudsV", "Appearance", PropKind::Number(0.0)),
];
const SURFACE_APPEARANCE_PROPS: &[PropDef] = &[
    p("ColorMap", "Appearance", PropKind::Text("")),
    p("MetalnessMap", "Appearance", PropKind::Text("")),
    p("NormalMap", "Appearance", PropKind::Text("")),
    p("RoughnessMap", "Appearance", PropKind::Text("")),
    p("AlphaMode", "Appearance", PropKind::Enum(ALPHA_MODES, 0)),
];
const SURFACE_LIGHT_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Color", "Light", PropKind::Color3([1., 0.94, 0.82])),
    p("Brightness", "Light", PropKind::Number(2.0)),
    p("Range", "Light", PropKind::Number(16.0)),
    p("Angle", "Light", PropKind::Number(90.0)),
    p("Face", "Data", PropKind::Enum(FACES, 0)),
    p("Shadows", "Light", PropKind::Bool(false)),
];
const ANIMATION_PROPS: &[PropDef] = &[p("AnimationId", "Data", PropKind::Text("rbxassetid://idle"))];
const ANIMATOR_PROPS: &[PropDef] = &[p("PreferLodEnabled", "Behavior", PropKind::Bool(true))];
const PARTICLE_EMITTER_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Rate", "Emission", PropKind::Number(20.0)),
    p("Lifetime", "Emission", PropKind::Number(1.8)),
    p("Speed", "Emission", PropKind::Number(5.0)),
    p("SpreadAngle", "Emission", PropKind::Number(35.0)),
    p("Color", "Appearance", PropKind::Color3([0.35, 0.72, 1.0])),
    p("Size", "Appearance", PropKind::Number(0.45)),
    p("Transparency", "Appearance", PropKind::Number(0.1)),
    p("Acceleration", "Motion", PropKind::Vector3([0.0, 2.0, 0.0])),
    p("LightEmission", "Appearance", PropKind::Number(0.5)),
    p("Drag", "Motion", PropKind::Number(0.0)),
    p("ZOffset", "Appearance", PropKind::Number(0.0)),
];
const FIRE_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Color", "Appearance", PropKind::Color3([1.0, 0.48, 0.1])),
    p("SecondaryColor", "Appearance", PropKind::Color3([1.0, 0.88, 0.35])),
    p("Heat", "Emission", PropKind::Number(9.0)),
    p("Size", "Appearance", PropKind::Number(5.0)),
];
const SMOKE_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Color", "Appearance", PropKind::Color3([0.75, 0.77, 0.82])),
    p("Opacity", "Appearance", PropKind::Number(0.5)),
    p("RiseVelocity", "Motion", PropKind::Number(2.0)),
    p("Size", "Appearance", PropKind::Number(1.2)),
];
const SPARKLES_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("SparkleColor", "Appearance", PropKind::Color3([1.0, 0.85, 0.25])),
];
const BEAM_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Attachment0", "Data", PropKind::Text("")),
    p("Attachment1", "Data", PropKind::Text("")),
    p("Color", "Appearance", PropKind::Color3([0.35, 0.82, 1.0])),
    p("Width0", "Appearance", PropKind::Number(1.0)),
    p("Width1", "Appearance", PropKind::Number(1.0)),
    p("CurveSize0", "Shape", PropKind::Number(0.0)),
    p("CurveSize1", "Shape", PropKind::Number(0.0)),
    p("Segments", "Shape", PropKind::Number(12.0)),
    p("Transparency", "Appearance", PropKind::Number(0.0)),
    p("FaceCamera", "Appearance", PropKind::Bool(true)),
];
const TRAIL_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Attachment0", "Data", PropKind::Text("")),
    p("Attachment1", "Data", PropKind::Text("")),
    p("Color", "Appearance", PropKind::Color3([0.45, 0.88, 1.0])),
    p("Lifetime", "Appearance", PropKind::Number(1.2)),
    p("MinLength", "Shape", PropKind::Number(0.1)),
    p("WidthScale", "Appearance", PropKind::Number(1.0)),
    p("Transparency", "Appearance", PropKind::Number(0.15)),
];
const TEXTBOX_PROPS: &[PropDef] = &[
    p("Text", "Appearance", PropKind::Text("")),
    p("PlaceholderText", "Appearance", PropKind::Text("Type here...")),
    p("Visible", "Appearance", PropKind::Bool(true)),
    p("Position", "Data", PropKind::Vector3([0.05, 0.16, 0.])),
    p("Size", "Data", PropKind::Vector3([0.26, 0.06, 0.])),
    p("BackgroundColor3", "Appearance", PropKind::Color3([0.1, 0.12, 0.18])),
    p("BackgroundTransparency", "Appearance", PropKind::Number(0.1)),
    p("TextColor3", "Appearance", PropKind::Color3([0.95, 0.96, 1.0])),
    p("TextSize", "Appearance", PropKind::Number(15.)),
    p("ClearTextOnFocus", "Behavior", PropKind::Bool(true)),
    p("MultiLine", "Behavior", PropKind::Bool(false)),
    p("TextEditable", "Behavior", PropKind::Bool(true)),
    p("LayoutOrder", "Data", PropKind::Number(0.)),
];
const IMAGEBUTTON_PROPS: &[PropDef] = &[
    p("Image", "Appearance", PropKind::Text("")),
    p("ImageColor3", "Appearance", PropKind::Color3([1., 1., 1.])),
    p("Visible", "Appearance", PropKind::Bool(true)),
    p("Position", "Data", PropKind::Vector3([0.05, 0.25, 0.])),
    p("Size", "Data", PropKind::Vector3([0.12, 0.12, 0.])),
    p("BackgroundColor3", "Appearance", PropKind::Color3([0.16, 0.2, 0.3])),
    p("BackgroundTransparency", "Appearance", PropKind::Number(0.1)),
    p("AutoButtonColor", "Behavior", PropKind::Bool(true)),
    p("LayoutOrder", "Data", PropKind::Number(0.)),
];
const SCROLLINGFRAME_PROPS: &[PropDef] = &[
    p("Visible", "Appearance", PropKind::Bool(true)),
    p("Position", "Data", PropKind::Vector3([0.04, 0.2, 0.])),
    p("Size", "Data", PropKind::Vector3([0.28, 0.35, 0.])),
    p("CanvasSize", "Data", PropKind::Vector3([0.28, 0.8, 0.])),
    p("CanvasPosition", "Data", PropKind::Vector3([0., 0., 0.])),
    p("ScrollBarThickness", "Appearance", PropKind::Number(8.)),
    p("ScrollingEnabled", "Behavior", PropKind::Bool(true)),
    p("BackgroundColor3", "Appearance", PropKind::Color3([0.11, 0.13, 0.19])),
    p("BackgroundTransparency", "Appearance", PropKind::Number(0.15)),
    p("LayoutOrder", "Data", PropKind::Number(0.)),
];
const UI_LIST_LAYOUT_PROPS: &[PropDef] = &[
    p("FillDirection", "Behavior", PropKind::Enum(FILL_DIRECTIONS, 0)),
    p("HorizontalAlignment", "Alignment", PropKind::Enum(H_ALIGNS, 0)),
    p("VerticalAlignment", "Alignment", PropKind::Enum(V_ALIGNS, 0)),
    p("Padding", "Data", PropKind::Number(6.0)),
    p("SortOrder", "Behavior", PropKind::Enum(SORT_ORDERS, 0)),
];
const UI_GRID_LAYOUT_PROPS: &[PropDef] = &[
    p("CellSize", "Data", PropKind::Vector3([80., 80., 0.])),
    p("CellPadding", "Data", PropKind::Vector3([8., 8., 0.])),
    p("FillDirection", "Behavior", PropKind::Enum(FILL_DIRECTIONS, 1)),
    p("SortOrder", "Behavior", PropKind::Enum(SORT_ORDERS, 0)),
];
const UI_CORNER_PROPS: &[PropDef] = &[p("CornerRadius", "Data", PropKind::Number(10.0))];
const UI_STROKE_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Color", "Appearance", PropKind::Color3([0.35, 0.56, 0.96])),
    p("Thickness", "Appearance", PropKind::Number(1.5)),
    p("Transparency", "Appearance", PropKind::Number(0.0)),
];
const UI_PADDING_PROPS: &[PropDef] = &[
    p("PaddingTop", "Data", PropKind::Number(8.0)),
    p("PaddingBottom", "Data", PropKind::Number(8.0)),
    p("PaddingLeft", "Data", PropKind::Number(10.0)),
    p("PaddingRight", "Data", PropKind::Number(10.0)),
];
const BILLBOARD_GUI_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Adornee", "Data", PropKind::Text("")),
    p("AlwaysOnTop", "Behavior", PropKind::Bool(true)),
    p("MaxDistance", "Behavior", PropKind::Number(120.0)),
    p("Size", "Data", PropKind::Vector3([140., 44., 0.])),
    p("StudsOffset", "Transform", PropKind::Vector3([0., 2.5, 0.])),
    p("ExtentsOffset", "Transform", PropKind::Vector3([0., 0., 0.])),
];
const SURFACE_GUI_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Adornee", "Data", PropKind::Text("")),
    p("Face", "Data", PropKind::Enum(FACES, 0)),
    p("AlwaysOnTop", "Behavior", PropKind::Bool(false)),
    p("CanvasSize", "Data", PropKind::Vector3([240., 120., 0.])),
];
const SKY_PROPS: &[PropDef] = &[
    p("CelestialBodiesShown", "Appearance", PropKind::Bool(true)),
    p("SunAngularSize", "Appearance", PropKind::Number(21.0)),
    p("MoonAngularSize", "Appearance", PropKind::Number(11.0)),
    p("StarCount", "Appearance", PropKind::Number(3000.0)),
    p("SkyboxBk", "Appearance", PropKind::Text("")),
    p("SkyboxDn", "Appearance", PropKind::Text("")),
    p("SkyboxFt", "Appearance", PropKind::Text("")),
    p("SkyboxLf", "Appearance", PropKind::Text("")),
    p("SkyboxRt", "Appearance", PropKind::Text("")),
    p("SkyboxUp", "Appearance", PropKind::Text("")),
];
const ATMOSPHERE_PROPS: &[PropDef] = &[
    p("Density", "Appearance", PropKind::Number(0.3)),
    p("Offset", "Appearance", PropKind::Number(0.25)),
    p("Color", "Appearance", PropKind::Color3([0.78, 0.87, 0.98])),
    p("Decay", "Appearance", PropKind::Color3([0.42, 0.5, 0.65])),
    p("Glare", "Appearance", PropKind::Number(0.0)),
    p("Haze", "Appearance", PropKind::Number(0.0)),
];
const BLOOM_EFFECT_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Intensity", "Appearance", PropKind::Number(1.0)),
    p("Size", "Appearance", PropKind::Number(24.0)),
    p("Threshold", "Appearance", PropKind::Number(2.0)),
];
const COLOR_CORRECTION_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Brightness", "Appearance", PropKind::Number(0.0)),
    p("Contrast", "Appearance", PropKind::Number(0.0)),
    p("Saturation", "Appearance", PropKind::Number(0.0)),
    p("TintColor", "Appearance", PropKind::Color3([1., 1., 1.])),
];
