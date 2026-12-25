# C++ game scripts (WebAssembly)

Game code can be written in real C++20. The engine stays Rust; a C++ script is compiled with
[wasi-sdk](https://github.com/WebAssembly/wasi-sdk) (clang) to a `wasm32-wasi` module and executed by
the [`wasmi`](https://crates.io/crates/wasmi) interpreter inside the same Play session as Luau.
Luau scripts still run; removing Luau is tracked in [LUAU.md](LUAU.md). The six example games are C++.

## Using it

1. Nothing to install. On first launch the editor downloads wasi-sdk **27.0** from the official
   GitHub release in the background, checks its SHA-256 against the value pinned in
   `crates/purna_script/src/sdk.rs`, and unpacks it into the per-user data folder
   (`%LOCALAPPDATA%\Purna`, `~/Library/Application Support/Purna`, `~/.local/share/purna`;
   override with `PURNA_DATA_DIR`). About 540 MB to download on Windows, 125 MB on Linux/macOS.
   `purna sdk` does the same from a terminal. An SDK named by `WASI_SDK_PATH` or placed next to the
   executable is used instead; `PURNA_NO_SDK_DOWNLOAD=1` disables downloading.
2. New `Script`/`LocalScript` objects are C++ by default (`ModuleScript` stays Luau: C++ has no
   `require`). **Insert Object → Script (C++)** (or **Script → C++ Script** in the ribbon) adds a `Script` whose
   `Source` is the C++ starter. Any script with an `#include`/`#pragma` line, or whose first line is
   `// C++`, is treated as C++; everything else is Luau.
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

- `Instance`: handle to any object, service or Luau table. `part["Prop"] = value`,
  `Vector3 p = part["Position"]`, `Get<T>/Set`, `Call("Method", {args})`, `FindFirstChild`,
  `GetChildren`, `Clone`, `Destroy`, `Connect("Event", lambda)`; `Instance::New("Class", parent)`.
- `Vector3`, `Color3`, `CFrame` value types; `Value` is the dynamic type behind them.
- `purna::game()`, `purna::workspace()`, `purna::script()`, `purna::Print/Warn`; `std::cout`, `printf`
  go to Output.
- Property reads/writes and method calls run through the same Luau object layer as Luau scripts, so
  every class that works from Luau (physics, constraints, values, remotes, prompts, ...) works from C++.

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
`Connect("OnServerEvent", ...)`; see [LUAU.md](LUAU.md) for what is still missing.

## Behaviour and limits

- Runs: `Start()` once, `Update(dt)` each frame, signal callbacks after the current entry (events are
  queued, not re-entrant). Each entry has an instruction budget (20M wasm instructions) and 64 MB memory;
  a trap or budget overrun reports an error and stops that script.
- No C++ exceptions (`-fno-exceptions`), no threads, no file/network access (WASI is stubbed:
  stdout/stderr, clock, random only). Plain callbacks cannot yield; use a `purna::Task` coroutine.
- Only `Instance`, `CFrame`, `Vector3`, `Color3`, `Enum`, `math` statics are reachable.
- `purna build` compiles every C++ `Script`/`LocalScript` and stores the modules in the package, so
  players need no wasi-sdk. The `.purna` file itself holds only source.
- In the editor, Play builds uncached scripts on a background thread and starts when they are ready.
  `purna run` and the command bar still compile synchronously.
- `wasmi` measured on a 2-core Linux sandbox (release): a float loop runs about 6x slower than native,
  and a property get + set pair costs about 6 us (it still goes through the Luau object layer). See
  [PERFORMANCE.md](PERFORMANCE.md).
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
