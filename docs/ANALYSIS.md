# Native editor review — a1b1c8f

Static inspection, not a reproduction of the reported 1 FPS. Paths below are relative to `crates/`.

## P0 — isolate the dynamic-scene regression before changing simulation

1. `purna_editor/src/play.rs::simulate` advances the live model; `purna_runtime/src/lib.rs` takes a Stop snapshot at start. Do not remove that snapshot as a per-frame optimization. `purna_editor/src/panels.rs` also has explicit clone sites; time their call paths separately from steady Play. Explorer already uses `show_rows` (line 335). Row **construction** still traverses expanded descendants on invalidation, or all descendants for search. Count rebuilds and visited vs painted rows on repeated insertion.
2. `purna_renderer/src/lib.rs::sync` uses `changed_since` only with unchanged hierarchy. Adding six Parts per Heartbeat repeatedly invalidates that fast path. A local light plus any changed render slot also forces `extract` and a BVH rebuild. Count fallbacks by reason. Separate light-owner changes from unrelated motion; support append/refit before tackling deletion and reparenting. Compare slot contents, visibility and picking against full extraction after each mutation. Preserve full sync on unknown lineage or overflow (`purna_core/src/lib.rs::touch`, 16,384 records, not frames).
3. `purna_renderer/src/gpu.rs`: repacking sorts the scene and up to four caster lists, rebuilds mesh indices and computes inverse-transpose matrices per appearance. Cache normal transforms per refreshed slot, then separate mesh lifetime from camera visibility. Retain transparent depth order and off-screen casters. Check non-uniform scales, custom meshes, shadow toggles and world replacement.
4. Benchmark protocol: same release profile, adapter, resolution, seed and camera path on both revisions. Record steady 1,700 awake bodies separately from six new bodies per Heartbeat, frozen scene, camera-only motion and shadows off. Warm up 30 frames; collect 300, median/p95 simulation, extraction, packing, submission, GPU and presentation intervals separately. Report admitted vs requested bodies. A static `--bench` or software adapter result cannot validate Play on Windows. No before/after numbers collected here.

## P1 — bound assistant authority before adding network access

`Cargo.toml` has no assistant crate. Keep transport independent of egui. Bind credentials to provider and origin, reject cross-origin redirects, mask custom headers too, and never expose raw server bodies in diagnostics. Use local mock fixtures for partial SSE, interrupted tool arguments, retries before first output, cancellation and duplicate calls. A cache of model names must not become an allowlist for custom endpoints.

Resolve paths on the UI thread; reject ambiguous siblings and stale project/turn IDs. Validate locked descendants and service invariants before recursive operations. Stage a turn against a revision, validate again before applying, and use the core edit journal once. Never keep an edit open across network waits: unrelated user edits could join the same undo. Test Play starting mid-stream, Stop, project switch, partial failure, Ctrl+Z and redo. Treat script text and Output as untrusted data, not instructions.

## P1 — separate simulation and presentation

`purna_physics/src/lib.rs` consumes a change cursor. Preserve the 120 Hz script tick, 240 Hz solver and admission policy; interpolate previous/current poses for display only. Reset both samples on teleport, respawn and Stop. Test equivalent time partitioning, sleeping/waking, dense and distributed spawns and deleted joint endpoints. `purna_render/src/clips.rs` import is not playback: specify bind-pose space, joint ownership and animation/physics precedence before Motor6D integration.

## P2 — reduce regression surface

Split Explorer and Properties from `purna_editor/src/panels.rs`; isolate journal/history from `purna_core/src/lib.rs` and scheduler/VM bindings from `purna_script/src/lib.rs`. Move tests with their subjects, keep public paths stable, and verify history overflow, duplicate edits, VM isolation and deferred callbacks before changing behavior. `docs/architecture.md` describes Bevy plugins and planned crates, not the current Cargo workspace. Use the workspace manifest as the inventory until corrected.
