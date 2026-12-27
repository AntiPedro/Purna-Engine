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
    Configuration,
    Team,
    UISizeConstraint,
    UITextSizeConstraint,
    BodyForce,
    BodyVelocity,
    BodyAngularVelocity,
    BodyPosition,
    BodyThrust,
    BodyGyro,
    BodyColors,
    ForceField,
    Explosion,
    Highlight,
    SelectionBox,
    SelectionSphere,
    SurfaceSelection,
    BoxHandleAdornment,
    SphereHandleAdornment,
    CylinderHandleAdornment,
    ConeHandleAdornment,
    LineHandleAdornment,
    PyramidHandleAdornment,
    ParabolaAdornment,
    ImageHandleAdornment,
    ChorusSoundEffect,
    AudioChorus,
    CompressorSoundEffect,
    AudioCompressor,
    DistortionSoundEffect,
    AudioDistortion,
    EchoSoundEffect,
    AudioEcho,
    EqualizerSoundEffect,
    AudioEqualizer,
    FlangeSoundEffect,
    AudioFlanger,
    ReverbSoundEffect,
    AudioReverb,
    TremoloSoundEffect,
    AudioTremolo,
    AudioFader,
    AudioLimiter,
    AudioFilter,
    IntConstrainedValue,
    DoubleConstrainedValue,
    ManualWeld,
    ManualGlue,
    Glue,
    Snap,
    RigidConstraint,
    CylindricalConstraint,
    PlaneConstraint,
    BlockMesh,
    CylinderMesh,
    SpecialMesh,
    KeyframeSequence,
    Keyframe,
    KeyframeMarker,
    NumberPose,
    Pose,
    CurveAnimation,
    FloatCurve,
    Vector3Curve,
    RotationCurve,
    EulerRotationCurve,
    MarkerCurve,
    ValueCurve,
    NetworkSettings,
    UnreliableRemoteEvent,
    ColorGradingEffect,
    Water,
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
        COMMON
            .iter()
            .chain(self.schema())
            .chain(self.extra())
            .chain(self.detail())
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
        ClassName::Configuration,
        ClassName::Team,
        ClassName::Terrain,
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
        ClassName::UISizeConstraint,
        ClassName::UITextSizeConstraint,
        ClassName::BodyForce,
        ClassName::BodyVelocity,
        ClassName::BodyAngularVelocity,
        ClassName::BodyPosition,
        ClassName::BodyThrust,
        ClassName::BodyGyro,
        ClassName::BodyColors,
        ClassName::ForceField,
        ClassName::Explosion,
        ClassName::Highlight,
        ClassName::SelectionBox,
        ClassName::SelectionSphere,
        ClassName::SurfaceSelection,
        ClassName::BoxHandleAdornment,
        ClassName::SphereHandleAdornment,
        ClassName::CylinderHandleAdornment,
        ClassName::ConeHandleAdornment,
        ClassName::LineHandleAdornment,
        ClassName::PyramidHandleAdornment,
        ClassName::ParabolaAdornment,
        ClassName::ImageHandleAdornment,
        ClassName::ChorusSoundEffect,
        ClassName::AudioChorus,
        ClassName::CompressorSoundEffect,
        ClassName::AudioCompressor,
        ClassName::DistortionSoundEffect,
        ClassName::AudioDistortion,
        ClassName::EchoSoundEffect,
        ClassName::AudioEcho,
        ClassName::EqualizerSoundEffect,
        ClassName::AudioEqualizer,
        ClassName::FlangeSoundEffect,
        ClassName::AudioFlanger,
        ClassName::ReverbSoundEffect,
        ClassName::AudioReverb,
        ClassName::TremoloSoundEffect,
        ClassName::AudioTremolo,
        ClassName::AudioFader,
        ClassName::AudioLimiter,
        ClassName::AudioFilter,
        ClassName::IntConstrainedValue,
        ClassName::DoubleConstrainedValue,
        ClassName::ManualWeld,
        ClassName::ManualGlue,
        ClassName::Glue,
        ClassName::Snap,
        ClassName::RigidConstraint,
        ClassName::CylindricalConstraint,
        ClassName::PlaneConstraint,
        ClassName::BlockMesh,
        ClassName::CylinderMesh,
        ClassName::SpecialMesh,
        ClassName::KeyframeSequence,
        ClassName::Keyframe,
        ClassName::KeyframeMarker,
        ClassName::NumberPose,
        ClassName::Pose,
        ClassName::CurveAnimation,
        ClassName::FloatCurve,
        ClassName::Vector3Curve,
        ClassName::RotationCurve,
        ClassName::EulerRotationCurve,
        ClassName::MarkerCurve,
        ClassName::ValueCurve,
        ClassName::NetworkSettings,
        ClassName::UnreliableRemoteEvent,
        ClassName::ColorGradingEffect,
        ClassName::Water,
    ];

    /// The class name as shown to users.
    pub fn name(self) -> &'static str {
        match self {
            ClassName::Water => "Water",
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
            ClassName::Configuration => "Configuration",
            ClassName::Team => "Team",
            ClassName::BodyThrust => "BodyThrust",
            ClassName::BodyGyro => "BodyGyro",
            ClassName::BodyColors => "BodyColors",
            ClassName::ForceField => "ForceField",
            ClassName::Explosion => "Explosion",
            ClassName::Highlight => "Highlight",
            ClassName::SelectionBox => "SelectionBox",
            ClassName::SelectionSphere => "SelectionSphere",
            ClassName::SurfaceSelection => "SurfaceSelection",
            ClassName::BoxHandleAdornment => "BoxHandleAdornment",
            ClassName::SphereHandleAdornment => "SphereHandleAdornment",
            ClassName::CylinderHandleAdornment => "CylinderHandleAdornment",
            ClassName::ConeHandleAdornment => "ConeHandleAdornment",
            ClassName::LineHandleAdornment => "LineHandleAdornment",
            ClassName::PyramidHandleAdornment => "PyramidHandleAdornment",
            ClassName::ParabolaAdornment => "ParabolaAdornment",
            ClassName::ImageHandleAdornment => "ImageHandleAdornment",
            ClassName::ChorusSoundEffect => "ChorusSoundEffect",
            ClassName::AudioChorus => "AudioChorus",
            ClassName::CompressorSoundEffect => "CompressorSoundEffect",
            ClassName::AudioCompressor => "AudioCompressor",
            ClassName::DistortionSoundEffect => "DistortionSoundEffect",
            ClassName::AudioDistortion => "AudioDistortion",
            ClassName::EchoSoundEffect => "EchoSoundEffect",
            ClassName::AudioEcho => "AudioEcho",
            ClassName::EqualizerSoundEffect => "EqualizerSoundEffect",
            ClassName::AudioEqualizer => "AudioEqualizer",
            ClassName::FlangeSoundEffect => "FlangeSoundEffect",
            ClassName::AudioFlanger => "AudioFlanger",
            ClassName::ReverbSoundEffect => "ReverbSoundEffect",
            ClassName::AudioReverb => "AudioReverb",
            ClassName::TremoloSoundEffect => "TremoloSoundEffect",
            ClassName::AudioTremolo => "AudioTremolo",
            ClassName::AudioFader => "AudioFader",
            ClassName::AudioLimiter => "AudioLimiter",
            ClassName::AudioFilter => "AudioFilter",
            ClassName::IntConstrainedValue => "IntConstrainedValue",
            ClassName::DoubleConstrainedValue => "DoubleConstrainedValue",
            ClassName::ManualWeld => "ManualWeld",
            ClassName::ManualGlue => "ManualGlue",
            ClassName::Glue => "Glue",
            ClassName::Snap => "Snap",
            ClassName::RigidConstraint => "RigidConstraint",
            ClassName::CylindricalConstraint => "CylindricalConstraint",
            ClassName::PlaneConstraint => "PlaneConstraint",
            ClassName::BlockMesh => "BlockMesh",
            ClassName::CylinderMesh => "CylinderMesh",
            ClassName::SpecialMesh => "SpecialMesh",
            ClassName::KeyframeSequence => "KeyframeSequence",
            ClassName::Keyframe => "Keyframe",
            ClassName::KeyframeMarker => "KeyframeMarker",
            ClassName::NumberPose => "NumberPose",
            ClassName::Pose => "Pose",
            ClassName::CurveAnimation => "CurveAnimation",
            ClassName::FloatCurve => "FloatCurve",
            ClassName::Vector3Curve => "Vector3Curve",
            ClassName::RotationCurve => "RotationCurve",
            ClassName::EulerRotationCurve => "EulerRotationCurve",
            ClassName::MarkerCurve => "MarkerCurve",
            ClassName::ValueCurve => "ValueCurve",
            ClassName::NetworkSettings => "NetworkSettings",
            ClassName::UnreliableRemoteEvent => "UnreliableRemoteEvent",
            ClassName::ColorGradingEffect => "ColorGradingEffect",

            ClassName::BodyForce => "BodyForce",
            ClassName::BodyVelocity => "BodyVelocity",
            ClassName::BodyAngularVelocity => "BodyAngularVelocity",
            ClassName::BodyPosition => "BodyPosition",

            ClassName::UISizeConstraint => "UISizeConstraint",
            ClassName::UITextSizeConstraint => "UITextSizeConstraint",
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
                | IntConstrainedValue
                | DoubleConstrainedValue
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
            KeyframeSequence | Keyframe | KeyframeMarker | NumberPose | Pose | CurveAnimation
            | FloatCurve | Vector3Curve | RotationCurve | EulerRotationCurve | MarkerCurve
            | ValueCurve => Some("Animation"),
            NetworkSettings => Some("Events"),
            ColorGradingEffect => Some("Lighting"),
            HumanoidDescription | Animator | Animation | AnimationController => Some("Character"),
            Sky
            | Atmosphere
            | BloomEffect
            | ColorCorrectionEffect
            | SunRaysEffect
            | DepthOfFieldEffect
            | BlurEffect
            | Clouds => Some("Lighting"),
            ManualWeld
            | ManualGlue
            | Glue
            | Snap
            | RigidConstraint
            | PlaneConstraint
            | CylindricalConstraint
            | WeldConstraint
            | Weld
            | Motor6D
            | HingeConstraint
            | BallSocketConstraint
            | PrismaticConstraint
            | SpringConstraint
            | RopeConstraint
            | RodConstraint
            | AlignPosition
            | AlignOrientation
            | LinearVelocity
            | AngularVelocity
            | VectorForce
            | Torque
            | BodyForce
            | BodyVelocity
            | BodyAngularVelocity
            | BodyPosition => Some("Physics"),
            IntValue
            | IntConstrainedValue
            | DoubleConstrainedValue
            | NumberValue
            | StringValue
            | BoolValue
            | ObjectValue
            | Color3Value
            | Vector3Value
            | CFrameValue
            | Configuration => Some("Values"),
            UnreliableRemoteEvent
            | RemoteEvent
            | RemoteFunction
            | BindableEvent
            | BindableFunction => Some("Events"),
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
            | UISizeConstraint
            | UITextSizeConstraint
            | UIGradient => Some("GUI"),
            BillboardGui | SurfaceGui => Some("GUI"),
            SurfaceLight | ClickDetector | ProximityPrompt | Decal | Texture
            | SurfaceAppearance | ParticleEmitter | Beam | Trail | Fire | Smoke | Sparkles => {
                Some("Effects")
            }
            Sound | SoundGroup => Some("Sound"),
            c if c.is_sound_effect() => Some("Sound"),
            BodyThrust | BodyGyro => Some("Physics"),
            BodyColors | ForceField => Some("Character"),
            c if c.is_visual_mesh() => Some("Effects"),
            c if c.is_part_marker() => Some("Effects"),
            Explosion | Highlight => Some("Effects"),
            Team => Some("Teams"),
            _ => None,
        }
    }
    /// GUI classes that occupy a rectangle on screen.
    pub fn is_gui_object(self) -> bool {
        use ClassName::*;
        matches!(
            self,
            Frame | TextLabel | TextButton | ImageLabel | ImageButton | TextBox | ScrollingFrame
        )
    }
    pub fn is_visual_mesh(self) -> bool {
        matches!(
            self,
            Self::BlockMesh | Self::CylinderMesh | Self::SpecialMesh
        )
    }
    pub fn is_sound_effect(self) -> bool {
        matches!(
            self,
            Self::ChorusSoundEffect
                | Self::AudioChorus
                | Self::CompressorSoundEffect
                | Self::AudioCompressor
                | Self::DistortionSoundEffect
                | Self::AudioDistortion
                | Self::EchoSoundEffect
                | Self::AudioEcho
                | Self::EqualizerSoundEffect
                | Self::AudioEqualizer
                | Self::FlangeSoundEffect
                | Self::AudioFlanger
                | Self::ReverbSoundEffect
                | Self::AudioReverb
                | Self::TremoloSoundEffect
                | Self::AudioTremolo
                | Self::AudioFader
                | Self::AudioLimiter
                | Self::AudioFilter
        )
    }
    pub fn is_part_marker(self) -> bool {
        matches!(
            self,
            Self::SelectionBox
                | Self::SelectionSphere
                | Self::SurfaceSelection
                | Self::BoxHandleAdornment
                | Self::SphereHandleAdornment
                | Self::CylinderHandleAdornment
                | Self::ConeHandleAdornment
                | Self::LineHandleAdornment
                | Self::PyramidHandleAdornment
                | Self::ParabolaAdornment
                | Self::ImageHandleAdornment
        )
    }
    /// Classes with a physical body (position, size, collision): rendered, simulated and weldable.
    pub fn is_base_part(self) -> bool {
        matches!(
            self,
            ClassName::Part
                | ClassName::WedgePart
                | ClassName::CornerWedgePart
                | ClassName::TrussPart
                | ClassName::MeshPart
                | ClassName::SpawnLocation
                | ClassName::Seat
                | ClassName::VehicleSeat
                | ClassName::Water
        )
    }
    /// Properties a class adds on top of the schema it shares with a base class.
    pub fn extra(self) -> &'static [PropDef] {
        match self {
            c if c.is_sound_effect() => {
                if c.name().starts_with("Audio") {
                    AUDIO_SWITCH
                } else {
                    SOUND_SWITCH
                }
            }
            c if c.is_visual_mesh() => VISUAL_MESH_PROPS,
            c if c.is_part_marker() => MARKER_PROPS,
            ClassName::Seat => SEAT_PROPS,
            ClassName::VehicleSeat => VEHICLE_SEAT_PROPS,
            ClassName::ScreenGui => SCREEN_PROPS,
            ClassName::SpawnLocation => SPAWN_TEAM_PROPS,
            c if c.is_gui_object() => GUI_OBJECT_PROPS,
            ClassName::Part => BREAK_PROPS,
            ClassName::MeshPart => MESH_ANIMATION_PROPS,
            _ => &[],
        }
    }
    /// Properties specific to text, image and scrolling GUI objects.
    fn detail(self) -> &'static [PropDef] {
        match self {
            ClassName::Water => WATER_PROPS,
            ClassName::TextLabel => TEXT_PROPS,
            ClassName::TextButton => TEXT_BUTTON_PROPS,
            ClassName::TextBox => TEXT_BOX_PROPS,
            ClassName::ImageLabel => IMAGE_PROPS,
            ClassName::ImageButton => IMAGE_BUTTON_PROPS,
            ClassName::ScrollingFrame => SCROLL_PROPS,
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
                | ClassName::TrussPart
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
            UISizeConstraint => return self.is_gui_object(),
            UITextSizeConstraint => return matches!(self, TextBox | TextButton | TextLabel),
            BodyForce | BodyVelocity | BodyAngularVelocity | BodyPosition => {
                return self.is_base_part()
            }
            BodyThrust | BodyGyro => return self.is_base_part(),
            BodyColors | ForceField => return self == Model,
            Explosion => return self == Workspace,
            c if c.is_sound_effect() => return matches!(self, Sound | SoundGroup),
            NetworkSettings => return self == Workspace,
            ColorGradingEffect => return self == Lighting,
            KeyframeSequence | CurveAnimation => return self.is_base_part() || self == Camera,
            Keyframe => return self == KeyframeSequence,
            KeyframeMarker => return matches!(self, Keyframe | MarkerCurve),
            NumberPose => return matches!(self, Keyframe | FloatCurve),
            Pose => {
                return matches!(
                    self,
                    Keyframe | Vector3Curve | RotationCurve | EulerRotationCurve | ValueCurve
                )
            }
            FloatCurve | Vector3Curve | RotationCurve | EulerRotationCurve | MarkerCurve
            | ValueCurve => return self == CurveAnimation,
            c if c.is_visual_mesh() => return self.is_base_part() && self != MeshPart,
            c if c.is_part_marker() => return self.is_base_part(),
            Highlight => return self == Model || self.is_base_part(),
            Team => return self == Teams,
            Terrain => return self == Workspace,
            WedgePart | CornerWedgePart | TrussPart | Seat | VehicleSeat | Tool | Accessory => {
                return matches!(
                    self,
                    Workspace | Model | Folder | ReplicatedStorage | ServerStorage | StarterPack
                )
            }
            Animation => {
                return matches!(
                    self,
                    Model
                        | Humanoid
                        | MeshPart
                        | Folder
                        | ReplicatedStorage
                        | ServerStorage
                        | Workspace
                        | Animator
                        | AnimationController
                        | Tool
                )
            }
            Animator => {
                return matches!(
                    self,
                    Model | Humanoid | MeshPart | Folder | ReplicatedStorage | AnimationController
                )
            }
            HumanoidDescription => {
                return matches!(self, Model | Humanoid | Folder | ReplicatedStorage)
            }
            AnimationController => {
                return matches!(
                    self,
                    Model | Humanoid | MeshPart | Folder | ReplicatedStorage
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
            ManualWeld
            | ManualGlue
            | Glue
            | Snap
            | RigidConstraint
            | PlaneConstraint
            | CylindricalConstraint
            | WeldConstraint
            | Weld
            | Motor6D
            | HingeConstraint
            | BallSocketConstraint
            | PrismaticConstraint
            | SpringConstraint
            | RopeConstraint
            | RodConstraint
            | AlignPosition
            | AlignOrientation
            | LinearVelocity
            | AngularVelocity
            | VectorForce
            | Torque => {
                return matches!(
                    self,
                    Part | MeshPart | SpawnLocation | Attachment | Model | Folder
                )
            }
            IntValue
            | IntConstrainedValue
            | DoubleConstrainedValue
            | NumberValue
            | StringValue
            | BoolValue
            | ObjectValue
            | Color3Value
            | Vector3Value
            | CFrameValue => {
                return matches!(
                    self,
                    Workspace
                        | Folder
                        | Configuration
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
            UnreliableRemoteEvent
            | RemoteEvent
            | RemoteFunction
            | BindableEvent
            | BindableFunction => {
                return matches!(
                    self,
                    Workspace
                        | ReplicatedStorage
                        | ServerStorage
                        | Folder
                        | Configuration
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
                        | Attachment
                        | Model
                        | Tool
                        | Folder
                        | Workspace
                        | ReplicatedStorage
                        | ServerStorage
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
                    | Configuration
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
            Configuration => matches!(
                child,
                Folder
                    | Configuration
                    | Model
                    | Part
                    | MeshPart
                    | Script
                    | LocalScript
                    | ModuleScript
            ),
            Model | Folder | ReplicatedStorage | ServerStorage | StarterPack => matches!(
                child,
                Model
                    | Folder
                    | Configuration
                    | Part
                    | MeshPart
                    | SpawnLocation
                    | Water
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
            ClassName::IntConstrainedValue | ClassName::DoubleConstrainedValue => {
                const RANGE: &[PropDef] = &[
                    num("MinValue", "Data", 0.),
                    num("MaxValue", "Data", 100.),
                    num("Value", "Data", 0.),
                ];
                RANGE
            }
            Self::NetworkSettings => NETWORK_SETTINGS,
            Self::Workspace => STREAMING_PROPS,
            Self::ColorGradingEffect => TONEMAPPER,
            Self::KeyframeSequence | Self::CurveAnimation => TIMELINE,
            Self::Keyframe => KEY_TIME,
            Self::KeyframeMarker => KEY_MARK,
            Self::Pose => VECTOR_KEY,
            Self::NumberPose => NUMBER_KEY,
            Self::FloatCurve
            | Self::Vector3Curve
            | Self::EulerRotationCurve
            | Self::RotationCurve
            | Self::ValueCurve
            | Self::MarkerCurve => CURVE,
            Self::SpecialMesh => {
                const PROPS: &[PropDef] = &[choice("MeshType", "Appearance", SHAPES, 1)];
                PROPS
            }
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
            ClassName::Part
            | ClassName::WedgePart
            | ClassName::CornerWedgePart
            | ClassName::TrussPart
            | ClassName::MeshPart
            | ClassName::Seat
            | ClassName::VehicleSeat
            | ClassName::Water => PART_PROPS,
            ClassName::HingeConstraint => HINGE_PROPS,
            ClassName::BallSocketConstraint => BALL_PROPS,
            ClassName::PrismaticConstraint
            | ClassName::SpringConstraint
            | ClassName::RopeConstraint
            | ClassName::RodConstraint => JOINT_PROPS,
            ClassName::LinearVelocity
            | ClassName::AngularVelocity
            | ClassName::VectorForce
            | ClassName::Torque => VECTOR_MOVER_PROPS,
            ClassName::BodyForce => BODY_FORCE,
            ClassName::BodyThrust => BODY_THRUST,
            ClassName::BodyGyro => BODY_GYRO,
            ClassName::ForceField => SHIELD,
            ClassName::Explosion => BLAST,
            ClassName::Highlight => HIGHLIGHT,
            Self::SurfaceSelection => SURFACE_SELECTION_PROPS,
            Self::BoxHandleAdornment => BOX_HANDLE_ADORNMENT_PROPS,
            Self::SphereHandleAdornment => SPHERE_HANDLE_ADORNMENT_PROPS,
            Self::CylinderHandleAdornment => CYLINDER_HANDLE_ADORNMENT_PROPS,
            Self::ConeHandleAdornment => CONE_HANDLE_ADORNMENT_PROPS,
            Self::LineHandleAdornment => LINE_HANDLE_ADORNMENT_PROPS,
            Self::PyramidHandleAdornment => PYRAMID_HANDLE_ADORNMENT_PROPS,
            Self::ParabolaAdornment => PARABOLA_ADORNMENT_PROPS,
            Self::ImageHandleAdornment => IMAGE_HANDLE_ADORNMENT_PROPS,
            ClassName::BodyColors => BODY_COLORS,
            ClassName::BodyVelocity => BODY_VELOCITY,
            ClassName::BodyAngularVelocity => BODY_SPIN,
            ClassName::BodyPosition => BODY_POSITION,
            ClassName::AlignPosition => ALIGN_POSITION_PROPS,
            ClassName::AlignOrientation => ALIGN_ORIENTATION_PROPS,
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
            | ClassName::ImageLabel
            | ClassName::TextBox
            | ClassName::ImageButton
            | ClassName::ScrollingFrame => GUI_PROPS,
            ClassName::BillboardGui => BILLBOARD_PROPS,
            ClassName::SurfaceGui => SURFACE_GUI_PROPS,
            ClassName::UIListLayout => LIST_LAYOUT_PROPS,
            ClassName::UIGridLayout => GRID_LAYOUT_PROPS,
            ClassName::UIPadding => PADDING_PROPS,
            ClassName::UICorner => CORNER_PROPS,
            ClassName::UIStroke => STROKE_PROPS,
            ClassName::UIScale => SCALE_PROPS,
            ClassName::UIAspectRatioConstraint => ASPECT_PROPS,
            ClassName::UISizeConstraint => SIZE_LIMITS,
            ClassName::UITextSizeConstraint => FONT_LIMITS,
            ClassName::UIGradient => GRADIENT_PROPS,
            ClassName::Sky => SKY_PROPS,
            ClassName::Clouds => CLOUDS_PROPS,
            ClassName::DepthOfFieldEffect => DEPTH_OF_FIELD_PROPS,
            ClassName::HumanoidDescription => DESCRIPTION_PROPS,
            ClassName::SurfaceAppearance => SURFACE_APPEARANCE_PROPS,
            ClassName::Team => TEAM_PROPS,
            ClassName::Terrain => TERRAIN_PROPS,
            ClassName::Player => PLAYER_PROPS,
            ClassName::SoundService => SOUND_SERVICE_PROPS,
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
            Self::ManualGlue
            | Self::Glue
            | Self::ManualWeld
            | Self::Snap
            | ClassName::WeldConstraint
            | ClassName::Weld => WELD_PROPS,
            Self::RigidConstraint => &JOINT_ENDPOINTS,
            Self::PlaneConstraint | Self::CylindricalConstraint => &AXIS_JOINT,
            ClassName::Sound => SOUND_PROPS,
            Self::ChorusSoundEffect | Self::AudioChorus => CHORUS_SOUND_EFFECT_PROPS,
            Self::CompressorSoundEffect => COMPRESSOR_SOUND_EFFECT_PROPS,
            Self::AudioCompressor => AUDIO_COMPRESSOR_PROPS,
            Self::DistortionSoundEffect | Self::AudioDistortion => DISTORTION_SOUND_EFFECT_PROPS,
            Self::EchoSoundEffect => ECHO_SOUND_EFFECT_PROPS,
            Self::AudioEcho => AUDIO_ECHO_PROPS,
            Self::EqualizerSoundEffect | Self::AudioEqualizer => EQUALIZER_SOUND_EFFECT_PROPS,
            Self::FlangeSoundEffect | Self::AudioFlanger => FLANGE_SOUND_EFFECT_PROPS,
            Self::ReverbSoundEffect | Self::AudioReverb => REVERB_SOUND_EFFECT_PROPS,
            Self::TremoloSoundEffect | Self::AudioTremolo => TREMOLO_SOUND_EFFECT_PROPS,
            Self::AudioFader => AUDIO_FADER_PROPS,
            Self::AudioLimiter => AUDIO_LIMITER_PROPS,
            Self::AudioFilter => AUDIO_FILTER_PROPS,
            ClassName::SoundGroup => SOUND_GROUP_PROPS,
            ClassName::Animation => ANIMATION_PROPS,
            ClassName::Decal => DECAL_PROPS,
            ClassName::Texture => TEXTURE_PROPS,
            ClassName::Fire => FIRE_PROPS,
            ClassName::Smoke => SMOKE_PROPS,
            ClassName::Sparkles => SPARKLES_PROPS,
            ClassName::Beam => BEAM_PROPS,
            ClassName::Trail => TRAIL_PROPS,
            ClassName::ParticleEmitter => EMITTER_PROPS,
            ClassName::ClickDetector => CLICK_PROPS,
            ClassName::ProximityPrompt => PROMPT_PROPS,
            ClassName::Constraint => CONSTRAINT_PROPS,
            ClassName::Vehicle => VEHICLE_PROPS,
            ClassName::Lighting => LIGHTING_PROPS,
            ClassName::Atmosphere => ATMOSPHERE_PROPS,
            ClassName::PointLight | ClassName::SpotLight => LOCAL_LIGHT,
            ClassName::SurfaceLight => SURFACE_LIGHT,
            ClassName::BloomEffect => BLOOM_PROPS,
            ClassName::ColorCorrectionEffect => COLOR_CORRECTION_PROPS,
            ClassName::BlurEffect => BLUR_PROPS,
            ClassName::SunRaysEffect => SUN_RAYS_PROPS,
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
    /// `[scale x, offset x, scale y, offset y]`.
    UDim2([f32; 4]),
    /// `[scale, offset]`, stored as a [`Value::UDim2`] with zero Y.
    UDim([f32; 2]),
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
            PropKind::UDim2(u) => Value::UDim2(u),
            PropKind::UDim([s, o]) => Value::UDim2([s, o, 0., 0.]),
            PropKind::Enum(_, i) => Value::Enum(i),
        }
    }

    pub(super) fn accepts(&self, v: &Value) -> bool {
        match v {
            Value::Number(n) if !(*n as f32).is_finite() => return false,
            Value::Vector3(a) | Value::Color3(a) if !a.iter().all(|n| n.is_finite()) => {
                return false
            }
            Value::UDim2(a) if !a.iter().all(|n| n.is_finite()) => return false,
            _ => (),
        }
        match (&self.kind, v) {
            (PropKind::Bool(_), Value::Bool(_))
            | (PropKind::Number(_), Value::Number(_))
            | (PropKind::Text(_), Value::Text(_))
            | (PropKind::Vector3(_), Value::Vector3(_))
            | (PropKind::Color3(_), Value::Color3(_))
            | (PropKind::UDim2(_) | PropKind::UDim(_), Value::UDim2(_)) => true,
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
    /// `[scale x, offset x, scale y, offset y]` (also holds a `UDim` in the X pair).
    UDim2([f32; 4]),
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

const BREAK_PROPS: &[PropDef] = &[num("BreakImpulse", "Behavior", 0.)];
const WATER_PROPS: &[PropDef] = &[
    num("WaveSpeed", "Water", 1.),
    num("WaveDirection", "Water", 25.),
    num("CurrentDirection", "Water", 0.),
    num("CurrentSpeed", "Water", 0.),
    num("UnderwaterVisibility", "Water", 22.),
    num("WaveHeight", "Water", 1.),
    num("FoamAmount", "Water", 1.),
    num("ImpactStrength", "Water", 1.),
    num("RippleSpeed", "Water", 12.),
    num("RippleDamping", "Water", 1.5),
    num("WaterDensity", "Water", 1.5),
    num("WaterDrag", "Water", 1.),
    p("TerrainFlow", "Water", PropKind::Bool(false)),
    num("SpreadSpeed", "Water", 2.),
    num("SpreadDistance", "Water", 3.),
];
const PART_PROPS: &[PropDef] = &[
    text("TextureId", "Appearance", ""),
    num("TextureRepeatU", "Appearance", 1.),
    num("TextureRepeatV", "Appearance", 1.),
    num("TextureRotation", "Appearance", 0.),
    num("TextureOffsetU", "Appearance", 0.),
    num("TextureOffsetV", "Appearance", 0.),
    num("TextureTileSize", "Appearance", 0.),
    num("Reflectance", "Appearance", 0.),
    num("ReflectionRoughness", "Appearance", 0.),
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
    num("GravityScale", "Physics", 1.),
    num("LinearDamping", "Physics", 0.),
    num("AngularDamping", "Physics", 0.),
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
    p("StepHeight", "Character", PropKind::Number(0.8)),
    p("MaxSlopeAngle", "Character", PropKind::Number(45.)),
    p("Ragdoll", "Character", PropKind::Bool(false)),
    p("RagdollOnDeath", "Character", PropKind::Bool(true)),
    p("MoveTarget", "Character", PropKind::Vector3([0.; 3])),
    p("Moving", "Character", PropKind::Bool(false)),
    p("AutoJump", "Character", PropKind::Bool(true)),
];
const ATTACHMENT_PROPS: &[PropDef] = &[
    p("Position", "Transform", PropKind::Vector3([0.; 3])),
    p("Rotation", "Transform", PropKind::Vector3([0.; 3])),
];
const SPAWN_PROPS: &[PropDef] = &[
    p("Visible", "Appearance", PropKind::Bool(true)),
    p("Locked", "Behavior", PropKind::Bool(false)),
    p("Position", "Transform", PropKind::Vector3([0.0, 0.6, 0.0])),
    p("Size", "Transform", PropKind::Vector3([6.0, 1.0, 6.0])),
    p("Enabled", "Behavior", PropKind::Bool(true)),
];
const CAMERA_PROPS: &[PropDef] = &[
    flag("ScriptControlled", "Camera", false),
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
/// saving and loading, which renumbers instance handles. C++ reads and writes them as Instances.
const WELD_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Part0", "Data", PropKind::Text("")),
    p("Part1", "Data", PropKind::Text("")),
];
const JOINT_ENDPOINTS: [PropDef; 3] = [
    flag("Enabled", "Behavior", true),
    text("Attachment0", "Joint", ""),
    text("Attachment1", "Joint", ""),
];
const AXIS_JOINT: [PropDef; 4] = [
    flag("Enabled", "Behavior", true),
    text("Attachment0", "Joint", ""),
    text("Attachment1", "Joint", ""),
    vec3("Axis", "Joint", [1., 0., 0.]),
];
const JOINT_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Attachment0", "Joint", PropKind::Text("")),
    p("Attachment1", "Joint", PropKind::Text("")),
    p("Axis", "Joint", PropKind::Vector3([1., 0., 0.])),
    p("Length", "Joint", PropKind::Number(4.)),
    p("Stiffness", "Joint", PropKind::Number(150.)),
    p("Damping", "Joint", PropKind::Number(12.)),
];
const HINGE_PROPS: &[PropDef] = &[
    flag("Enabled", "Behavior", true),
    text("Attachment0", "Joint", ""),
    text("Attachment1", "Joint", ""),
    vec3("Axis", "Joint", [1., 0., 0.]),
    num("Length", "Joint", 4.),
    num("Stiffness", "Joint", 150.),
    num("Damping", "Joint", 12.),
    flag("LimitsEnabled", "Limits", false),
    num("LowerAngle", "Limits", -45.),
    num("UpperAngle", "Limits", 45.),
    flag("CollideConnected", "Behavior", true),
];
const BALL_PROPS: &[PropDef] = &[
    flag("Enabled", "Behavior", true),
    text("Attachment0", "Joint", ""),
    text("Attachment1", "Joint", ""),
    vec3("Axis", "Joint", [1., 0., 0.]),
    num("Length", "Joint", 4.),
    num("Stiffness", "Joint", 150.),
    num("Damping", "Joint", 12.),
    flag("LimitsEnabled", "Limits", false),
    num("LowerAngle", "Limits", -45.),
    num("UpperAngle", "Limits", 45.),
    flag("TwistLimitsEnabled", "Limits", false),
    num("TwistLowerAngle", "Limits", -45.),
    num("TwistUpperAngle", "Limits", 45.),
    flag("CollideConnected", "Behavior", true),
];
const VECTOR_MOVER_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Vector", "Mover", PropKind::Vector3([0.; 3])),
];
const ALIGN_POSITION_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Position", "Mover", PropKind::Vector3([0.; 3])),
    p("Responsiveness", "Mover", PropKind::Number(10.)),
    p("MaxVelocity", "Mover", PropKind::Number(100.)),
];
const ALIGN_ORIENTATION_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Rotation", "Mover", PropKind::Vector3([0.; 3])),
    p("Responsiveness", "Mover", PropKind::Number(10.)),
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

const ROLL_OFF: &[&str] = &["Inverse", "Linear", "LinearSquare", "InverseTapered"];
/// `TimeLength` is writable because Purna has no audio decoder to read it from the asset.
const CHORUS_SOUND_EFFECT_PROPS: &[PropDef] = &[
    num("Depth", "Sound", 0.5),
    num("Mix", "Sound", 0.5),
    num("Rate", "Sound", 1.5),
];
const COMPRESSOR_SOUND_EFFECT_PROPS: &[PropDef] = &[
    num("Attack", "Sound", 0.01),
    num("Release", "Sound", 0.1),
    num("Ratio", "Sound", 4.0),
    num("Threshold", "Sound", -18.0),
    num("GainMakeup", "Sound", 0.0),
];
const AUDIO_COMPRESSOR_PROPS: &[PropDef] = &[
    num("Attack", "Sound", 0.01),
    num("Release", "Sound", 0.1),
    num("Ratio", "Sound", 4.0),
    num("Threshold", "Sound", -18.0),
    num("MakeupGain", "Sound", 0.0),
];
const DISTORTION_SOUND_EFFECT_PROPS: &[PropDef] = &[num("Level", "Sound", 0.5)];
const ECHO_SOUND_EFFECT_PROPS: &[PropDef] = &[
    num("Delay", "Sound", 0.35),
    num("Feedback", "Sound", 0.4),
    num("DryLevel", "Sound", 0.0),
    num("WetLevel", "Sound", -6.0),
];
const AUDIO_ECHO_PROPS: &[PropDef] = &[
    num("DelayTime", "Sound", 0.35),
    num("Feedback", "Sound", 0.4),
    num("DryLevel", "Sound", 0.0),
    num("WetLevel", "Sound", -6.0),
];
const EQUALIZER_SOUND_EFFECT_PROPS: &[PropDef] = &[
    num("LowGain", "Sound", 0.0),
    num("MidGain", "Sound", 0.0),
    num("HighGain", "Sound", 0.0),
];
const FLANGE_SOUND_EFFECT_PROPS: &[PropDef] = &[
    num("Depth", "Sound", 0.5),
    num("Mix", "Sound", 0.5),
    num("Rate", "Sound", 0.5),
];
const REVERB_SOUND_EFFECT_PROPS: &[PropDef] = &[
    num("DecayTime", "Sound", 1.5),
    num("DryLevel", "Sound", 0.0),
    num("WetLevel", "Sound", -10.0),
];
const TREMOLO_SOUND_EFFECT_PROPS: &[PropDef] = &[
    num("Depth", "Sound", 0.6),
    num("Frequency", "Sound", 5.0),
    num("Duty", "Sound", 0.5),
];
const AUDIO_FADER_PROPS: &[PropDef] = &[num("Volume", "Sound", 1.0)];
const AUDIO_LIMITER_PROPS: &[PropDef] = &[
    num("MaxLevel", "Sound", -1.0),
    num("Release", "Sound", 0.05),
];
const AUDIO_FILTER_PROPS: &[PropDef] = &[
    num("Frequency", "Sound", 2000.0),
    choice("FilterType", "Sound", &["Lowpass", "Highpass"], 0),
];
const SOUND_SWITCH: &[PropDef] = &[
    flag("Enabled", "Behavior", true),
    num("Priority", "Behavior", 0.),
];
const AUDIO_SWITCH: &[PropDef] = &[
    flag("Bypass", "Behavior", false),
    num("Priority", "Behavior", 0.),
];
const SOUND_PROPS: &[PropDef] = &[
    p("SoundId", "Data", PropKind::Text("")),
    p("Volume", "Data", PropKind::Number(0.5)),
    p("PlaybackSpeed", "Data", PropKind::Number(1.)),
    p("Looped", "Data", PropKind::Bool(false)),
    p("Playing", "Data", PropKind::Bool(false)),
    p("TimePosition", "Data", PropKind::Number(0.)),
    p("TimeLength", "Data", PropKind::Number(0.)),
    p("PlayOnRemove", "Behavior", PropKind::Bool(false)),
    p("SoundGroup", "Data", PropKind::Text("")),
    p("RollOffMode", "Emitter", PropKind::Enum(ROLL_OFF, 0)),
    p("RollOffMinDistance", "Emitter", PropKind::Number(10.)),
    p("RollOffMaxDistance", "Emitter", PropKind::Number(10000.)),
];
const SOUND_GROUP_PROPS: &[PropDef] = &[p("Volume", "Data", PropKind::Number(1.))];
/// `Length` and `Looped` stand in for what Roblox reads from the animation asset.
const ANIMATION_PROPS: &[PropDef] = &[
    p("AnimationId", "Data", PropKind::Text("")),
    p("Length", "Data", PropKind::Number(1.)),
    p("Looped", "Data", PropKind::Bool(false)),
];
const FACES: &[&str] = &["Right", "Top", "Back", "Left", "Bottom", "Front"];
const DECAL_PROPS: &[PropDef] = &[
    p("Texture", "Appearance", PropKind::Text("")),
    p("Face", "Appearance", PropKind::Enum(FACES, 5)),
    p("Color3", "Appearance", PropKind::Color3([1.; 3])),
    p("Transparency", "Appearance", PropKind::Number(0.)),
    p("ZIndex", "Appearance", PropKind::Number(1.)),
];
const TEXTURE_PROPS: &[PropDef] = &[
    p("Texture", "Appearance", PropKind::Text("")),
    p("Face", "Appearance", PropKind::Enum(FACES, 5)),
    p("Color3", "Appearance", PropKind::Color3([1.; 3])),
    p("Transparency", "Appearance", PropKind::Number(0.)),
    p("ZIndex", "Appearance", PropKind::Number(1.)),
    p("StudsPerTileU", "Tiling", PropKind::Number(2.)),
    p("StudsPerTileV", "Tiling", PropKind::Number(2.)),
    p("OffsetStudsU", "Tiling", PropKind::Number(0.)),
    p("OffsetStudsV", "Tiling", PropKind::Number(0.)),
];
const FIRE_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Color", "Appearance", PropKind::Color3([0.93, 0.55, 0.27])),
    p(
        "SecondaryColor",
        "Appearance",
        PropKind::Color3([0.55, 0.31, 0.22]),
    ),
    p("Size", "Appearance", PropKind::Number(5.)),
    p("Heat", "Appearance", PropKind::Number(9.)),
    p("TimeScale", "Behavior", PropKind::Number(1.)),
    text("SizeCurve", "Curves", ""),
    text("TransparencyCurve", "Curves", ""),
    text("ColorCurve", "Curves", ""),
];
const SMOKE_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Color", "Appearance", PropKind::Color3([0.5; 3])),
    p("Opacity", "Appearance", PropKind::Number(0.5)),
    p("RiseVelocity", "Appearance", PropKind::Number(1.)),
    p("Size", "Appearance", PropKind::Number(1.)),
    p("TimeScale", "Behavior", PropKind::Number(1.)),
];
const SPARKLES_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p(
        "SparkleColor",
        "Appearance",
        PropKind::Color3([0.56, 0.1, 1.]),
    ),
    p("TimeScale", "Behavior", PropKind::Number(1.)),
];
/// `Attachment0`/`Attachment1` hold dotted full names, like `WeldConstraint.Part0`.
const BEAM_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Attachment0", "Data", PropKind::Text("")),
    p("Attachment1", "Data", PropKind::Text("")),
    p("Color", "Appearance", PropKind::Color3([1.; 3])),
    p("Transparency", "Appearance", PropKind::Number(0.)),
    p("Width0", "Appearance", PropKind::Number(1.)),
    p("Width1", "Appearance", PropKind::Number(1.)),
    p("Segments", "Appearance", PropKind::Number(10.)),
    p("CurveSize0", "Appearance", PropKind::Number(0.)),
    p("CurveSize1", "Appearance", PropKind::Number(0.)),
    p("FaceCamera", "Appearance", PropKind::Bool(false)),
    p("LightEmission", "Appearance", PropKind::Number(0.)),
    p("LightInfluence", "Appearance", PropKind::Number(1.)),
    p("Texture", "Appearance", PropKind::Text("")),
    p("TextureLength", "Appearance", PropKind::Number(1.)),
    p("TextureSpeed", "Appearance", PropKind::Number(1.)),
];
const TRAIL_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Attachment0", "Data", PropKind::Text("")),
    p("Attachment1", "Data", PropKind::Text("")),
    p("Color", "Appearance", PropKind::Color3([1.; 3])),
    p("Transparency", "Appearance", PropKind::Number(0.)),
    p("Lifetime", "Appearance", PropKind::Number(2.)),
    p("MinLength", "Appearance", PropKind::Number(0.1)),
    p("MaxLength", "Appearance", PropKind::Number(0.)),
    p("FaceCamera", "Appearance", PropKind::Bool(true)),
    p("LightEmission", "Appearance", PropKind::Number(0.)),
    p("LightInfluence", "Appearance", PropKind::Number(1.)),
    p("Texture", "Appearance", PropKind::Text("")),
];
/// `Lifetime` is the average life in seconds (Roblox stores a NumberRange).
const EMITTER_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Rate", "Emission", PropKind::Number(20.)),
    p("Lifetime", "Emission", PropKind::Number(1.)),
    p("Speed", "Emission", PropKind::Number(5.)),
    p("EmissionDirection", "Emission", PropKind::Enum(FACES, 1)),
    num("SpreadAngle", "Emission", 12.),
    p("Acceleration", "Emission", PropKind::Vector3([0.; 3])),
    p("Drag", "Emission", PropKind::Number(0.)),
    p("Rotation", "Emission", PropKind::Number(0.)),
    num("RotSpeed", "Emission", 0.),
    p("Size", "Appearance", PropKind::Number(1.)),
    p("Color", "Appearance", PropKind::Color3([1.; 3])),
    p("Transparency", "Appearance", PropKind::Number(0.)),
    p("Texture", "Appearance", PropKind::Text("")),
    p("LightEmission", "Appearance", PropKind::Number(0.)),
    p("ZOffset", "Appearance", PropKind::Number(0.)),
    p("LockedToPart", "Behavior", PropKind::Bool(false)),
    p("TimeScale", "Behavior", PropKind::Number(1.)),
    text("SizeCurve", "Curves", ""),
    text("TransparencyCurve", "Curves", ""),
    text("ColorCurve", "Curves", ""),
];
const SEAT_PROPS: &[PropDef] = &[p("Disabled", "Behavior", PropKind::Bool(false))];
const BODY_THRUST: &[PropDef] = &[
    flag("Enabled", "Behavior", true),
    vec3("Force", "Motion", [0.; 3]),
    vec3("Location", "Motion", [0.; 3]),
];
const BODY_GYRO: &[PropDef] = &[
    flag("Enabled", "Behavior", true),
    vec3("Position", "Transform", [0.; 3]),
    vec3("Rotation", "Transform", [0.; 3]),
    vec3("MaxTorque", "Motion", [4000.; 3]),
    num("P", "Motion", 3000.),
    num("D", "Motion", 500.),
];
const BODY_COLORS: &[PropDef] = &[
    rgb("HeadColor3", "Appearance", [0.64; 3]),
    rgb("TorsoColor3", "Appearance", [0.64; 3]),
    rgb("LeftArmColor3", "Appearance", [0.64; 3]),
    rgb("RightArmColor3", "Appearance", [0.64; 3]),
    rgb("LeftLegColor3", "Appearance", [0.64; 3]),
    rgb("RightLegColor3", "Appearance", [0.64; 3]),
];
const SHIELD: &[PropDef] = &[flag("Visible", "Appearance", true)];
const BLAST: &[PropDef] = &[
    flag("Visible", "Appearance", true),
    vec3("Position", "Transform", [0.; 3]),
    num("BlastPressure", "Behavior", 500000.),
    num("BlastRadius", "Behavior", 10.),
];
const SURFACE_SELECTION_PROPS: &[PropDef] = &[choice(
    "TargetSurface",
    "Data",
    &["Right", "Top", "Back", "Left", "Bottom", "Front"],
    1,
)];
const BOX_HANDLE_ADORNMENT_PROPS: &[PropDef] = &[vec3("Size", "Data", [3.; 3])];
const SPHERE_HANDLE_ADORNMENT_PROPS: &[PropDef] = &[num("Radius", "Data", 1.)];
const CYLINDER_HANDLE_ADORNMENT_PROPS: &[PropDef] =
    &[num("Radius", "Data", 1.), num("Height", "Data", 2.)];
