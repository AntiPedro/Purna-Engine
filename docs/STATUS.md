# Purna catch-up — measured status

**Conclusion:** no evidence of a speedup. On this software adapter the final static run took 20.0% longer than the baseline and dynamic throughput was 3.7% lower. Single short runs cannot establish causation or predict physical GPU performance. Do not describe the renderer as fast on this evidence.

## Controlled offscreen probes

Linux x86_64, 2 logical CPUs, Vulkan llvmpipe (LLVM 15, Mesa 22.3.6), Rust 1.100.1, unoptimized workspace code, dependency profile as configured. Command: `CARGO_PROFILE_DEV_OPT_LEVEL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo run --locked -p purna_editor -- --bench --catch-up`. 1440×810 editor target, MSAA and effects off, shadows on, five warm-up frames then 30 measured per case. [Raw JSON](catch-up-bench.json) includes all runs and adapter metadata. First case uses the original benchmark convention of including the baseplate. Each row is a separate run, not a confidence interval.

| Revision | 10,000 static mean / p95 ms | 1,700 dynamic mean / p95 ms | Offscreen Play FPS |
|---|---:|---:|---:|
| 1ef1be3 | 197.49 / 224.15 | 139.38 / 149.32 | 7.17 |
| 0440f91 | 243.99 / 260.41 | 147.98 / 165.01 | 6.76 |
| 611b527 | 236.95 / 263.99 | 148.40 / 181.63 | 6.74 |
| 22d73f8 | 224.66 / 243.64 | 149.56 / 167.21 | 6.69 |
| 146fc3a | 237.04 / 266.52 | 144.72 / 157.48 | 6.91 |

`1ef1be3` is the instrumented baseline before rendering changes. For Play, the harness creates 1,700 unanchored blocks at height 60, starts Play and checks that every block fell. Input time advances by 1/60 s per frame (70 simulation ticks including warm-up). The measured wall interval covers editor frame, simulation, UI, scene and queue submission through device wait. It excludes setup, texture cleanup and display presentation; there is no swapchain. This is **not** end-to-end desktop FPS or the continuous six-parts-per-Heartbeat workload. GPU timestamps cover shadow and scene passes, not compute, post, UI or present. Indirect triangle counts describe candidates, not surviving triangles.

## Feature review

| Area | Branch implementation | Verified scope / gaps |
|---|---|---|
| Shadows, lighting | Existing four light-space cascade queries independent of camera visibility, directional/point/spot lighting | Moving shadow visible in skin captures; no dedicated off-camera regression or photometry |
| MSAA and effects | 4× resolve, separate bloom and color grading switches | `purna_editor --screenshot /tmp/post.png post` on llvmpipe. LDR halo, not HDR bloom |
| PBR | Existing packed albedo/roughness + normal XY/metallic atlas; AO in free channel, eight mips, original procedural CeramicTiles | Alpha channels are linear; albedo mip gamma approximate, no hardware comparison |
| Draw lists | Cached primitive indexing, BVH candidates, compute refinement and indirect opaque draws on supported devices | `indirect: true` in both final cases. Transparent and shadow batches remain direct. No proven net speedup |
| Picking | Triangle refinement of BVH hits for primitives and custom geometry | Committed static pose; no skinned or interpolated picking, no per-mesh BVH |
| glTF | First-clip editor preview, CPU joint palette, GPU deformation and flat normals in color and shadow passes | `--screenshot /tmp/a.png skin0` and `--screenshot /tmp/b.png skin1` show the hinge bending. Single active mesh, single primitive, four influences, 256 joints, static bounds. No saved playback, standalone skinning or morph targets |

## Task ledger

- **0 — partial.** `purna parity` reports 19/3,462 bound declarations including partial methods, 19/19 direct calls after adding five missing cases. Static string matching only; see initial audit below. No live API or desktop FPS.
- **1 — partial.** See feature table. The on-screen editor, real GPU, platform-specific performance and off-camera edge cases remain unverified.
- **2 — partial.** glTF sampler and two-joint fixture only. No Animator/AnimationTrack runtime, R15-style character, new Motor6D behavior, locomotion, Humanoid states or camera modes.
- **3 — not implemented here.** Existing TweenService controls gained tests. GUI, audio, particles, voxel terrain, remotes and VM isolation still need work.
- **4 — partial.** `purna example 0`, `stats`, `run` (12 frames / 24 ticks), `--check`, `parity` and `build` exercised on Linux. Package created, not launched. See `AGENTS.md` and `docs/PLUGINS.md` (proposal only). Multi-selection gizmos, complete undo and Toolbox remain.
- **5 — partial.** `cargo fmt --all`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `CARGO_PROFILE_DEV_OPT_LEVEL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --workspace` passed at 146fc3a (113 tests). No further decomposition of core/script/panels. No new Luau methods claimed. Windows, hardware GPU and live provider APIs not tested.

## Initial inventory · 16289cf

`cargo run --locked -p purna -- parity` inventories bindings against the bundled schema, not the live service. The initial static audit found **19 / 3,462** class function declarations with bindings (including partial implementations), **14 / 19** with direct `:Method(` calls in `purna_script/src/tests.rs`. No direct call found for Instance.FindFirstChild, TweenBase.Cancel/Pause or UserInputService.GetMouseDelta/IsKeyDown. This name-based check can miss indirect calls and count unrelated receivers. It does not execute tests. Includes restricted/deprecated declarations; excludes events, callbacks and datatype methods. Update receiver mapping when adding new service tables.

| Area | Baseline source evidence | Measurement |
|---|---|---|
| Shadows | Directional, four cascade views | Off-camera coverage unverified |
| Lighting | Directional, point, spot | No photometric comparison |
| MSAA | Optional 4 samples | No hardware timing |
| Materials | Packed pbr.png, material index | No verified albedo/normal/ORM mip set |
| Skin | No live glTF deformation | Not benchmarked |
| 10,000 Parts | No matching sample | Not measured |
| 1,700 moving Parts | README reports ~1 FPS during progressive spawning | Not reproduced; no end-to-end value |

Historical `bench-result.json`, Vulkan **llvmpipe** software device, 300 frames per scene, zero moving parts:

| Parts | Mean ms | p95 ms | GPU timer ms |
|---:|---:|---:|---:|
|100|59.56|73.00|41.43|
|1,000|67.64|76.32|49.99|
|5,000|126.26|214.84|106.37|

These historical samples do not establish hardware performance. The earlier report about progressive spawning is not the fixed-count Play test above. `--bench --cpu` is not Play FPS.
