# C++ game scripts (WebAssembly)

Game code can be written in real C++20. The engine stays Rust; a C++ script is compiled with
[wasi-sdk](https://github.com/WebAssembly/wasi-sdk) (clang) to a `wasm32-wasi` module and executed by
the [`wasmi`](https://crates.io/crates/wasmi) interpreter. Rust owns the scene and dispatches calls directly.

## Using it

1. Nothing to install. On first launch the editor downloads wasi-sdk **27.0** from the official
   GitHub release in the background, checks its SHA-256 against the value pinned in
   `crates/purna_script/src/sdk.rs`, and unpacks it into the per-user data folder
   (`%LOCALAPPDATA%\Purna`, `~/Library/Application Support/Purna`, `~/.local/share/purna`;
   override with `PURNA_DATA_DIR`). About 540 MB to download on Windows, 125 MB on Linux/macOS.
   `purna sdk` does the same from a terminal. An SDK named by `WASI_SDK_PATH` or placed next to the
   executable is used instead; `PURNA_NO_SDK_DOWNLOAD=1` disables downloading.
2. Insert a Script or LocalScript and edit its C++20 source. A ModuleScript holds a C++ header.
   Put `#include "ReplicatedStorage.MyModule"` on its own line to include one by project path.
   Each header is expanded once per entry point. Missing paths and cycles produce errors.
3. Press Play. The source is compiled once per content change (cache: `$TMP/purna-wasm-cache`,
   override with `PURNA_WASM_CACHE`). Compiler errors appear in Output with C++ line numbers.

```cpp
#include <Purna.hpp>
void Start() {
    Instance part = Instance::New("Part", purna::workspace());
    part["Position"] = Vector3(0, 8, 0);
    part.Connect("Touched", [](Instance other) { std::cout << other.Name() << "\n"; });
}
void Update(float dt) { /* every frame */ }
```

## API (`crates/purna_script/include/Purna.hpp`)

- `Instance`: handle to any object, service or read-only record. `part["Prop"] = value`,
  `Vector3 p = part["Position"]`, `Get<T>/Set`, `Call("Method", {args})`, `FindFirstChild`,
  `GetChildren`, `Clone`, `Destroy`, `Connect("Event", lambda)`; `Instance::New("Class", parent)`.
- `Vector3`, `Color3`, `CFrame` value types; `Value` is the dynamic type behind them.
- `purna::game()`, `purna::workspace()`, `purna::script()`, `purna::Print/Warn`; `std::cout`, `printf`
  go to Output.
- Queries take `purna::RaycastParams` or `purna::OverlapParams`. Use `AddToFilter(instance)`
  and set `FilterType = 1` for inclusion. A hit is a record accessed via `.As<Instance>()`.
- Tween goals use `Value::Dictionary({{"ClockTime", 18}})` with `purna::TweenInfo{1.0}`.
- The command bar accepts a statement such as `purna::Print("Hello")` or a full source file.
  It runs once in the edit scene.

## Waiting and events

```cpp
purna::Task door(Instance part) {
    co_await purna::task::wait(1.0);                    // task.wait(1)
    Args hit = co_await purna::NextEvent(part, "Touched"); // part.Touched:Wait()
    purna::task::delay(2.0, [part] { part.Destroy(); }); // returns an id for task::cancel
}
```

Timers advance with frame time just before `Update`, inside that entry's instruction budget.
`Instance::Once` connects for a single delivery. Remote events work through `Call("FireServer")` and
`Connect("OnServerEvent", ...)`. Use `co_await purna::WaitForChild(parent, "Door", 3.0)`
to suspend until a child appears or the timeout expires. The immediate member lookup only
returns a child that already exists.

For a BindableFunction, connect a handler and await its result inside a `purna::Task`.

```cpp
auto f = Instance::New("BindableFunction", purna::workspace());
f.OnInvoke("OnInvoke", [](const Args& a) { return Args{a[0].num * 2}; });
auto values = co_await purna::Invoke(f, "Invoke", {21});
```

Use `OnServerInvoke` with `InvokeServer` or `OnClientInvoke` with `InvokeClient` for a
RemoteFunction. The server handler receives the player before the supplied arguments.
A handler may return `purna::InvokeError{"reason"}`. Await `purna::TryInvoke` to inspect
`ok`, `values` and `error`. Callbacks run after the current entry returns.

## Behaviour and limits

- Runs: `Start()` once, `Update(dt)` each frame, signal callbacks after the current entry (events are
  queued, not re-entrant). Each entry has an instruction budget (20M wasm instructions) and 64 MB memory;
  a trap or budget overrun reports an error and stops that script.
- No C++ exceptions (`-fno-exceptions`), no threads, no file/network access (WASI is stubbed:
  stdout/stderr, clock, random only). Plain callbacks cannot yield; use a `purna::Task` coroutine.
- `purna build` compiles every C++ `Script`/`LocalScript` and stores the modules in the package, so
  players need no wasi-sdk. The `.purna` file itself holds only source.
- In the editor, Play builds uncached scripts on a background thread and starts when they are ready.
  `purna run` and the command bar still compile synchronously.
- Download, checksum verification and extraction of wasi-sdk 27.0 were tested on Linux x86_64
  and Windows 11 x86_64 (Rust GNU, MinGW-w64 GCC 15.2). The Windows run covered the editor's
  Play controls in tests and the CLI. Interactive rendering, MSVC, macOS and other SDK versions
  remain unverified.

## Tests

`crates/purna_script/src/cpp_tests.rs` (host ABI from hand-written wasm needs no SDK; the C++ tests need
wasi-sdk and fail instead of skipping when `PURNA_REQUIRE_WASI=1`).

To repeat the Windows check in PowerShell with the GNU Rust toolchain and MinGW-w64 on PATH,
run these commands from the repository root. The toolchain selection lasts for this shell only.

```powershell
$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnu"
cargo build --workspace --locked
cargo run --locked -p purna -- sdk
$env:PURNA_REQUIRE_WASI = "1"
cargo test -p purna_editor cpp_script_is_inserted_saved_and_played
cargo test --workspace
```

## Ragdoll, joint limits and character movement

```cpp
humanoid.Set("Ragdoll", true);          // false stands the character up again
humanoid.Set("RagdollOnDeath", false);  // default true; respawn then takes 1 s instead of 3 s
humanoid.Set("StepHeight", 1.2f);       // highest step walked up; 0 disables
humanoid.Set("MaxSlopeAngle", 50.0f);   // steeper ground slides, anything flatter holds
hinge.Set("LimitsEnabled", true);       // HingeConstraint / BallSocketConstraint
hinge.Set("LowerAngle", 0.0f);          // degrees, 0 = both parts share one orientation
hinge.Set("UpperAngle", 120.0f);        // ball socket: swing cone half angle around Axis
socket.Set("TwistLimitsEnabled", true); // with TwistLowerAngle / TwistUpperAngle
hinge.Set("CollideConnected", false);   // joined parts pass through each other
```

Ragdolls need the standard rig (`HumanoidRootPart`, `LowerTorso`, ...). The player also rides
whatever it stands on, including scripted and rotating platforms.
Example: `examples/cpp/ragdoll.cpp`.

## Driving

Put a `Vehicle` under an unanchored part and set `MotorPower` above zero. Inputs: `Throttle`
and `Steering` (-1..1), `HandBrake`. Tuning: `BrakePower`, `MaxSteerAngle` (degrees),
`SteerSpeed` (degrees/s), `MaxSpeed` (0 = none), `RollResistance` (0..10). The car faces -Z.
When the chassis is a `VehicleSeat`, the seated player's WASD overrides `Throttle`/`Steering`.
Example: `examples/cpp/car.cpp`.

## Animation blending and IK

Several playing tracks on one rigged MeshPart are blended: equal `Priority` tracks average by
`AdjustWeight`, a higher priority covers lower ones by its weight on the nodes it animates.

```cpp
walk.Call("AdjustWeight", {1.0 - run_amount, 0.1});
run.Call("AdjustWeight", {run_amount, 0.1});
// Two-bone IK: the node "LeftFoot" and its two parents reach a world position.
purna::SetIK(mesh, {{"LeftFoot", ground_point, 1.0f}});
```

Bone names are glTF node names (re-import models saved before this change). The standard
part-based character plants its feet on slopes and steps through `Avatar` (`FootHeight`, `LegBend`).

## Navigation and senses

```cpp
auto path = purna::FindPath(from, to, self);       // floor points around anchored parts and terrain
purna::MoveAlong(self, path, 10, dt, 2);           // anchored NPC, 2 studs above the floor
bool seen = purna::CanSee(self, target, 60, 120);  // range, field of view in degrees
purna::MakeNoise(position, 30);                    // heard for 2 s within the radius
auto where = purna::game().GetService("PathfindingService").Call("Hear", {my_position});
```

The grid is sampled from the current collision world on every search, so moved or removed
obstacles apply immediately. Agent options: `AgentRadius`, `AgentHeight`, `AgentStep`,
`AgentMaxSlope`, `Ignore`. Noises stay within the script side that made them.
Example: `examples/cpp/chaser.cpp`.

### Walking characters

`purna::MoveTo(humanoid, position)` (`Humanoid:MoveTo`) walks a `Model` that has a `Humanoid`
and a `HumanoidRootPart`. It jumps when blocked (`AutoJump`), honours `WalkSpeed`, `JumpPower`
and `StepHeight`, and gives up after eight seconds. Set `Jump` for a single hop and read
`purna::IsMoving`. `purna::FindJumpPath` also links ledges up to the given height. Example:
`examples/cpp/npc.cpp`. Gaps are not jumped deliberately.

`Attachment.Rotation` turns the axis of hinge, ball, slider, cylinder and plane joints.
`Vehicle.ShowWheels` (on by default) draws spinning, steering wheels during Play.

## Particles

`ParticleEmitter` adds `SizeCurve` (`"0 1; 1 3"`), `TransparencyCurve` and `ColorCurve`
(`"0 1 1 0; 1 1 0 0"`, time then RGB), with time 0..1 over each particle's life.
`LightEmission` blends from normal (0) to additive (1). `Acceleration` is gravity.
`emitter.Call("Emit", {40})` bursts. Fire, smoke, sparks and pickup: `examples/cpp/particles.cpp`.

## Multiplayer

`purna serve [address] [project.purna|demo] [seconds]` runs an authoritative headless server;
`purna join [address]` runs a headless client. Server scripts use `OnServerEvent` (the first
argument is the sending player, set by the server) and `FireClient` / `FireAllClients`. Validate
every argument. Booleans, numbers, strings and vectors travel; at most 16 per event, 30 events
per second per client. Examples: `examples/cpp/multiplayer_server.cpp` and
`multiplayer_client.cpp`.

Limits: no graphical client, encryption or login; terrain voxels, mesh data, scripts, tools and
physics-driven characters are not replicated.

## Graphics options

`purna::SetGraphics` switches shadow quality, ambient occlusion, fog, reflections and indirect
light (the same properties are on `Lighting`). Example: `examples/cpp/graphics.cpp`.

## Large worlds

`purna::SetStreaming(true, radius)` (`Workspace.StreamingEnabled` and `StreamingTargetRadius`)
draws only what lies within the radius of the camera, and freezes unanchored parts farther than
that from the player until the player returns. Frozen parts take no part in contacts, touch
events or raycasts. It does not unload memory and does not apply to a headless server.
`Graphics::levelOfDetail` (`Lighting.LevelOfDetail`, on by default) draws distant spheres and
cylinders with fewer triangles. Example: `examples/cpp/big_world.cpp`.
