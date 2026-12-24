<p align="center"><img src="assets/brand/logo.png" alt="Purna Engine logo" width="120"></p>

# Purna Engine Studio

> **Status: no longer actively developed.** The source is published as-is, in the state described below.
> Issues and pull requests may not be answered. Forks are welcome under the MIT license.

A native Rust editor and runtime for `.purna` scenes, with a workflow inspired by Roblox Studio:
Explorer and Properties panels, a 3D viewport with gizmos, an Output window and Luau scripting.
Windows x86_64 is the intended target (DX12 first, Vulkan fallback).

![Purna Engine Studio](docs/screenshots/final-home.png)

| Script editor | Coin Rush example | Gizmo and selection |
|---|---|---|
| ![Script editor](docs/screenshots/final-script.png) | ![Coin Rush](docs/screenshots/final-coin.png) | ![Gizmo](docs/screenshots/final-gizmo.png) |

> All screenshots and measurements were produced on Linux with software (CPU) Vulkan.
> **The editor has not been verified on a physical GPU or on Windows by the original author**, so treat
> Windows behavior as untested.

> **Game scripts can be written in real C++20**, compiled to WebAssembly with wasi-sdk (see [docs/CPP.md](docs/CPP.md)); Luau scripts still run.

## What is in the repository

| Area | State |
|---|---|
| Editor | Dockable layout (menu, ribbon, Explorer, Properties, Output, Luau command bar), selection, axis gizmos, snapping, copy/paste/duplicate, undo/redo, save/open `.purna` |
| Scene model | Instance tree with services and a class schema driving Insert Object and Properties |
| Scripting | Luau (via `mlua`) with separate Server and Client VMs, a subset of the Roblox-style API, a script editor with diagnostics. Real C++20 scripts compiled with wasi-sdk to WebAssembly and run by `wasmi` ([docs/CPP.md](docs/CPP.md)) |
| Physics | Rapier at a fixed 240 Hz step, kinematic character controller, joints, a simple vehicle |
| Rendering | `wgpu` renderer with a directional light and cascaded shadows, point and spot lights, MSAA, instanced batches |
| Assets | glTF/GLB and OBJ import |
| Players | Play, Run and Stop inside the editor; a standalone `purna` player/packager CLI |
| Examples | Six editable example projects (File → Examples), including Coin Rush |

## Native AI Assistant

Open **Home → AI Assistant** or **Window → AI Assistant**. Choose a preset, check the base URL before entering credentials, then refresh models or enter the deployment/model ID. Azure requires your resource URL ending in `/openai/v1`. Save writes the active profile to `purna-engine/assistant.json` under LOCALAPPDATA, XDG_CONFIG_HOME or ~/.config. This is plaintext (Unix mode 0600), not a keychain. Do not share it. Changing endpoint clears credentials.

Chat sends the selected path and conversation to the configured provider. Tools are opt-in. Review each action batch before sharing results (including script sources or Output). Changes are staged until the final text response and grouped for Undo. Stop discards pending edits; it cannot retract transmitted data. Inspect generated scripts before Play.

## Native physics additions

Constraint.Kind adds Cylindrical (slide and twist about Axis) and Planar (plane normal Axis). Place Motor6D under an Attachment and set Target to another uniquely named Attachment. Offset and XYZ Rotation (degrees) define a local goal. Duration > 0 plays a repeating two-pose motion in seconds per leg; zero holds the goal. The native editor blends moving poses for display only.

## Catch-up tools

See [measured status](docs/STATUS.md) for the benchmark method, limitations and raw samples. `purna parity` inventories class bindings and direct Luau calls, not semantic compatibility. `purna stats game.purna` counts instances; `purna run game.purna [frames]` advances local Play headlessly (default 60, maximum 36,000). `purna build game.purna [output]` packages for the current platform.

