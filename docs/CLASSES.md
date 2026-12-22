# Roblox class coverage plan

`data/schema/classes.json` holds the full Roblox class list; `purna_support` says how much of each class Purna implements (`placeholder` classes cannot be created from Luau or the AI assistant). Each batch promotes classes only together with Luau tests.

| Batch | Classes | State |
|---|---|---|
| 0 | Part, MeshPart, Model, Folder, Humanoid, lights, scripts, GUI basics, Camera, services | existing |
| 1 | IntValue, NumberValue, StringValue, BoolValue, Color3Value, Vector3Value, ObjectValue, CFrameValue, BindableEvent, BindableFunction, Debris | done |
| 2 | WeldConstraint, Weld, Motor6D joints in physics; ClickDetector and ProximityPrompt (needs Play-mode picking) | planned |
| 3 | Sound, SoundGroup (needs an audio backend); Decal, Texture, SurfaceAppearance (needs renderer slots) | planned |
| 4 | Animator, Animation, AnimationTrack; ParticleEmitter, Beam, Trail, Fire, Smoke, Sparkles | planned |
| 5 | TextBox, ImageButton, ScrollingFrame, UI layout/modifier objects, BillboardGui, SurfaceGui | planned |
| 6 | RemoteEvent, RemoteFunction, Tool, Accessory, Seat, VehicleSeat | planned |

Rules: never reorder persisted class IDs, add a Luau assertion per method, and only mark a class `partial`/`full` when its behaviour runs.
