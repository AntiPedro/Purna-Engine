# Roblox class coverage plan

`data/schema/classes.json` holds the full Roblox class list; `purna_support` says how much of each class Purna implements (`placeholder` classes cannot be created from C++ or the AI assistant). Native overrides in `purna_core/src/schema.rs` supersede the imported support flags. Run `purna parity` for current counts. Full means the Purna contract, not Roblox API parity. Each batch promotes classes only together with C++ tests.

| Batch | Classes | State |
|---|---|---|
| 0 | Part, MeshPart, Model, Folder, Humanoid, lights, scripts, GUI basics, Camera, services | existing |
| 1 | IntValue, NumberValue, StringValue, BoolValue, Color3Value, Vector3Value, ObjectValue, CFrameValue, BindableEvent, BindableFunction, Debris | done |
| 2 | WeldConstraint, Weld (physics joints); ClickDetector, ProximityPrompt (Play picking and the E key) | done (`partial`) |
| 3 | Sound, SoundGroup, Decal, Texture | done (`partial`: WAV/OGG playback, no decal rendering); SurfaceAppearance planned |
| 4 | Animator, Animation, AnimationTrack; ParticleEmitter, Beam, Trail, Fire, Smoke, Sparkles | done (`partial`: projected particle sprites, no particle depth buffer) |
| 7 | Configuration, HttpService | done (`partial`: HttpService is JSON/GUID/URL only, no network) |
| 5a | TextBox, ImageButton, ScrollingFrame, UIListLayout, UIGridLayout, UICorner, UIStroke, UIPadding, UIScale, UIAspectRatioConstraint | written (`partial`), not compiled or tested |
| 5c | UISizeConstraint, UITextSizeConstraint | partial, awaiting CI. UI → Constraints. X/Y bounds apply after aspect sizing, before local scale. Grid spacing stays fixed. Font limits also apply to fixed-size text. |
| 5b | UIGradient, BillboardGui, SurfaceGui | written (`partial`), not compiled or tested |
| 9 | Sky, Clouds, DepthOfFieldEffect, HumanoidDescription, SurfaceAppearance, Teams, Team, SoundService | written (`partial`), not compiled or tested |
| 11 | BodyForce, BodyVelocity, BodyAngularVelocity, BodyPosition, BodyGyro, BodyThrust, BodyColors, ForceField, Explosion, Highlight | partial. Six body movers and four character or gameplay effects. |
| 10 | Terrain | written (`partial`), not compiled or tested |
| 6a | RemoteEvent, RemoteFunction (cross-VM during Play) | done (`partial`) |
| 6b | Tool, Accessory, Seat, VehicleSeat | done (`partial`) |
| 8 | SurfaceLight, BloomEffect, ColorCorrectionEffect, BlurEffect, SunRaysEffect, AnimationController | written (`partial`), not compiled or tested |

Rules: never reorder persisted class IDs, add a C++ assertion per method, and only mark a class `partial`/`full` when its behaviour runs.

## Batch 2 and 6a notes

- `WeldConstraint`/`Weld`: `Part0`/`Part1` are stored as dotted full names (`Workspace.Door.Hinge`) so they survive save/load; C++ reads and writes them as Instances (nil once the target is destroyed or renamed away). The joint freezes the parts' pose at build time and is rebuilt only when the pair changes. `Weld.C0/C1` are not implemented.
- `RemoteEvent`/`RemoteFunction`: during Play the server and client VMs are bridged. `FireServer`, `FireClient`, `FireAllClients`, `OnServerEvent`, `OnClientEvent`, `InvokeServer`, `InvokeClient`, `OnServerInvoke`, `OnClientInvoke` work across them (values: nil, booleans, numbers, strings, Vector3, Instances, Players and nested arrays, dictionaries and CFrames). A single VM, such as the command bar, loops messages back locally. There is one local player, so `FireClient(player, ...)` reaches that client.
- `ProximityPrompt`: `Triggered`, `TriggerEnded`, `PromptShown`, `PromptHidden`, `PromptButtonHoldBegan/Ended`, `InputHoldBegin/End`, `HoldDuration`, `MaxActivationDistance`, `Enabled`, `KeyboardKeyCode` (E, F or R in the editor). No in-world prompt UI is drawn yet.
- `ClickDetector`: `MouseClick`, `RightMouseClick`, `MouseHoverEnter/Leave` fire when the cursor is over the part in Play and the player is within `MaxActivationDistance`. Picking uses the existing renderer pick.

## Batch 6b notes