In the Assets panel, enter `assets/hinge.gltf` and choose **Import skin (Play preview)**. Play drives the first clip of one skinned triangle primitive. Saving preserves only static geometry. Bloom and color grading are optional next to MSAA. See [new asset sources](data/ASSETS-LICENSES.md).

## Known limitations

- Motor6D is a local attachment implementation, not a full animation system. GPU deformation is an editor-only preview; no animation timeline, saved skin playback or complete joint set. Picking and culling still use committed poses; interpolation is not integrated into the standalone player.

- Assistant presets are not live compatibility certifications. Model listing, tool support and token parameters vary. One saved profile, in-memory conversation, first model page only. The `scene` function batches operations and returns results as conversational text. Stop disconnects the UI; a blocked HTTP read may last until timeout. Windows ACLs and real API calls are unverified.

- **Performance with many dynamic Parts.** A script that creates thousands of Parts quickly
  (for example 6 Parts every `Heartbeat`) drops the editor to roughly 1 FPS at about 1,700 Parts.
  This report has not been reproduced in the current review. Explorer already virtualizes drawing,
  and renderer sync is partially incremental. Direct Workspace leaf Part appends now use a bounded BVH append buffer. Complex hierarchy changes still rebuild the render world. `--bench --cpu` measures renderer sync only, not Play FPS. See [native analysis](docs/ANALYSIS.md) for candidate costs and measurement criteria.
- **Not implemented or incomplete:** multiplayer networking, terrain, an animation editor, audio, particles,
  in-game GUI objects (ScreenGui and friends), AI/navmesh, full Roblox API compatibility, HDR post-processing, cross-compiling export.
- Packed PBR uses a fixed atlas. The new offscreen measurements show a regression on software Vulkan, not a hardware performance result.
- **Module migration:** public API paths are retained, but automated tests do not establish interactive equivalence of every panel or script workflow.
- **Unverified:** Windows builds and the `build-exe.yml` workflow, DPI handling, real mouse and keyboard
  QA, physical GPU rendering.
- **Security:** Play executes the scripts stored in a scene. Only open projects you trust. The Luau sandbox is a
  safeguard, not a security boundary.

See [PROGRESS.md](PROGRESS.md) for the detailed, stage-by-stage status and measurements.

## Build

Rust 1.93 and a C++ toolchain are required (Luau is built from source). On Windows use the x64 MSVC toolchain
with the Windows SDK.

```sh
cargo build --locked --release -p purna_editor -p purna
cargo test --workspace
cargo run --release -p purna_editor
```

Controls: right mouse button + WASD/QE to fly, `F` to frame a part, `Ctrl+D` to duplicate, drag the tips of the
colored axes to move. Transform uses Shift for size and Ctrl for rotation. File → Examples opens the sample
projects; Save As writes a `.purna` scene.

## Player CLI

```sh
purna example 1 Coin.purna     # write an example project
purna Coin.purna               # play it
purna build Coin.purna Coin.exe  # package the host player and scene together (no cross-compile)
```

## Repository layout

`crates/purna_ai` (native provider transport) · `purna_core` (scene model, schema, templates) · `purna_editor` (egui editor) · `purna_renderer` and
`purna_gfx` (wgpu) · `purna_render` (mesh import) · `purna_physics` (Rapier) · `purna_script` (Luau) ·
`purna_runtime` (Play) · `purna` (CLI). More in [docs/architecture.md](docs/architecture.md) and
[docs/Studio.tr.md](docs/Studio.tr.md) (Turkish usage guide). Roadmap: [ROADMAP.md](ROADMAP.md).

## License

Released under the [MIT License](LICENSE). Copyright (c) 2026 Ürün Studio.
You may use, modify and redistribute the code, including commercially, as long as the copyright and license
notice are kept.



## Disclaimer

Purna Engine is an independent project. It is not affiliated with, endorsed by or sponsored by Roblox
Corporation. "Roblox" and "Roblox Studio" are trademarks of their respective owner and are mentioned only
to describe the workflow that inspired this editor.

[Türkçe README](README.tr.md)
