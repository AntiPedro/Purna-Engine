# Purna Engine: agent guide

Roblox Studio-style game engine in Rust. Game code uses C++20 only.
Read this first and open other files only when the task needs them.

## Map (`crates/`)
| Crate | Job |
|---|---|
| `purna_core` | DataModel tree, classes and properties (`classes.rs`, `schema.rs`), projects, templates, example games (`games/*.cpp`), editable C++ starter scripts (`starter.rs`) |
| `purna_script` | Scripting: C++ to wasm (`cpp.rs`, `sdk.rs`, `include/Purna.hpp`), Rust host (`api.rs`, `lib.rs`, `services.rs`, `gameplay.rs`, `player.rs`) |
| `purna_runtime` | Fixed-step Play loop; editor independent |
| `purna_hud` | Game GUI painting and pointer input, shared by Studio and the exported player |
| `purna_physics` | Rapier world, joints and movers (`bindings.rs`), queries |
| `purna_renderer` | Scene renderer: culling (`cull.rs`, `cull.wgsl`, `spatial.rs`), `scene.wgsl`, skinning, post |
| `purna_render` | Model import, animation |
| `purna_gfx` | Native graphics host |
| `purna_editor` | Studio UI (`panels.rs`, `ribbon.rs`, `viewport.rs`, `play.rs`) |
| `purna` | CLI: run, build/package, `sdk`, `parity` |
| `purna_ai` | AI assistant transport |

## State (check the code before relying on it)
- Scripts use C++20 with wasi-sdk 27.0. ModuleScripts are project headers.
- Player controls run in Rust and Animate runs in C++. See `docs/LUAU.md` for migration.
- Install the SDK before running the tests. Windows GNU has been tested, MSVC remains unverified.

## Read only when relevant
C++ API: `docs/CPP.md` · Luau removal: `docs/LUAU.md` · classes: `docs/CLASSES.md` ·
performance: `docs/PERFORMANCE.md` · design: `docs/architecture.md`.
`PROGRESS.md` is long: read only its end.

## Saving tokens
- Search with `rg` first, then read only the matching line ranges.
- Skip `target/`, `Cargo.lock`, images, `*.json` bench files and the `ci-logs` branch.
- Show only errors and summary lines from build and test output.
- Test the changed crate while working (`cargo test -p <crate>`).

## Rules
- Topic branch from main, one concern per Conventional Commit; never rewrite shared history.
- Use public specifications and independently written code. Keep file headers, credits and
  licenses. Record new assets in `data/ASSETS-LICENSES.md`.
- `purna_core` owns scene changes. Keep renderer and runtime independent of editor panels.
  Never reorder persisted material or class IDs.
- New script method: add a test in `purna_script` (`tests.rs`, `class_tests.rs` or `cpp_tests.rs`)
  and check receiver ownership in `crates/purna/src/parity.rs`. Registration alone is not support.
- Before each commit: `cargo fmt --all`,
  `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace`.
  Stop on failure. Run `git diff --cached --check` and inspect staged files.
- `purna parity` runs offline. The editor benchmark (`--bench --catch-up`) needs a GPU adapter.
  Say what platform and hardware you measured, and what you did not test (see `docs/STATUS.md`).
- At the end of a session, add a short handoff note to `PROGRESS.md`.
