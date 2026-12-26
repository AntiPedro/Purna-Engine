# Measured performance

2-core Linux sandbox, release builds, **software Vulkan (Mesa lavapipe)**, 1280x720. "CPU draw" is real
CPU work in `Renderer::draw`; "GPU" is the software rasteriser and says nothing about a physical GPU.
Windows and hardware GPUs were not measured.

Reproduce:

```sh
cargo test --release -p purna_renderer -- --ignored --nocapture --test-threads=1
cargo test --release -p purna_runtime play_cost -- --ignored --nocapture
cargo test --release -p purna_script interpreter_speed -- --ignored --nocapture
```

## Large worlds (CI runner, `bench` job)

GitHub `ubuntu-latest`, release, software Vulkan, 1280x720. Runners differ by about 2x in speed,
so compare rows of one run; where "before" is another run, only large differences mean anything.
Run it with the CI workflow's "Run workflow" button. Windows, macOS and hardware GPUs were not measured.

10 000 parts (boxes, spheres, cylinders) over 1200 x 1200 studs, camera moving, one run:

| case | CPU draw ms | GPU ms | triangles |
|---|---|---|---|
| before (full detail) | 2.07 | 242.4 | 2 755 652 |
| level of detail | 1.46 | 50.7 | 130 648 |
| level of detail + streaming 300 | 1.03 | 34.7 | 15 152 |

Physics, 6 000 falling parts over 600 x 450 studs with a player, one run: **17.38 ms** a frame,
**4.35 ms** with streaming 128.

Paths around staggered walls on a 600 x 600 floor: a 240 stud goal was reported unreachable before
(15.25 ms); now it is found (15.92 ms). 48 studs 3.33 ms, 128 studs 14.01 ms. An unreachable
distant goal now costs more, up to 100 000 cells instead of 20 000.

Measured and left unchanged (not the bottleneck or not addressed):

| work | time |
|---|---|
| 1000 script property gets | 0.24 ms |
| 1000 property get + set | 0.60 ms |
| 1000 `FindFirstChild` | 1.05 ms |
| 200k float loop, wasm / native | 1.89 / 0.21 ms |
| 10k parts all moving, renderer CPU (sync part) | 9.45 ms (5.12) |
| 10k parts falling, no streaming | 17.11 ms |

Memory: 10 000 anchored parts in Play went from 62 to 71 MB and 0.62-0.79 to 0.95 ms a frame,
because all of them now have collision (parts past 6 000 had none before). Renderer test process:
about 400 MB including the software driver; streaming does not free memory.

## Renderer, before -> after shadow-map reuse and packed-mesh caching

| parts | case | CPU draw ms | software GPU ms | draws | RSS MB |
|---|---|---|---|---|---|
| 100 | idle | 0.13 -> 0.12 | 156 -> 154 | 4 | 212 -> 206 |
| 100 | camera moving | 0.32 -> 0.25 | 187 -> 163 | 14 | 212 -> 206 |
| 100 | all parts moving | 0.38 -> 0.43 | 189 -> 224 | 14 | 212 -> 206 |
| 1000 | idle | 0.14 -> 0.14 | 278 -> 291 | 4 | 330 -> 325 |
| 1000 | camera moving | 1.04 -> 0.62 | 420 -> 318 | 14 | 328 -> 325 |
| 1000 | all parts moving | 1.53 -> 1.56 | 410 -> 405 | 14 | 331 -> 326 |
| 10000 | idle | 0.14 -> 0.14 | 713 -> 684 | 4 | 782 -> 778 |
| 10000 | camera moving | 7.97 -> 3.56 | 1516 -> 858 | 16 | 826 -> 889 |
| 10000 | 1% moving | 7.14 -> 6.57 | 1404 -> 1444 | 16 | 826 -> 895 |
| 10000 | all parts moving | 11.61 -> 10.79 | 1455 -> 1410 | 16 | 862 -> 895 |

Imported 33k-triangle mesh, camera moving: CPU draw 5.20 -> 0.35 ms.

Differences of about 10 % in rows the change does not touch are run-to-run noise. RSS is the whole test
process, including the software driver.

## Play (physics at 240 Hz, no rendering)

| parts | anchored frame ms | falling frame ms |
|---|---|---|
| 100 | 0.09 | 0.47 |
| 1000 | 0.22 | 2.95 |
| 10000 | 0.90 | 32.07 |

## C++ scripts (wasmi)

| work per frame | time |
|---|---|
| 200k float loop iterations | 3.11 ms (native Rust 0.51 ms) |
| 1000 property get + set | 5.81 ms |

wasmi was kept: typical scripts are dominated by host calls, not by interpretation, so wasmtime would not
remove the larger cost. Each entry is limited to 20M wasm instructions (a 1M iteration float loop
exceeds it).

## Remaining bottlenecks, largest first

1. 10k unanchored parts: physics, about 32 ms per frame.
2. 10k moving parts: renderer sync, about 5 ms per frame (string property lookups per slot).
3. Host calls through the Luau object layer.
