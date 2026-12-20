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

## What is in the repository

| Area | State |
|---|---|
| Editor | Dockable layout (menu, ribbon, Explorer, Properties, Output, Luau command bar), selection, axis gizmos, snapping, copy/paste/duplicate, undo/redo, save/open `.purna` |
| Scene model | Instance tree with services and a class schema driving Insert Object and Properties |
| Scripting | Luau (via `mlua`) with separate Server and Client VMs, a subset of the Roblox-style API, a script editor with diagnostics |
| Physics | Rapier at a fixed 120 Hz step, kinematic character controller, joints, a simple vehicle |
| Rendering | `wgpu` renderer with a directional light and cascaded shadows, point and spot lights, MSAA, instanced batches |
| Assets | glTF/GLB and OBJ import |
| Players | Play, Run and Stop inside the editor; a standalone `purna` player/packager CLI |
| Examples | Six editable example projects (File → Examples), including Coin Rush |

## Known limitations

- **Performance with many dynamic Parts.** A script that creates thousands of Parts quickly
  (for example 6 Parts every `Heartbeat`) drops the editor to roughly 1 FPS at about 1,700 Parts.
  Known causes: scene data is copied and compared per frame instead of incrementally, and every
  Explorer row is drawn. These are documented in [PROGRESS.md](PROGRESS.md) and were **not fixed**.
- **Not implemented or incomplete:** multiplayer networking, terrain, an animation editor, audio, particles,
  in-game GUI objects (ScreenGui and friends), AI/navmesh, full Roblox API compatibility, texture-based PBR,
  bloom/post-processing, cross-compiling export.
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

`crates/purna_core` (scene model, schema, templates) · `purna_editor` (egui editor) · `purna_renderer` and
`purna_gfx` (wgpu) · `purna_render` (mesh import) · `purna_physics` (Rapier) · `purna_script` (Luau) ·
`purna_runtime` (Play) · `purna` (CLI). More in [docs/architecture.md](docs/architecture.md) and
[docs/Studio.tr.md](docs/Studio.tr.md) (Turkish usage guide). Roadmap: [ROADMAP.md](ROADMAP.md).

## License

Released under the [MIT License](LICENSE). Copyright (c) 2026 Ürün Studio.
You may use, modify and redistribute the code, including commercially, as long as the copyright and license
notice are kept.

Parts of this project are adapted from, or use data and assets from, other projects (some MIT, some CC0).
Their attributions are in [CREDITS.md](CREDITS.md) and in the file headers; please keep them when you redistribute.

## Disclaimer

Purna Engine is an independent project. It is not affiliated with, endorsed by or sponsored by Roblox
Corporation. "Roblox" and "Roblox Studio" are trademarks of their respective owner and are mentioned only
to describe the workflow that inspired this editor.

[Türkçe README](README.tr.md)