- Gameplay logic lives in `purna_script/src/gameplay.rs`. The client handles local input and forwards tool, seat and prompt signals to the server.
- `Seat` and `VehicleSeat` are base parts (rendered, simulated, weldable; `ClassName::is_base_part`). A player touching an enabled seat sits down after a 1.5 s exit cool-down; a fresh Space press, `Humanoid.Sit = false`, death or `Disabled` stands up. `Seat:Sit(humanoid)`, `Seat.Occupant`, `Humanoid.SeatPart` and `Humanoid.Seated` work. `VehicleSeat.Throttle/Steer` follow W/S and A/D while seated; unanchored seats use arcade steering unless a dedicated Vehicle controls the chassis. The seated character is pinned (anchored) to the seat; no sit animation yet.
- `Tool`: lives in `Player.Backpack` (a Folder filled from `StarterPack` on spawn) or in a character. `Equipped(mouse)`, `Unequipped`, `Activated`, `Deactivated`, `Tool:Activate()`, `Humanoid:EquipTool/UnequipTools`. In Play, keys 1-9 equip, left mouse activates, Backspace drops (`CanBeDropped`), and a tool lying in Workspace is picked up when its Handle is within 5 studs. The Handle follows the right hand (`GripPos` offsets it). `mouse` is a stub (`Hit`, `X`, `Y`, `Button1Down/Up`). No hotbar GUI yet.
- `Accessory`: `Humanoid:AddAccessory/GetAccessories/RemoveAccessories`, or parent it to a character. The Handle follows Head/UpperTorso/LowerTorso by `AccessoryType`; `AttachmentPos` offsets it.

## Native parts, constraints and movers

`WedgePart`, `CornerWedgePart`, `TrussPart` (a solid block; climbing is not implemented),
`HingeConstraint`, `BallSocketConstraint`, `PrismaticConstraint`, `SpringConstraint`,
`RopeConstraint`, `RodConstraint` (set `Attachment0`/`Attachment1`), `LinearVelocity`,
`AngularVelocity`, `VectorForce`, `Torque`, `AlignPosition`, `AlignOrientation`
(child of a part or of its Attachment). Behavior is simplified compared with Roblox.

## Batch 3, 4 and 7 notes (C++ scripting milestone)

Rust services in `services.rs` are exercised by C++ programs in `class_tests.rs`.

- `Sound`: `Play/Pause/Resume/Stop`, `IsPlaying/IsPaused/IsLoaded`, `Playing`, `TimePosition`, `PlaybackSpeed`, `Looped` and the signals `Played, Paused, Resumed, Stopped, Ended, DidLoop`, plus `SoundService:PlayLocalSound`. Setting `Playing` or `TimePosition` from a script works. **No audio is produced** (no audio device or decoder); `TimeLength` is a writable property because the asset cannot be read. `SoundGroup` holds `Volume` and is referenced through `Sound.SoundGroup`.
- `Animation`/`Animator`/`AnimationTrack`: `Animator:LoadAnimation`, `Humanoid:LoadAnimation` (creates the Animator), `GetPlayingAnimationTracks`, `StepAnimations`, `AnimationPlayed`; tracks have `Play/Stop/AdjustSpeed/AdjustWeight`, `IsPlaying`, `TimePosition`, `Speed`, `WeightCurrent/Target` with fades, `Priority`, `Looped`, `Stopped/Ended/DidLoop`. `Animation.Length` and `Animation.Looped` are Purna properties that stand in for the animation asset; **no bones are posed yet**. `Enum.AnimationPriority`, `Enum.NormalId`, `Enum.RollOffMode` were added.
- `ParticleEmitter`: `Emit`, `Clear`, `Enabled`, `Rate`, `Lifetime` (seconds), and `GetParticleCount()` (Purna extension) run a logical particle pool; nothing is drawn. `Fire`, `Smoke`, `Sparkles`, `Beam`, `Trail`, `Decal`, `Texture` are data classes with the Roblox property names (saved, editable, scriptable); `Beam`/`Trail` `Attachment0/1` are Instances stored by full name (siblings need different names). Rendering them is not implemented.
- `Configuration` is a container for value objects, folders and scripts. `HttpService` (`GetService("HttpService")`): `JSONEncode` (sorted keys, `[]` for empty tables), `JSONDecode`, `GenerateGUID`, `UrlEncode`; `GetAsync/PostAsync/RequestAsync` raise an error because Purna has no network backend.
- Text properties of any class can now be set from scripts (`SoundId`, `Texture`, `AnimationId` ...), except script `Source`. Whole numbers are accepted for enum properties.

## Batch 8 notes

- `SurfaceLight` is a cone leaving the chosen `Face` of its part. It shares the limit of 8 local lights and casts no shadow.
- The four post effects run only when they are children of `Lighting`; the first enabled one of each class wins. They work on the tone-mapped image, so `Threshold`, `Size` and `Intensity` are approximations of Roblox. Large blur sizes may show banding.
- `AnimationController:LoadAnimation` creates an `Animator` like `Humanoid` does. No bones are posed yet.

## Batch 5a notes

