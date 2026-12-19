# PROGRESS

Toolchain note: Rust 1.100.1; latest crates found: bevy 0.20.1, bevy_egui 0.43.2 (needs rustc 1.95),
egui_dock 0.23.0, avian3d 0.8.0. Their APIs post-date my knowledge, so they must be checked against
the crate sources before use; none are used yet.

| # | Stage | Status |
|---|-------|--------|
| 0 | Repo files, CI, workspace | partial: files done, no screenshots yet |
| 1 | Bevy window, scene, fly camera, grid | partial: code written, cargo check + clippy pass; NOT run (sandbox has no GPU/display), so untested visually |
| 2-14 | everything else | NOT DONE |

Next: Stage 2 (bevy_egui 0.43.2 + egui_dock 0.23.0 editor layout). Run `cargo run -p purna_editor` locally to verify Stage 1.
Note: full `cargo test --workspace` rebuilds Bevy at opt-level 3 and takes very long in the sandbox; test per crate.
