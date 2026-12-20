# Native architecture

The Cargo workspace builds native Rust programs. `purna_editor` hosts egui and docking, `purna` is the standalone player/packager. Both use the scene model; neither is a Bevy plugin host.

- `purna_core`: arena and revision log in `lib.rs`, class and typed property definitions in `classes.rs`, subtree snapshots in `clipboard.rs`, persistence in `project.rs`. Public types remain re-exported from the crate root.
- `purna_runtime`: Play owns an edit snapshot, client/server Luau sessions and a fixed-step physics world. `purna_script` separates object bindings (`object.rs`) from compile-only checks (`diagnostics.rs`). `purna_physics` owns Rapier, attachment bindings and previous poses. Editor presentation samples never write to the model.
- `purna_render`: mesh and clip import. `purna_renderer`: retained slots, BVH, culling, draw packing and GPU pipelines. A missing change token requires full extraction. `purna_gfx`: native graphics host and device resources.
- `purna_editor`: Explorer, Properties and Output live in `panels/`. `assistant.rs` owns chat and the staged edit, `assistant/tools.rs` resolves paths and invokes core operations on the UI thread. `purna_ai` owns provider configuration, serialization, network workers and events; it does not own the scene. Credentials are stored outside project files. See the README before enabling tools.

See [analysis](ANALYSIS.md) for findings at the original baseline, and [progress](../PROGRESS.md) for subsequent changes and measurement scope.