const CONE_HANDLE_ADORNMENT_PROPS: &[PropDef] =
    &[num("Radius", "Data", 1.), num("Height", "Data", 2.)];
const LINE_HANDLE_ADORNMENT_PROPS: &[PropDef] = &[num("Length", "Data", 4.)];
const PYRAMID_HANDLE_ADORNMENT_PROPS: &[PropDef] = &[
    num("Radius", "Data", 1.),
    num("Height", "Data", 2.),
    num("Sides", "Data", 4.),
];
const PARABOLA_ADORNMENT_PROPS: &[PropDef] = &[
    num("A", "Data", -0.3),
    num("B", "Data", 1.),
    num("C", "Data", 0.),
    num("Range", "Data", 6.),
];
const IMAGE_HANDLE_ADORNMENT_PROPS: &[PropDef] = &[
    text("Image", "Data", ""),
    num("Width", "Data", 2.),
    num("Height", "Data", 2.),
];
const NETWORK_SETTINGS: &[PropDef] = &[
    flag("Enabled", "Behavior", true),
    num("InboundNetworkMinDelayMs", "Simulation", 0.),
    num("OutboundNetworkMinDelayMs", "Simulation", 0.),
    num("InboundNetworkLossPercent", "Simulation", 0.),
    num("OutboundNetworkLossPercent", "Simulation", 0.),
];
const TONEMAPPER: &[PropDef] = &[
    flag("Enabled", "Behavior", true),
    choice(
        "TonemapperPreset",
        "Appearance",
        &["Default", "Reinhard", "Linear"],
        0,
    ),
    num("Exposure", "Appearance", 0.),
];
const TIMELINE: &[PropDef] = &[
    flag("Playing", "Animation", true),
    flag("Looped", "Animation", true),
    num("Duration", "Animation", 1.),
    num("TimePosition", "Animation", 0.),
    num("Speed", "Animation", 1.),
    choice(
        "Interpolation",
        "Animation",
        &[
            "Linear", "Smooth", "Step", "EaseIn", "EaseOut", "Smoother", "Sine",
        ],
        0,
    ),
    text("LastMarker", "Animation", ""),
    num("MarkerCount", "Animation", 0.),
];
const KEY_TIME: &[PropDef] = &[num("Time", "Animation", 0.)];
const KEY_MARK: &[PropDef] = &[num("Time", "Animation", 0.), text("Value", "Animation", "")];
const VECTOR_KEY: &[PropDef] = &[
    num("Time", "Animation", 0.),
    choice(
        "Channel",
        "Animation",
        &["Position", "Rotation", "Size", "Color"],
        0,
    ),
    vec3("Vector", "Animation", [0.; 3]),
];
const NUMBER_KEY: &[PropDef] = &[
    num("Time", "Animation", 0.),
    choice(
        "Channel",
        "Animation",
        &[
            "Transparency",
            "Reflectance",
            "ReflectionRoughness",
            "FieldOfView",
        ],
        0,
    ),
    num("Value", "Animation", 0.),
];
const CURVE: &[PropDef] = &[flag("Enabled", "Behavior", true)];
const VISUAL_MESH_PROPS: &[PropDef] = &[
    flag("Enabled", "Behavior", true),
    vec3("Scale", "Appearance", [1.; 3]),
    vec3("Offset", "Appearance", [0.; 3]),
    rgb("VertexColor", "Appearance", [1.; 3]),
];
const MARKER_PROPS: &[PropDef] = &[
    flag("Visible", "Appearance", true),
    flag("AlwaysOnTop", "Appearance", true),
    rgb("Color3", "Appearance", [0.16, 0.75, 1.]),
    num("Transparency", "Appearance", 0.),
    num("Thickness", "Appearance", 2.),
    vec3("Offset", "Data", [0.; 3]),
];
const HIGHLIGHT: &[PropDef] = &[
    flag("Enabled", "Behavior", true),
    rgb("FillColor", "Appearance", [1., 0.35, 0.1]),
    num("FillTransparency", "Appearance", 0.7),
    rgb("OutlineColor", "Appearance", [1.; 3]),
    num("OutlineTransparency", "Appearance", 0.),
    num("LineThickness", "Appearance", 2.),
    choice("DepthMode", "Appearance", &["AlwaysOnTop", "Occluded"], 0),
];
const BODY_FORCE: &[PropDef] = &[
    flag("Enabled", "Behavior", true),
    vec3("Force", "Motion", [0.; 3]),
];
const BODY_VELOCITY: &[PropDef] = &[
    flag("Enabled", "Behavior", true),
    vec3("Velocity", "Motion", [0.; 3]),
    vec3("MaxForce", "Motion", [4000.; 3]),
    num("P", "Motion", 1250.),
];
const BODY_SPIN: &[PropDef] = &[
    flag("Enabled", "Behavior", true),
    vec3("AngularVelocity", "Motion", [0.; 3]),
    vec3("MaxTorque", "Motion", [4000.; 3]),
    num("P", "Motion", 1250.),
];
const BODY_POSITION: &[PropDef] = &[
    flag("Enabled", "Behavior", true),
    vec3("Position", "Motion", [0.; 3]),
    vec3("MaxForce", "Motion", [4000.; 3]),
    num("P", "Motion", 10000.),
    num("D", "Motion", 1250.),
];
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
    p("ShowWheels", "Appearance", PropKind::Bool(true)),
    num("SuspensionStiffness", "Suspension", 220.),
    num("Compression", "Suspension", 0.83),
    num("Rebound", "Suspension", 0.88),
    num("TireGrip", "Drive", 10.5),
    num("LateralGrip", "Drive", 1.),
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("WheelRadius", "Suspension", PropKind::Number(0.55)),
    p("Travel", "Suspension", PropKind::Number(0.6)),
    p("Force", "Drive", PropKind::Number(0.)),
    p("Steer", "Drive", PropKind::Number(0.)),
    p("Brake", "Drive", PropKind::Number(0.)),
    num("MotorPower", "Controls", 0.),
    num("BrakePower", "Controls", 1500.),
    num("Throttle", "Controls", 0.),
    num("Steering", "Controls", 0.),
    flag("HandBrake", "Controls", false),
    num("MaxSteerAngle", "Controls", 30.),
    num("SteerSpeed", "Controls", 90.),
    num("MaxSpeed", "Controls", 0.),
    num("RollResistance", "Controls", 0.),
];
const MODULE_PROPS: &[PropDef] = &[p("Source", "Data", PropKind::Text("// C++ module\n"))];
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
        PropKind::Text(
            "#include <Purna.hpp>\n\nvoid Start() {\n    std::cout << \"Hello, Purna!\" << std::endl;\n}\n",
        ),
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
const SURFACE_LIGHT: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Face", "Light", PropKind::Enum(FACES, 5)),
    p("Brightness", "Light", PropKind::Number(1.)),
    p("Range", "Light", PropKind::Number(16.)),
    p("Angle", "Light", PropKind::Number(90.)),
    p("Color", "Light", PropKind::Color3([1.; 3])),
];
const BLOOM_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Intensity", "Appearance", PropKind::Number(1.)),
    p("Size", "Appearance", PropKind::Number(24.)),
    p("Threshold", "Appearance", PropKind::Number(2.)),
];
const COLOR_CORRECTION_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Brightness", "Appearance", PropKind::Number(0.)),
    p("Contrast", "Appearance", PropKind::Number(0.)),
    p("Saturation", "Appearance", PropKind::Number(0.)),
    p("TintColor", "Appearance", PropKind::Color3([1.; 3])),
];
const BLUR_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Size", "Appearance", PropKind::Number(24.)),
];
const SUN_RAYS_PROPS: &[PropDef] = &[
    p("Enabled", "Behavior", PropKind::Bool(true)),
    p("Intensity", "Appearance", PropKind::Number(0.25)),
    p("Spread", "Appearance", PropKind::Number(1.)),
];
const SHADOW_QUALITY: &[&str] = &["Off", "Low", "High"];
const LIGHTING_PROPS: &[PropDef] = &[
    p(
        "ShadowQuality",
        "Graphics",
        PropKind::Enum(SHADOW_QUALITY, 2),
    ),
    p("AmbientOcclusion", "Graphics", PropKind::Bool(false)),
    p("FogEnabled", "Graphics", PropKind::Bool(true)),
    p("ReflectionsEnabled", "Graphics", PropKind::Bool(true)),
    p("IndirectLighting", "Graphics", PropKind::Bool(false)),
    num("IndirectSamples", "Graphics", 1.),
    num("IndirectRadius", "Graphics", 32.),
    num("IndirectIntensity", "Graphics", 1.),
    p("LevelOfDetail", "Graphics", PropKind::Bool(true)),
    p("ClusterCulling", "Graphics", PropKind::Bool(true)),
    num("ReflectionSamples", "Appearance", 1.),
    num("EnvironmentSpecularScale", "Appearance", 1.),
    p("ShadowSoftness", "Appearance", PropKind::Number(0.6)),
    p("Brightness", "Appearance", PropKind::Number(2.0)),
    p("ClockTime", "Appearance", PropKind::Number(14.0)),
    p(
        "Ambient",
        "Appearance",
        PropKind::Color3([0.27, 0.27, 0.27]),
    ),
    p("FogColor", "Fog", PropKind::Color3([0.75, 0.75, 0.75])),
    p("FogStart", "Fog", PropKind::Number(0.0)),
    p("FogEnd", "Fog", PropKind::Number(100_000.0)),
];
const ATMOSPHERE_PROPS: &[PropDef] = &[
    p("Density", "Appearance", PropKind::Number(0.395)),
    p(
        "Color",
        "Appearance",
        PropKind::Color3([0.7843, 0.6667, 0.4235]),
    ),
];

