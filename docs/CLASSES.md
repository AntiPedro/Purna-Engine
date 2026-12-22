# Roblox class coverage plan

`data/schema/classes.json` holds the full Roblox class list; `purna_support` says how much of each class Purna implements (`placeholder` classes cannot be created from Luau or the AI assistant). Each batch promotes classes only together with Luau tests.

| Batch | Classes | State |
|---|---|---|
| 0 | Part, MeshPart, Model, Folder, Humanoid, lights, scripts, GUI basics, Camera, services | existing |
| 1 | IntValue, NumberValue, StringValue, BoolValue, Color3Value, Vector3Value, ObjectValue, CFrameValue, BindableEvent, BindableFunction, Debris | done |
| 2 | WeldConstraint, Weld (physics joints); ClickDetector, ProximityPrompt (Play picking and the E key) | done (`partial`) |
| 3 | Sound, SoundGroup, Decal, Texture, SurfaceAppearance, SurfaceLight | done (`partial`) |
| 4 | Animator, Animation, AnimationController, AnimationTrack, ParticleEmitter, Beam, Trail, Fire, Smoke, Sparkles | done (`partial`/`full`) |
| 5 | TextBox, ImageButton, ScrollingFrame, UIListLayout, UIGridLayout, UICorner, UIStroke, UIPadding, BillboardGui, SurfaceGui | done (`partial`/`full`) |
| 6a | RemoteEvent, RemoteFunction (cross-VM during Play) | done (`partial`) |
| 6b | Tool, Accessory, Seat, VehicleSeat | done (`partial`) |

Rules: never reorder persisted class IDs, add a Luau assertion per method, and only mark a class `partial`/`full` when its behaviour runs.

## Batch 2 and 6a notes

- `WeldConstraint`/`Weld`: `Part0`/`Part1` are stored as dotted full names (`Workspace.Door.Hinge`) so they survive save/load; Luau reads and writes them as Instances (nil once the target is destroyed or renamed away). The joint freezes the parts' pose at build time and is rebuilt only when the pair changes. `Weld.C0/C1` are not implemented.
- `RemoteEvent`/`RemoteFunction`: during Play the server and client VMs are bridged. `FireServer`, `FireClient`, `FireAllClients`, `OnServerEvent`, `OnClientEvent`, `InvokeServer`, `InvokeClient`, `OnServerInvoke`, `OnClientInvoke` work across them (values: nil, booleans, numbers, strings, Vector3, Instances, Players and nested tables; CFrames and functions arrive as nil). A single VM, such as the command bar, loops messages back locally. There is one local player, so `FireClient(player, ...)` reaches that client.
- `ProximityPrompt`: `Triggered`, `TriggerEnded`, `PromptShown`, `PromptHidden`, `PromptButtonHoldBegan/Ended`, `InputHoldBegin/End`, `HoldDuration`, `MaxActivationDistance`, `Enabled`, `KeyboardKeyCode` (E, F or R in the editor). No in-world prompt UI is drawn yet.
- `ClickDetector`: `MouseClick`, `RightMouseClick`, `MouseHoverEnter/Leave` fire when the cursor is over the part in Play and the player is within `MaxActivationDistance`. Picking uses the existing renderer pick.

## Batch 6b notes

- Gameplay members (`Tool.Equipped`, `Seat.Occupant`, `Humanoid:EquipTool` ...) are written in Luau in `purna_script/src/services.rs` and reached through the `member` hook in `object.rs`, which runs when a key is neither a property nor a child. They run on the client VM (or the only VM) and signals are mirrored to the server VM.
- `Seat` and `VehicleSeat` are base parts (rendered, simulated, weldable; `ClassName::is_base_part`). A player touching an enabled seat sits down after a 1.5 s exit cool-down; a fresh Space press, `Humanoid.Sit = false`, death or `Disabled` stands up. `Seat:Sit(humanoid)`, `Seat.Occupant`, `Humanoid.SeatPart` and `Humanoid.Seated` work. `VehicleSeat.Throttle/Steer` follow W/S and A/D while seated; driving constraints is up to scripts, like Roblox. The seated character is pinned (anchored) to the seat; no sit animation yet.
- `Tool`: lives in `Player.Backpack` (a Folder filled from `StarterPack` on spawn) or in a character. `Equipped(mouse)`, `Unequipped`, `Activated`, `Deactivated`, `Tool:Activate()`, `Humanoid:EquipTool/UnequipTools`. In Play, keys 1-9 equip, left mouse activates, Backspace drops (`CanBeDropped`), and a tool lying in Workspace is picked up when its Handle is within 5 studs. The Handle follows the right hand (`GripPos` offsets it). `mouse` is a stub (`Hit`, `X`, `Y`, `Button1Down/Up`). No hotbar GUI yet.
- `Accessory`: `Humanoid:AddAccessory/GetAccessories/RemoveAccessories`, or parent it to a character. The Handle follows Head/UpperTorso/LowerTorso by `AccessoryType`; `AttachmentPos` offsets it.

## Batch 3, 4, 5, Lighting & C++ Scripting notes

- **Game scripting language (C++)**: `Script`, `LocalScript`, `ModuleScript`, and the Command Bar now default to C++ (`#include <Purna.hpp>`, `using namespace Purna;`, `OnStart()`, `OnUpdate(float dt)`, `OnHeartbeat(float dt)`, `OnRenderStepped(float dt)`), transpiled into the sandboxed VM via `purna_script::cpp` with C++ syntax highlighting, autocomplete, and line diagnostics.
- **Audio (`Sound`, `SoundGroup`)**: `Play()`, `Stop()`, `Pause()`, `Resume()`, `IsPlaying`, `Played/Stopped/Ended/Paused/Resumed`, `SoundGroup` volume scaling, `Looped` and `TimePosition` advancement during simulation.
- **Animation (`Animator`, `Animation`, `AnimationController`, `AnimationTrack`)**: `LoadAnimation(anim)` returns a live `AnimationTrack` supporting `Play`, `Stop`, `AdjustSpeed`, `AdjustWeight`, `GetPlayingAnimationTracks`, `Ended`, and `Stopped`.
- **VFX & Surfaces (`ParticleEmitter`, `Fire`, `Smoke`, `Sparkles`, `Beam`, `Trail`, `Decal`, `Texture`, `SurfaceAppearance`, `SurfaceLight`)**: Property schemas, `Emit`/`Clear`, `Attachment0`/`Attachment1` Instance references, viewport particle/beam/decal rendering, and `SurfaceLight` GPU lighting.
- **GUI & Lighting (`TextBox`, `ImageButton`, `ScrollingFrame`, `UIListLayout`, `UIGridLayout`, `UICorner`, `UIStroke`, `UIPadding`, `BillboardGui`, `SurfaceGui`, `Sky`, `Atmosphere`, `BloomEffect`, `ColorCorrectionEffect`, `WedgePart`, `CornerWedgePart`)**: Live HUD & 3D Billboard/Surface UI rendering, `Adornee` resolution, `FocusLost`/`CaptureFocus`, and full `BasePart` physics/rendering for wedges.
