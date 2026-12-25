# Migration to C++20

The engine now runs only C++20 game code compiled to WebAssembly. The former Luau VM,
object adapter and embedded scripts have been removed. See [C++ API](CPP.md).

1. `purna_script/src/api.rs` implements scene access, construction and spatial queries.
2. `lib.rs` routes signals, deferred property changes and server/client packets.
3. `services.rs` and `gameplay.rs` implement simulation services. The C++20 header
   provides coroutine timers, event waits, child waits and function calls.
4. `player.rs` handles spawn, movement and camera. The editable starter scripts
   come from `purna_core/src/avatar.hpp` and `animate.cpp`.
5. The editor, command bar, compiler diagnostics and assistant use C++.

## Existing projects

Opening a project preserves its saved sources. There is no automatic translation.
Port old entry points to `Start` and `Update`, and replace old modules with C++ headers.
For a legacy starter rig, copy the new Avatar and Animate sources into their matching
starter folders and remove obsolete controller scripts after backing up the project.
Rebuild old packages. A ModuleScript has translation-unit scope, so mutable globals
are private to each compiled script. Use scene values or events for shared state.

## Verification

Install the SDK with `cargo run --locked -p purna -- sdk`, set `PURNA_REQUIRE_WASI=1`,
then run `cargo test --workspace`. The original behaviour cases in `tests.rs` and
`class_tests.rs` compile and execute real C++ snippets. The offline `purna parity`
report inventories receivers and test call sites. It cannot prove full API parity.
