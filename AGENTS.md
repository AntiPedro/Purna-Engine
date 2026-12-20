# Working on Purna

- Start a topic branch from main. Keep one concern per Conventional Commit; never rewrite shared history.
- Work from public specifications and independently authored code. Preserve existing file headers, credits and licenses. Record source and permission for new assets in `data/ASSETS-LICENSES.md`.
- `purna_core` owns scene mutations; `purna_script` lends a model to Luau; `purna_runtime` drives Play. Keep renderer and runtime independent of editor panels. Never reorder persisted material/class IDs.
- Add Luau assertions in `crates/purna_script/src/tests.rs` for every new script method. Check receiver ownership in `crates/purna/src/parity.rs`. A registration or source hit is not conformance.
- Before **each** commit: `cargo fmt --all`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace`. Stop on failure. Check `git diff --cached --check` and inspect staged files.
- `cargo run --locked -p purna -- parity` is offline. `cargo run --locked -p purna_editor -- --bench --catch-up` needs an adapter. Distinguish offscreen, CPU-only, and presented-frame measurements. Report platform, hardware, settings and untested paths. See `docs/STATUS.md`.