const fn flag(name: &'static str, category: &'static str, default: bool) -> PropDef {
    p(name, category, PropKind::Bool(default))
}
const fn num(name: &'static str, category: &'static str, default: f64) -> PropDef {
    p(name, category, PropKind::Number(default))
}
const fn text(name: &'static str, category: &'static str, default: &'static str) -> PropDef {
    p(name, category, PropKind::Text(default))
}
const fn rgb(name: &'static str, category: &'static str, default: [f32; 3]) -> PropDef {
    p(name, category, PropKind::Color3(default))
}
const fn vec3(name: &'static str, category: &'static str, default: [f32; 3]) -> PropDef {
    p(name, category, PropKind::Vector3(default))
}
const fn choice(
    name: &'static str,
    category: &'static str,
    options: &'static [&'static str],
    default: usize,
) -> PropDef {
    p(name, category, PropKind::Enum(options, default))
}
const fn udim(name: &'static str, category: &'static str, scale: f32, offset: f32) -> PropDef {
    p(name, category, PropKind::UDim([scale, offset]))
}
const fn udim2(name: &'static str, category: &'static str, value: [f32; 4]) -> PropDef {
    p(name, category, PropKind::UDim2(value))
}

const X_ALIGN: &[&str] = &["Left", "Center", "Right"];
const Y_ALIGN: &[&str] = &["Top", "Center", "Bottom"];
const SCALE_TYPE: &[&str] = &["Stretch", "Slice", "Tile", "Fit", "Crop"];
const FILL: &[&str] = &["Horizontal", "Vertical"];
const SORT: &[&str] = &["Name", "Custom", "LayoutOrder"];

