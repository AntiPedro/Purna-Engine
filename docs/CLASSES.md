# Roblox class coverage plan

`data/schema/classes.json` holds the full Roblox class list; `purna_support` says how much of each class Purna implements (`placeholder` classes cannot be created from Luau or the AI assistant). Each batch promotes classes only together with Luau tests.

| Batch | Classes | State |
|---|---|---|
| 0 | Part, MeshPart, Model, Folder, Humanoid, lights, scripts, GUI basics, Camera, services | existing |
| 1 | IntValue, NumberValue, StringValue, BoolValue, Color3Value, Vector3Value, ObjectValue, CFrameValue, BindableEvent, BindableFunction, Debris | done |
| 2 | WeldConstraint, Weld (physics joints); ClickDetector, ProximityPrompt (Play picking and the E key) | done (`partial`) |
| 3 | Sound, SoundGroup (needs an audio backend); Decal, Texture, SurfaceAppearance (needs renderer slots) | planned |
| 4 | Animator, Animation, AnimationTrack; ParticleEmitter, Beam, Trail, Fire, Smoke, Sparkles | planned |
| 5 | TextBox, ImageButton, ScrollingFrame, UI layout/modifier objects, BillboardGui, SurfaceGui | planned |
| 6a | RemoteEvent, RemoteFunction (cross-VM during Play) | done (`partial`) |
| 6b | Tool, Accessory, Seat, VehicleSeat | planned |

Rules: never reorder persisted class IDs, add a Luau assertion per method, and only mark a class `partial`/`full` when its behaviour runs.

## Batch 2 and 6a notes

- `WeldConstraint`/`Weld`: `Part0`/`Part1` are stored as dotted full names (`Workspace.Door.Hinge`) so they survive save/load; Luau reads and writes them as Instances (nil once the target is destroyed or renamed away). The joint freezes the parts' pose at build time and is rebuilt only when the pair changes. `Weld.C0/C1` are not implemented.
- `RemoteEvent`/`RemoteFunction`: during Play the server and client VMs are bridged. `FireServer`, `FireClient`, `FireAllClients`, `OnServerEvent`, `OnClientEvent`, `InvokeServer`, `InvokeClient`, `OnServerInvoke`, `OnClientInvoke` work across them (values: nil, booleans, numbers, strings, Vector3, Instances, Players and nested tables; CFrames and functions arrive as nil). A single VM, such as the command bar, loops messages back locally. There is one local player, so `FireClient(player, ...)` reaches that client.
- `ProximityPrompt`: `Triggered`, `TriggerEnded`, `PromptShown`, `PromptHidden`, `PromptButtonHoldBegan/Ended`, `InputHoldBegin/End`, `HoldDuration`, `MaxActivationDistance`, `Enabled`, `KeyboardKeyCode` (E, F or R in the editor). No in-world prompt UI is drawn yet.
- `ClickDetector`: `MouseClick`, `RightMouseClick`, `MouseHoverEnter/Leave` fire when the cursor is over the part in Play and the player is within `MaxActivationDistance`. Picking uses the existing renderer pick.
