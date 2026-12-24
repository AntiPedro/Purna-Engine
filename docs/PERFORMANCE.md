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
