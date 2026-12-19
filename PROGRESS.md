# PROGRESS

Toolchain note: Rust 1.100.1; latest crates found: bevy 0.20.1, bevy_egui 0.43.2 (needs rustc 1.95),
egui_dock 0.23.0, avian3d 0.8.0. Their APIs post-date my knowledge, so they must be checked against
the crate sources before use; none are used yet.

| # | Stage | Status |
|---|-------|--------|
| 0 | Repo files, CI, workspace | partial: files done, no screenshots yet |
| 1 | Bevy window, scene, fly camera, grid | partial: code written, cargo check + clippy pass; NOT run (sandbox has no GPU/display), so untested visually |
| 2 | egui_dock editor layout, theme | partial: menu bar, ribbon (Home), dock layout (Viewport/Explorer/Properties/Output), status bar, FPS overlay, dark theme written; cargo check + clippy pass, NOT run visually. Missing: light theme, splash/start screen, layout save/load, ribbon tabs other than Home, real menu actions |
| 3 | Instance system, services, Explorer, Properties | partial: purna_core DataModel (tree, services, create/destroy/reparent, schema-validated typed properties, 5 unit tests pass); Explorer shows the real tree with search, select, right-click Insert/Delete; Properties are generated from the class schema (not Bevy reflection). NOT run visually. Missing: Instance <-> Bevy entity sync (Stage 4), drag-drop reparent, F2 rename, attributes/tags, visibility/lock icons |
| 4-14 | everything else | NOT DONE |

Versions in use: bevy 0.20.1, bevy_egui 0.43.2 (egui 0.36), egui_dock 0.21.1 (0.23 needs egui 0.38 and does not match).
Next: finish Stage 2 leftovers (splash, light theme, layout save), then Stage 3. Run `cargo run -p purna_editor` locally to verify Stage 1.
Note: full `cargo test --workspace` rebuilds Bevy at opt-level 3 and takes very long in the sandbox; test per crate.
