# Luau removal: inventory and state

Goal: C++ only, then delete `mlua`. **Not reached yet.** C++ property access and method calls still
run through the Luau object layer, and the player controller is Luau.

## What depends on Luau

| Area | Where | Size | C++ today |
|---|---|---|---|
| Instance object model (get/set, methods, signals) | `purna_script/src/object.rs` | ~730 lines | works *through* Luau |
| Gameplay systems | `purna_script/src/services.rs` (mostly embedded Luau) | ~1150 lines | works through Luau |
| Runtime, VM bridge, contacts, frame stages | `purna_script/src/lib.rs` | ~830 lines | hosts both |
| Value types | `cframe.rs`, `number_format.rs`, `error_text.rs`, `search.rs` | ~380 lines | CFrame marshalled by value |
| Player rig, movement, camera, animation | `purna_core/src/starter.rs` (8 Luau scripts, uses `require`) | ~150 lines | **not ported** |
| Command bar, syntax check, highlighting, AI assistant | `purna_editor`, `diagnostics.rs` | | Luau |
| Conformance tests | `tests.rs`, `class_tests.rs`, `purna/src/parity.rs` | ~1800 lines | Luau assertions |
| Example games | `purna_core/src/games/*.cpp` | 6 games | **ported** |

## Script-visible API

Object methods (`object.rs`): IsA, GetPropertyChangedSignal, GetPlayers, GetPlayerFromCharacter,
Raycast, Spherecast, Blockcast, Shapecast, GetPartsInPart, GetPartBoundsInBox,
GetPartBoundsInRadius, GetMass, GetVelocityAtPosition, GetService, ApplyImpulse,
ApplyAngularImpulse, ApplyImpulseAtPosition, GetChildren, GetDescendants, FindFirst{Child,
ChildOfClass, ChildWhichIsA, Ancestor, AncestorOfClass, AncestorWhichIsA}, GetFullName, Clone,
Destroy, AddTag, RemoveTag, HasTag, GetTags, GetAttribute, GetAttributes, SetAttribute, Fire,
Invoke, FireServer, FireClient, FireAllClients, InputHoldBegin, InputHoldEnd. Plus signals and
callbacks: Touched, TouchEnded, Died, Running, Jumping, property changes, On*Event, On*Invoke,
ClickDetector mouse signals.

Globals: `game`, `workspace`, `script`, `Instance`, `Enum`, `Vector3`, `Color3`, `CFrame`,
`RaycastParams`, `OverlapParams`, `TweenInfo`, `require`, `task.*`, `print`, `warn`.

Systems in `services.rs`: task scheduler; signals (Connect/Once/Wait); RunService;
CollectionService; UserInputService; WaitForChild; TweenService; Debris; Bindable*; value objects;
Remote* across server/client VMs; ProximityPrompt; ClickDetector; Tool/Backpack/hotbar; Accessory;
Seat/VehicleSeat; Sound/SoundService; Animator/AnimationTrack; ParticleEmitter; HttpService.

## C++ status

Done: `Start`/`Update`, properties, method calls, `Connect`/`Once`, `purna::task`
(`wait`, `delay`, `defer`, `spawn`, `cancel`), `co_await NextEvent(...)`, value types.

Missing, and blocking the deletion of Luau:

- Function-valued members: `OnServerInvoke`, `OnClientInvoke`, `OnInvoke`.
- Calls that yield in Luau: `InvokeServer`, `InvokeClient`, `WaitForChild` on a missing child.
- `RaycastParams`, `OverlapParams`, `TweenInfo` and dictionary arguments (so no filtered queries
  and no tweens from C++).
- A replacement for `ModuleScript`/`require`.

## Suggested order

1. A Rust `api` module owning get/set/call on `DataModel`; point the wasm host at it first, then make
   `object.rs` a thin wrapper so both languages keep one behaviour.
2. Move signals and the event queue to Rust.
3. Port `services.rs` one system at a time, each with a C++ test replacing its Luau assertion.
4. Rewrite the player controller (native Rust is simpler than C++ here).
5. Command bar, diagnostics, AI prompt; delete `mlua`.
