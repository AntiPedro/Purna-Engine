# Purna Engine Studio

Native Rust editor for `.purna` scenes. Windows x86_64 is the target (DX12 first, Vulkan fallback). Current verification used Linux software Vulkan, not Windows. See [progress and measurements](PROGRESS.md), [Türkçe](README.tr.md) and [roadmap](ROADMAP.md).

![Studio](docs/screenshots/final-gizmo.png)

## Build

Use Rust 1.93 and a C++ toolchain for bundled Luau. On Windows use the x64 MSVC toolchain with the Windows SDK.

```sh
cargo build --locked --release -p purna_editor -p purna
cargo test --workspace
cargo run --release -p purna_editor
```

File → Examples opens six editable projects. Save As writes a `.purna` scene. Open only trusted projects: Play executes the scene's scripts. Use the right mouse button with WASD/QE to fly, F to frame a part and Ctrl+D to duplicate. Select the tips of the colored axes to drag. Transform uses Shift for size and Ctrl for rotation. View toggles shadows, grid, MSAA and renderer telemetry.

Play starts local client and server VMs in one shared world; Run omits player bootstrap. WASD/arrows move, Space jumps and right-drag turns the camera. Stop restores the edit scene. See [Luau editor](docs/screenshots/final-script.png) and [Coin Rush](docs/screenshots/final-coin.png).

## Player

Run the release `purna` executable from the target platform. Outputs must not already exist.

```sh
purna example 1 Coin.purna
purna Coin.purna
purna build Coin.purna Coin.exe
```

The last command packages the current host executable and serialized scene together. It does not cross-compile; use the Windows CLI for a Windows executable. The standalone HUD uses the window title. The `build-exe.yml` workflow builds Studio and the CLI on manual dispatch or a `v*` tag. No Windows build was run for this revision.
