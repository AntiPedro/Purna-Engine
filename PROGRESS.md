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

## Bevy-ECS yeniden tasarımı (branch: bevy-engine)

Neden: 6 Part/Heartbeat testinde 1722 parçada 934 ms/kare (GPU 7 ms, CPU 3 ms) -> maliyet çizimde değil, parça sayısıyla büyüyen
tam-ağaç kopyalama/diff, tüm Explorer satırlarını çizme ve sabit adım yetişme sarmalıydı.

Yapıldı: `purna_core::world` — her Instance bir Bevy entity (Instance/Class/Part bileşenleri, ChildOf hiyerarşisi, bevy_reflect kaydı,
servisler). Başsız ölçüm (`cargo run --release -p purna_core --example stress`): 30.006 Part, değişen-parça sync'i 0,006 -> 0,041 ms/kare.
Bu YALNIZCA ECS tarafı: Luau, render, Explorer ve GPU dahil değil.

Sıradaki: editör/render bu modele taşınacak (paylaşımlı mesh+malzeme ile otomatik batching, Explorer sanallaştırma, Heartbeat başına tek
çalıştırma + süre bütçesi, sabit adım yetişme sınırı). Eski `DataModel` taşınma bitince silinecek. Editör crate'i şu an eski modelde,
Bevy ile yeniden derlenmedi (disk temizliği sonrası).

Kaynak kodda upstream motor adı yalnızca `purna_core::engine` (cephe) ve `purna_engine` crate'inde geçer; editör `purna_engine` üzerinden içe aktarır. Cargo.toml'da `bevy` bağımlılık adı kalmak zorunda (derive makroları bu adı arar). Editör bu cepheyle henüz derlenmedi, doğrulama GitHub CI'da.