- Layout is computed by `purna_core::gui`; the editor draws it with egui in Edit and Play. The exported player does not draw GUI yet.
- `UDim2`, `UDim` and `Vector2` exist in C++. `UDim` properties (`CornerRadius`, `Padding`, `PaddingLeft`...) take `UDim(scale, offset)`.
- `AbsoluteSize`/`AbsolutePosition` return a `Vector3` (z = 0) and only cover ScreenGui objects.
- `TextBox` raises `Focused` and `FocusLost(enterPressed)`; `ScrollingFrame` scrolls with the wheel (no draggable bar).
- `Image` loads a PNG by project-relative path; asset ids draw a placeholder.
- `UIGradient` uses two colors (`Color0`, `Color1`) instead of a `ColorSequence`.
- `BillboardGui`/`SurfaceGui` are projected over the 3D image: occlusion is one ray to the anchor, not per pixel. `SurfaceGui` text is rotated with the face but not perspective-warped.

## Batch 9 notes

- `Sky`: `HorizonColor`/`ZenithColor` (Purna), `SunAngularSize`, `StarCount` (night only) and `CelestialBodiesShown` render. The six skybox images are stored but not drawn; there is no moon.
- `Clouds` (under Terrain or Lighting) drive the procedural cloud layer with `Cover`, `Density`, `Color`.
- `DepthOfFieldEffect` blurs by scene depth in the post pass.
- `HumanoidDescription`: `Humanoid:ApplyDescription` applies six body colors and Height/Width/Depth/Head scales to part sizes; joints are not re-spaced. No accessories or clothing.
- `Team`/`Teams`: `GetTeams`, `GetPlayers`, `Player.Team/TeamColor/Neutral`, `PlayerAdded/Removed`, auto-assign at spawn and team spawn locations.
- `SoundService`: properties and `Set/GetListener` are stored; there is still no audio output.
- `SurfaceAppearance`: `ColorMap` (project-relative PNG/JPEG), `Color` and `AlphaMode` render; normal, metalness and roughness maps are stored only.

## Batch 10 notes (Terrain)

- 4-stud voxels, at most 100,000, stored as run-length text in the hidden `Voxels` property.
- C++: `FillBlock(cframe, size, material)`, `FillBall(center, radius, material)`, `FillCylinder(cframe, height, radius, material)`, `Clear()`, `CountCells()`, `ReadVoxel(position)` (Purna). Materials are names or indices; `"Air"` erases.
- Rendered as blocky faces with the part materials; collided as one fixed trimesh. No smooth voxels, water, heightmap import or brush tools. The ribbon (Model tab) adds a slab or clears.

## Imported models

- OBJ (`vt`, `mtllib`: `map_Kd`, `Kd`, `d`, `Pm`, `Pr`) and glTF/GLB (base colour factor and texture, metallic/roughness factors) become one `MeshPart`.
- glTF materials also keep emissive colour and map (with `KHR_materials_emissive_strength`), occlusion map and strength, normal scale and per-map `KHR_texture_transform`. All maps must use the same UV set; maps on another set are skipped. Models imported earlier need a reimport to gain these.
- Skinned and node-animated glTF files keep their rig and every clip. `AnimationClip`, `AnimationTime` and `AnimationPlaying` (Purna) pose them; an `AnimationTrack` whose `AnimationId` equals a clip name drives them. Skinning runs on the CPU; collision keeps the rest pose; no track blending or morph targets.

## Studio controls for batch 11

- Model → Gameplay → Drivable seat inserts a dynamic VehicleSeat. Walk onto it in Play, steer with WASD and exit with Space. The arcade drive uses the seat’s forward axis. A separate Vehicle controller takes priority when present. HeadsUpDisplay controls the speed readout.
- Select a part or attachment and use Model → Gameplay to add ParticleEmitter, Smoke, Fire or Sparkles. Play and exported games project up to 4096 particles per frame. Opaque triangles hide particle centers. Large sprites can overlap wall edges. Select the effect in Studio to see its live preview, limited to 256 particles. Emit and Clear affect their originating script context. SpreadAngle is a scalar cone angle in degrees.
- Select an imported rig in Properties to choose a clip and scrub its pose. AnimationSpeed scales playback. For one backward pass, choose End, set AnimationSpeed to -1, disable AnimationLooped and enable AnimationPlaying. AnimationTrack playback overrides automatic playback.

- BodyThrust applies local force at Location. BodyGyro drives rotation with proportional and damping gains. Both require an unanchored part.
- BodyColors applies the six Color3 properties to named limbs in Play. ForceField protects descendants from Humanoid.TakeDamage and blast impulses even when its bubble is invisible. Setting Health directly bypasses it.
- Explosion fires Hit once per part center inside BlastRadius and pushes dynamic parts. It does not break joints. Highlight draws a projected bounding rectangle for its parent part or model. It does not trace the silhouette.