const SCREEN_PROPS: &[PropDef] = &[
    num("DisplayOrder", "Data", 0.),
    flag("IgnoreGuiInset", "Data", false),
    flag("ResetOnSpawn", "Behavior", true),
];
const GUI_OBJECT_PROPS: &[PropDef] = &[
    flag("Visible", "Appearance", true),
    udim2("Position", "Transform", [0.; 4]),
    udim2("Size", "Transform", [0., 200., 0., 50.]),
    vec3("AnchorPoint", "Transform", [0.; 3]),
    rgb("BackgroundColor3", "Appearance", [0.64, 0.635, 0.647]),
    num("BackgroundTransparency", "Appearance", 0.),
    rgb("BorderColor3", "Appearance", [0.1, 0.16, 0.2]),
    num("BorderSizePixel", "Appearance", 0.),
    num("ZIndex", "Appearance", 1.),
    num("LayoutOrder", "Data", 0.),
    flag("ClipsDescendants", "Appearance", false),
];
macro_rules! text_props {
    ($($extra:expr),*) => {
        &[
            rgb("TextColor3", "Text", [0.11, 0.11, 0.13]),
            num("TextSize", "Text", 14.),
            num("TextTransparency", "Text", 0.),
            choice("TextXAlignment", "Text", X_ALIGN, 1),
            choice("TextYAlignment", "Text", Y_ALIGN, 1),
            flag("TextWrapped", "Text", false),
            flag("TextScaled", "Text", false),
            $($extra),*
        ]
    };
}
const TEXT_PROPS: &[PropDef] = text_props!();
const TEXT_BUTTON_PROPS: &[PropDef] = text_props!(
    flag("AutoButtonColor", "Behavior", true),
    flag("Active", "Behavior", true)
);
const TEXT_BOX_PROPS: &[PropDef] = text_props!(
    text("PlaceholderText", "Text", ""),
    flag("ClearTextOnFocus", "Behavior", true),
    flag("TextEditable", "Behavior", true),
    flag("MultiLine", "Behavior", false)
);
const IMAGE_PROPS: &[PropDef] = &[
    text("Image", "Image", ""),
    rgb("ImageColor3", "Image", [1.; 3]),
    num("ImageTransparency", "Image", 0.),
    choice("ScaleType", "Image", SCALE_TYPE, 0),
];
const IMAGE_BUTTON_PROPS: &[PropDef] = &[
    text("Image", "Image", ""),
    rgb("ImageColor3", "Image", [1.; 3]),
    num("ImageTransparency", "Image", 0.),
    choice("ScaleType", "Image", SCALE_TYPE, 0),
    flag("AutoButtonColor", "Behavior", true),
    flag("Active", "Behavior", true),
];
const SCROLL_PROPS: &[PropDef] = &[
    udim2("CanvasSize", "Scrolling", [0., 0., 2., 0.]),
    vec3("CanvasPosition", "Scrolling", [0.; 3]),
    num("ScrollBarThickness", "Scrolling", 12.),
    flag("ScrollingEnabled", "Scrolling", true),
    choice("ScrollingDirection", "Scrolling", &["X", "Y", "XY"], 2),
    choice(
        "AutomaticCanvasSize",
        "Scrolling",
        &["None", "X", "Y", "XY"],
        0,
    ),
];
const BILLBOARD_PROPS: &[PropDef] = &[
    flag("Enabled", "Behavior", true),
    udim2("Size", "Transform", [0., 200., 0., 50.]),
    vec3("StudsOffset", "Transform", [0.; 3]),
    flag("AlwaysOnTop", "Appearance", false),
    num("MaxDistance", "Behavior", 1000.),
    text("Adornee", "Data", ""),
];
const SURFACE_GUI_PROPS: &[PropDef] = &[
    flag("Enabled", "Behavior", true),
    choice("Face", "Data", FACES, 5),
    num("PixelsPerStud", "Data", 50.),
    flag("AlwaysOnTop", "Appearance", false),
    text("Adornee", "Data", ""),
];
const LIST_LAYOUT_PROPS: &[PropDef] = &[
    choice("FillDirection", "Layout", FILL, 1),
    udim("Padding", "Layout", 0., 0.),
    choice("HorizontalAlignment", "Layout", X_ALIGN, 0),
    choice("VerticalAlignment", "Layout", Y_ALIGN, 0),
    choice("SortOrder", "Layout", SORT, 2),
];
const GRID_LAYOUT_PROPS: &[PropDef] = &[
    udim2("CellSize", "Layout", [0., 100., 0., 100.]),
    udim2("CellPadding", "Layout", [0., 5., 0., 5.]),
    choice("FillDirection", "Layout", FILL, 0),
    num("FillDirectionMaxCells", "Layout", 0.),
    choice("HorizontalAlignment", "Layout", X_ALIGN, 0),
    choice("VerticalAlignment", "Layout", Y_ALIGN, 0),
    choice("SortOrder", "Layout", SORT, 2),
];
const PADDING_PROPS: &[PropDef] = &[
    udim("PaddingLeft", "Layout", 0., 0.),
    udim("PaddingRight", "Layout", 0., 0.),
    udim("PaddingTop", "Layout", 0., 0.),
    udim("PaddingBottom", "Layout", 0., 0.),
];
const CORNER_PROPS: &[PropDef] = &[udim("CornerRadius", "Appearance", 0., 8.)];
const STROKE_PROPS: &[PropDef] = &[
    flag("Enabled", "Behavior", true),
    rgb("Color", "Appearance", [0.; 3]),
    num("Thickness", "Appearance", 1.),
    num("Transparency", "Appearance", 0.),
];
const SIZE_LIMITS: &[PropDef] = &[
    vec3("MinSize", "Data", [0.; 3]),
    vec3("MaxSize", "Data", [1_000_000., 1_000_000., 0.]),
];
const FONT_LIMITS: &[PropDef] = &[
    num("MinTextSize", "Data", 1.),
    num("MaxTextSize", "Data", 100.),
];
const SCALE_PROPS: &[PropDef] = &[num("Scale", "Data", 1.)];
const ASPECT_PROPS: &[PropDef] = &[
    num("AspectRatio", "Data", 1.),
    choice(
        "AspectType",
        "Data",
        &["FitWithinMaxSize", "ScaleWithParentSize"],
        0,
    ),
    choice("DominantAxis", "Data", &["Width", "Height"], 0),
];
const GRADIENT_PROPS: &[PropDef] = &[
    flag("Enabled", "Behavior", true),
    rgb("Color0", "Appearance", [1.; 3]),
    rgb("Color1", "Appearance", [0.4; 3]),
    num("Rotation", "Appearance", 0.),
];

/// Skybox images are stored for compatibility; `HorizonColor`/`ZenithColor` (Purna) drive the sky.
const SKY_PROPS: &[PropDef] = &[
    text("SkyboxBk", "Appearance", ""),
    text("SkyboxDn", "Appearance", ""),
    text("SkyboxFt", "Appearance", ""),
    text("SkyboxLf", "Appearance", ""),
    text("SkyboxRt", "Appearance", ""),
    text("SkyboxUp", "Appearance", ""),
    rgb("HorizonColor", "Appearance", [0.89, 0.93, 0.96]),
    rgb("ZenithColor", "Appearance", [0.39, 0.66, 0.95]),
    num("SunAngularSize", "Appearance", 21.),
    num("StarCount", "Appearance", 3000.),
    flag("CelestialBodiesShown", "Appearance", true),
];
const CLOUDS_PROPS: &[PropDef] = &[
    flag("Enabled", "Behavior", true),
    num("Cover", "Appearance", 0.5),
    num("Density", "Appearance", 0.7),
    rgb("Color", "Appearance", [1.; 3]),
];
const DEPTH_OF_FIELD_PROPS: &[PropDef] = &[
    flag("Enabled", "Behavior", true),
    num("FarIntensity", "Data", 0.75),
    num("NearIntensity", "Data", 0.75),
    num("FocusDistance", "Data", 20.),
    num("InFocusRadius", "Data", 10.),
];
const DESCRIPTION_PROPS: &[PropDef] = &[
    rgb("HeadColor", "BodyColors", [0.64; 3]),
    rgb("TorsoColor", "BodyColors", [0.64; 3]),
    rgb("LeftArmColor", "BodyColors", [0.64; 3]),
    rgb("RightArmColor", "BodyColors", [0.64; 3]),
    rgb("LeftLegColor", "BodyColors", [0.64; 3]),
    rgb("RightLegColor", "BodyColors", [0.64; 3]),
    num("HeightScale", "Scale", 1.),
    num("WidthScale", "Scale", 1.),
    num("DepthScale", "Scale", 1.),
    num("HeadScale", "Scale", 1.),
];
const SURFACE_APPEARANCE_PROPS: &[PropDef] = &[
    text("ColorMap", "Appearance", ""),
    text("NormalMap", "Appearance", ""),
    text("MetalnessMap", "Appearance", ""),
    text("RoughnessMap", "Appearance", ""),
    rgb("Color", "Appearance", [1.; 3]),
    choice("AlphaMode", "Appearance", &["Overlay", "Transparency"], 0),
];
const TEAM_PROPS: &[PropDef] = &[
    rgb("TeamColor", "Data", [0.95, 0.95, 0.95]),
    flag("AutoAssignable", "Behavior", true),
];
/// `Team` is the full name of a Team, like the other Instance references.
const PLAYER_PROPS: &[PropDef] = &[
    text("Team", "Team", ""),
    rgb("TeamColor", "Team", [1.; 3]),
    flag("Neutral", "Team", true),
];
const SPAWN_TEAM_PROPS: &[PropDef] = &[
    flag("Neutral", "Team", true),
    rgb("TeamColor", "Team", [0.95, 0.95, 0.95]),
];
const SOUND_SERVICE_PROPS: &[PropDef] = &[
    choice(
        "AmbientReverb",
        "Data",
        &[
            "NoReverb",
            "GenericReverb",
            "Room",
            "Hallway",
            "Cave",
            "Arena",
        ],
        0,
    ),
    num("DistanceFactor", "Data", 3.33),
    num("DopplerScale", "Data", 1.),
    num("RolloffScale", "Data", 1.),
    flag("RespectFilteringEnabled", "Behavior", true),
];
/// Run-length encoded cells; see [`crate::terrain`].
const TERRAIN_PROPS: &[PropDef] = &[text("Voxels", "Data", "")];
/// Purna: the clip of an imported rig and the moment shown; `AnimationPlaying` loops it in Play.
const MESH_ANIMATION_PROPS: &[PropDef] = &[
    text("AnimationClip", "Animation", ""),
    text("AnimationLayers", "Animation", ""),
    text("AnimationIK", "Animation", ""),
    num("AnimationTime", "Animation", 0.),
    flag("AnimationPlaying", "Animation", false),
    flag("AnimationLooped", "Animation", true),
    num("AnimationSpeed", "Animation", 1.),
];

/// Regional loading for large worlds. Only what lies within the radius of the camera is drawn,
/// and unanchored bodies beyond it of the player are frozen.
const STREAMING_PROPS: &[PropDef] = &[
    // Projects saved before the setting existed retain the original step.
    num("PhysicsHz", "Physics", 240.),
    p("StreamingEnabled", "Streaming", PropKind::Bool(false)),
    p(
        "StreamingTargetRadius",
        "Streaming",
        PropKind::Number(1024.),
    ),
];
