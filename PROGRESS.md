# Culling, fog, performance (branch feat/cpp-engine)

- Culling: mesh, skinned-clip and interpolated-pose bounds replace the unit-box assumption. Static primitive parts did not reproduce any culling fault in offscreen pixel tests.
- Fog: `Lighting.FogColor/FogStart/FogEnd` and `Atmosphere.Density/Color` drive the shader; sky and transparent objects use the same curve. The old hard-coded 32..185 haze is gone, so default scenes are now clear.
- Performance: see `docs/PERFORMANCE.md`. C++ builds in the background on Play; packaged games carry compiled modules.
- Not started: removing Luau (direct Rust host API, porting `services.rs` game systems and examples to C++) and the remaining placeholder classes / asset materials.
- Verified on Linux with Mesa lavapipe only. No Windows, DX12, physical GPU or interactive UI check.

# Branch merge: real C++ (wasm) + 13 classes

`feat/cpp-wasm-scripting` is the base; from `feat/cpp-scripting-and-classes` only the classes, their tests, icons and logo were taken. The C++-to-Luau transpiler (`cpp/parse.rs`, `cpp/gen.rs`) was not taken. New classes (`partial`): Sound, SoundGroup, Animation, Animator (+ AnimationTrack), ParticleEmitter, Fire, Smoke, Sparkles, Beam, Trail, Decal, Texture, Configuration, HttpService. Sound and animation run a logical clock only (no audio device, no bone poses) and nothing new is rendered.

# Class batch 6b - Tool, Accessory, Seat, VehicleSeat + icons and logo

`Tool`, `Accessory`, `Seat` and `VehicleSeat` are `partial` and work in Play (see `docs/CLASSES.md`, Batch 6b): backpack and hotbar (keys 1-9, left mouse, Backspace), pickup by walking into a loose tool, `Humanoid:EquipTool/UnequipTools/AddAccessory`, seating with `Occupant`/`SeatPart`/`Seated`, `VehicleSeat` throttle and steer. Seats are real base parts now (`ClassName::is_base_part`). New Luau tests cover each path and `parity.rs` checks that the new methods are bound and called. Explorer icons were added for every working class that used the generic fallback (Tool, Seat, VehicleSeat, Accessory, welds, click/prompt, remotes, bindables, value objects). The brand logo is now tightly cropped (512 px, transparent) and `logo.svg` matches it.

`cargo fmt`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace` pass on Linux. No interactive desktop, GPU or Windows check: the editor wiring (digit keys, mouse button, icons) compiles but was not driven by hand.

# Class batches 2 and 6a — welds, remotes, prompts, click detectors

`WeldConstraint` and `Weld` build Rapier fixed joints from `Part0`/`Part1` (stored as dotted full names, exposed to Luau as Instances); `RemoteEvent` and `RemoteFunction` now cross between the server and client VMs during Play (new `purna_script::{Packet, Wire}` plus a pump in `purna_runtime`; a lone VM loops back); `ProximityPrompt` (distance, key, hold duration, all signals, `InputHoldBegin/End`) and `ClickDetector` (hover, left and right click picked in the Play viewport). All six are `partial` in `classes.json`, creatable with `Instance.new`, and covered by Luau and physics tests plus an end-to-end Play test (`remote_events_and_prompts_cross_the_server_client_boundary`). Details and limits in `docs/CLASSES.md`.

`cargo fmt --all`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace` pass on Linux. No interactive desktop, Windows or GPU check: the editor wiring (E key, viewport hover/click) compiles and the runtime path is tested, but was not driven with a mouse.

# Editor design v3 — flat Sentez + class batch 1

Replaced the v2 floating-card chrome with a faithful port of the Sentez layout: the exact Sentez dark/light palette, chrome (menu, ribbon, dock tab strips, status bar) on the darker `side` tone, content on `bg`, panels edge to edge with 1 px hairline separators (also the resize handles), outline-free filled controls, 12 px controls / 16 px menus, round icon buttons, Inter typography. `theme.rs` is the single source; `kit.rs` widgets were already Sentez-shaped and are unchanged. Screenshots: `docs/screenshots/design-v3-*.png` (CPU raster harness, no 3D viewport; faint diagonal seams on translucent plates are a harness artefact).

Class batch 1 (all backed by Luau tests in `crates/purna_script/src/tests.rs`, receivers listed in `parity.rs`): `IntValue` (whole numbers, now `full`), `ObjectValue` and `CFrameValue` (`Value`, destroyed targets read as nil; script-side, not serialized), `Changed` on every value object, `BindableEvent` (`Event`, `Fire`, `Wait`), `BindableFunction` (`OnInvoke`, `Invoke`) and the `Debris` service (`AddItem`). They are now insertable from Explorer and `Instance.new`. Fixed: comparing an instance with itself (`a == a`) raised a userdata borrow error. See `docs/CLASSES.md` for the plan of the next batches.

`cargo fmt`, `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace` pass on Linux. No interactive desktop, Windows or GPU visual check.

# Editor design v2 — floating cards

Redesigned `purna_editor` chrome from the Sentez (Rust + egui) language: panels are rounded floating cards on a darker canvas with 6 px gutters, a card-shaped ribbon, canvas-coloured menu/status bars, a sliding segmented tab control, and one 140 ms ease for every hover, selection, toggle and chevron (`kit::ease`). The running indicator breathes while Play is active. The viewport texture follows the card's rounded corners.

Fixed: `kit::search_field` used `with_layout`, which claimed the whole remaining panel height, so Explorer and Properties looked empty; Explorer rows were never built for a revision-0 scene (`row_key` is now an `Option`). Both have regression tests. Screenshots (`docs/screenshots/design-v2-*.png`) come from the CPU raster harness in `shot.rs` — they exclude the 3D viewport, and the faint diagonal seams on translucent plates are harness artefacts. `cargo clippy -p purna_editor -- -D warnings` clean, 22 editor tests pass on Linux. No interactive desktop, Windows or GPU check.

# Sentez design applied to the editor

Ported the Sentez (Rust + egui) visual language to `purna_editor`: black-and-white dark/light palettes (`theme::Pal`), Inter typography embedded from `assets/fonts`, 8–14 px corner radii, thin floating scroll bars, soft popup shadows, rounded flat dock tabs (`theme::dock_style`) and a chat-style AI Assistant (right-aligned user bubbles, pill composer with round send/stop button, collapsed tool results, inline error notice). View ▸ Appearance switches Dark/Light and persists to `theme.txt` beside `language.txt` (EN/TR). Logic, panel layout and persisted IDs unchanged. `cargo clippy -p purna_editor --all-targets --locked -- -D warnings` clean on Linux; no interactive desktop, Windows or GPU visual check performed.

# Catch-up · instrumentation and renderer preview

[Status and limitations](docs/STATUS.md) · [all offscreen samples](docs/catch-up-bench.json). 19 bound class methods including partial implementations; 19 direct Luau call sites by method. Static 10k probe: 197.49 → 237.04 ms. Dynamic 1,700-block Play: 7.17 → 6.91 offscreen FPS. Software Vulkan only; no speedup claim.

Added headless tools, triangle refinement, indexed primitive caching, layered PBR mips, procedural ceramic tiles, optional LDR effects, opaque compute/indirect draws and a single-clip GPU skin preview. 113 workspace tests passed on Linux at 146fc3a. Windows, hardware GPU, actual presentation and live APIs unverified. Remaining work is tracked by task in STATUS.md.

# Native module split and verification

`panels.rs`: Explorer / Properties / Output. `purna_core`: classes / clipboard. `purna_script`: object bindings / diagnostics / tests. Crate-root interfaces retained. Added revision overflow/coalescing and syntax-only regression tests. Updated docs/architecture.md to describe the active native crates.

Linux x86_64 Rust 1.93.0 at 90eba28: `cargo fmt --all`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace` (106 passed). No interactive desktop, Windows, real GPU or live provider results. Earlier measurements below have separate scopes. Branches are stacked from a1b1c8f: docs/native-analysis → feat/native-assistant → perf/native-scene → feat/native-physics → fix/native-modules. Revert dependent changes newest first.

# Native physics

Added cylindrical/planar constraints and an attachment motor with two-pose playback. 1,700 distributed falling bodies for 12 steps, motor detachment and joint creation tests passed on Linux. Added editor-only presentation interpolation. Fixed timestep 120 Hz and admission limits unchanged. No sustained stress FPS, hardware GPU or Windows QA; imported glTF playback not connected.

# Renderer sync — Linux dev profile, opt-level 1

`cargo run --locked -p purna_editor -- --bench --cpu`. Same harness on 23a275a and after renderer changes. 1,700 scripted transforms initially; 30 warmup + 300 measured frames. Timer covers World::sync only. No Play, physics, UI, camera packing or GPU in these numbers.

| Parts added/frame | before median / p95 ms | after median / p95 ms |
|---|---|---|
| 0 | 1.0960 / 1.2249 | 0.8056 / 0.8630 |
| 6 | 2.6123 / 3.7425 | 1.4461 / 1.9639 |

Delta path for direct leaf Parts, small BVH append buffer, dense bottom-up refit, cached normal matrices and local-light owner invalidation. Structural fallback still needed for complex trees and history overflow. Explorer already uses show_rows. Windows and physical GPU unmeasured; no end-to-end FPS claim.

# Native assistant

`purna_ai`: three wire formats, streaming worker, retry, private file settings and local mock tests. Editor: dock, EN/TR controls, selection context, approval and staged scene operations. Not verified interactively, on Windows, physical GPUs or live endpoints. See README for protocol and cancellation limits.

# Native review — a1b1c8f

Static analysis: [priorities and validation plan](docs/ANALYSIS.md). Corrected the README description of Explorer and renderer sync. No runtime changes, performance measurements, Windows, physical GPU or live provider verification in this review. Earlier results below are historical.

# Tur 2 — yerel sonuçlar (Windows doğrulaması bekleniyor)

Hedef AntiPedro/Purna-Engine 178df1f; dış kaynak yuxbie/engine c117d0c9ee15e4317cc94b36e4fb0ff178e1439a. Kaynak sahibi izniyle, MIT hedef korunarak. Uzak depoya gönderim veya CI çalıştırması yapılmadı. A/B/C aşağıda sırasıyla ölçüm, uyarlama ve dil olarak gruplandı.

## A — 1000 ms / gerçek ölçüm

Eski viewport `1000 / max(fps, 1)` ile henüz örnek yokken ve bir saniyeden uzun aralıklarda tam 1000 ms gösteriyordu. Çizimler arasındaki bekleme de ölçüme giriyordu. Artık ilk örnek yoksa çizgi gösteriliyor. FPS sunumdan sunuma, aktif süre surface edinimi öncesinden present sonrasına. `idle_ms` iki kare arasındaki olay işleme ve bekleme aralığı; GPU süresi son tamamlanan asenkron ölçümdür, aynı satırdaki CPU sürelerine eklenmez. `encode_ms` arayüz çizim hazırlığı ve kalan küçük çizim işleri, `submit_ms` egui kuyruk gönderimi, `scene_ms` sahne gönderimi dahil. İz açıkken istenen sayıya kadar yeniden çizim zorlanır; bu, olağan boşta kullanım profili değildir.

Linux x86_64 / Xvfb 1280×800 / Mesa yazılımsal Vulkan, başlangıç projesi, giriş yok. `docs/linux-first-run-20.json`: ilk denemede 1. kare 1297,62 ms; eski birleşik hazırlık + gönderim 825,70 ms. Takip eden GPU örneği 822,23 ms. Bu erken sürümde ayrı encode alanı yok. Gerçek bir ilk kare gecikmesi de mümkün, kesin sürücü/derleme nedeni kanıtlanmadı.

`docs/linux-frame-trace.json`: son ikiliyle 600 kare, 28,37 s, 1000 ms ve üstü 0 kare. İlk kare 572,47 ms (UI 260,02; sahne 165,75; gönderim 110,26). 2–600: aktif medyan 44,90 ms, p95 52,58 ms, en yüksek 64,80 ms. Medyan submit 26,30 ms ve present 13,12 ms; boşluk 0,59 ms, asenkron GPU 27,38 ms. Windows veya fiziksel GPU sonucu değildir. Gerçek Windows takılmasının kök nedeni doğrulanmadı.

Windows: yeni purna_editor.exe ile yazılabilir klasörde `purna_editor.exe --trace-frames 600` çalıştırın. Kayıt tamamlanınca çalışma dizinindeki `frame-trace.json` dosyasını gönderin.

## B — uyarlama ve sınırlar

- `data/schema/{classes,enums,defaults,default-overrides}.json`, `baseline.toml`, `data/config/properties.toml`, `data/theme/class_icons.toml`, `crates/sentez-reflection/src/{db,defaults,model,raw}.rs` → `purna_core/src/schema.rs`, `purna_editor/src/panels.rs`. 955 sınıf, 664 enum; 6 tam (yalnız Purna yerel sözleşmesi), 31 kısmi, 918 yer tutucu; Purna Vehicle ayrıca korunur. Insert Object yalnız desteklenen ve uygun ebeveynli sınıfları ekler. Aramada pasif yer tutucu örnekleri, tip ve varsayılan ipuçları, kategori, öncelik ve sayısal aralıklar. Şema salt okunur; yazma/doğrulama Purna tiplerinde. Tam API, tüm ikon çizimleri ve tüm alanlar uygulanmadı. JSON başında `_origin`, PNG içinde Origin metaverisi kullanıldı.
- `crates/sentez-physics/src/{joints,groups,queries,massless}.rs`, `data/config/physics.toml` → `purna_physics/src/{lib,bindings,policy}.rs`. Altı mevcut bağlantıya Rod, 32 gruplu simetrik Rust matrisi, CanQuery, grup/hariç listeli raycast, deklaratif kaynak bileşeninde Massless, isteğe bağlı UseMaterialPhysics. Tüm eklemler, şekil sorguları ve Luau PhysicsService yok. Rapier enhanced-determinism varsayılan kapalı; purna_physics/deterministic ayrı, parallel ve simd isteğe bağlı. Başlangıç kodunda belirtilen iki kabul sınırı bulunamadı. 6000 gövde ve varsayım olarak 1 stud hücre başına 64 yeni dinamik gövde kabulü eklendi; mevcut gövdeler ve oyuncu öncelikli. 120 Hz ve 0,1 s dt sınırı değişmedi. Kabul sayıları test edildi, stres FPS'i ölçülmedi.
- `crates/sentez-luau/src/{error_text,number_format,signals,scheduler}.rs` → `purna_script/src/{error_text,number_format,services,lib}.rs`. Hata sadeleştirme, vektör biçimi, IsA, izinli Instance.new, sayısal Enum.Material, görevlere hazır parti ve ertelenmiş GetPropertyChangedSignal. Bildirimler normal Luau özellik ve Name yazımları için; tüm DOM, fizik ve editör olayları değil. Eski Player kök parçası nil kontrolü korunur. İlk IsA yükü zaman aşımına yol açtığı için katalog betik süresi başlamadan hazırlanır.
- `data/materials/{materials,sources}.toml`, `textures/*`, `tools/gen_textures.py` → `tools/pack_materials.py`, `data/materials/pbr.png`, `purna_renderer/src/{gpu.rs,scene.wgsl}`. 38 prosedürel set, 128² renk/pürüzlülük ve normal/metalik katmanlar, 3 düz malzeme, ~2,5 MiB. Eski ilk 9 indeks korundu. wgpu kalır. Basit dünya projeksiyonu; tam malzeme tablosu davranışı ve mip zinciri yok. CPU renderer ve Studio kaynak kodu taşınmadı.
- `crates/sentez-import/src/{gltf_importer,model}.rs` → `purna_render/src/{import,clips}.rs`: eklemler, ters bağ matrisleri, TRS anahtarları ve interpolasyon; sentetik glTF testi. Oynatma ve skin deformasyonu yok.
- `crates/sentez-project/src/templates.rs`, `data/templates/{baseplate,classic_baseplate,flat_terrain,empty}.toml` → `purna_core/src/templates.rs`, File → New. Dört Workspace varyantı `.purna` v1 ile gidiş dönüş testli. Purna servisleri ve başlangıç betikleri korunur; voxel arazi, post efektler ve birebir kamera eşliği yok.
- Yalnız inceleme: `data/gameplay/*.luau` (players, humanoid, camera_module, control_module, movement dahil), `crates/sentez-anim`, `data/characters/default` ve `data/animations` içindeki 43 klip: **karakter turu için hazır**. Karakter kodu değiştirilmedi, bu içerikler eklenmedi.

## C — dil ve test

View → Language / Dil: İngilizce ve Türkçe; seçim dock ayarları yanında saklanır. Dosya menüsü, temel komutlar, sekme, filtre ve panel metinleri çevrildi. API adları sabit; tüm araç ipuçları, hata ve tanılar çevrilmedi.

Linux Rust 1.93: fmt --check, clippy --workspace --all-targets --locked -- -D warnings, test --workspace --release --locked -- --test-threads=1 (93 geçti), build --workspace --release --locked geçti. 2 vCPU, 1,9 GiB; CARGO_BUILD_JOBS=2, CARGO_PROFILE_DEV_DEBUG=0, CARGO_PROFILE_RELEASE_LTO=off, CARGO_PROFILE_RELEASE_CODEGEN_UNITS=32, CARGO_PROFILE_RELEASE_OPT_LEVEL=0. Optimizasyonsuz release profili; varsayılan optimize build ve Windows denenmedi. Eşzamanlı yükte bir VM süre aşımı görüldü, süre sınırı gevşetilmedi. Kontroller ara ve son sürümlerde, her dosya değişikliğinde değil.

<!-- round2-end -->

SIRADAKİ: G — son testler ve belge

A/B ek: BVH ile viewport picking, kalıcı dünya + dirty refit, indexed storage instancing, dört ayrı caster listesi (kamera dışı dahil), CastShadow, Ambient, ShadowSoftness, PCF ve geçiş eklendi. CPU fazları, RAM ve offscreen bekleme alanları eklendi. Kamera değişimi ve hareket hâlinde liste paketleme maliyeti sürüyor.

F kısmi: Ctrl+H, bağlama özel öneriler, ilgili menüde imza ipuçları, ardışık Output tekrar sayacı. 400ms debounce ve dalgalı çizgi önceden vardı. Çoklu imleç, tam imza desteği ve hata bağlantıları TAMAMLANMADI. D geçiş testi iki klasör ve yeni model için güncellendi.

E kısmi: 16384 değişikliklik revision geçmişi (taşmada tam sync), yalnız değişen bağlı cisimler, sabit ve uyuyanlar için yazma atlama, yüksekten düşme testi. Solver ve KCC mevcut; interpolasyon, tüm eklemler ve stres ölçümleri TAMAMLANMADI.

D kısmi: yeni projelerde StarterCharacter, Luau ile clone ve ilk poz, Stop çoklu seçimi geri alır. Hareketli eklemler Luau pose tablosu; Motor6D runtime, hayalet önizleme, tüm hareket/kamera hedefleri ve Windows ilk kare doğrulaması TAMAMLANMADI.

C kısmi: filtrelenebilir veri sınıfları, gruplar, ebeveyn kuralları, sağ tık (Explorer/viewport ve property etiketleri), F2, grup kısayolları. İlk core testinde Script altına Value izni yaprak kuralını ihlal etti, geri alındı. Tam çoklu işlem, sekme seçenekleri, sınıfların runtime kapsamı TAMAMLANMADI.

B kısmi: WebGPU altı düzlemde bölmeden önce seçim çizgisi kırpma, köşeler, gizmo koruması, baseplate screenshot kipi ve test eklendi. CSM/PBR/post kalite hedefleri TAMAMLANMADI.

A kısmi: her girdi olayında DataModel kopyalama ve diff, tüm Explorer satırlarının çizimi, her kare sayaç/işaret taraması, tüm buffer yüklemeleri ve anahtar için byte kopyalama saptandı. Sparse edit günlüğü, global/ağaç/slot revision, show_rows, sabit sahne paket önbelleği ve değişen instance aralıkları eklendi. 13 core testi geçti. Kamera veya dünya değişince yeniden çıkarım, lineer picking, gölge caster filtreleri, dinamik sync, storage/indexed ve tam profil TAMAMLANMADI. Push başarısız: GitHub kimlik bilgisi yok.

Başlangıç 236b041. varsayım: benchmark başsız, 1440×810, 5 ısınma + 300 ölçüm; hareketli test fizik değil. A TAMAMLANMADI: CPU alt kalemleri ve RAM eksik. Ortam Linux x86_64, Rust 1.93, 2 vCPU, 1.9 GiB, CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=32 CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_BUILD_JOBS=2. Uzak CI / Windows TEST EDİLMEDİ.

SIRADAKİ: Aşama 7 — Windows doğrulaması ve açık maddeler

## 7 — yerel çıkış, TAMAMLANMADI

Başlangıç 8f27306. varsayım: son mesaj öncelikli; push denenmedi, uzak CI TEST EDİLMEDİ. GitHub Actions ve Windows exe TEST EDİLMEDİ. Tüm aşamalar kısmi; alttaki günlükler o aşama sonundaki durumu kaydeder. Bu son turda 3. aşamada eksik kalan **4 katmanlı texel hizalı gölgeler, PointLight ve SpotLight** eklendi; ikonların bir bölümü ayrıştırıldı. 6. aşamada RunContext alanı ve yönlendirme eklendi. Hâlâ TAMAMLANMADI: albedo/normal/ORM dokuları, bloom/post, indirect draw, kusursuz gölge geçişleri ve ekran dışı gölge üreticileri, kesin geometri picking, çoklu dönüşüm, izin modeli, eksiksiz IDE/şema ve tüm kaynakların satır satır denetimi. Bazı etkileşimler yalnız derlendi; elle TEST EDİLMEDİ.

- Rust 1.93.0 Linux x86_64: fmt ve fmt --check, clippy --workspace --all-targets -- -D warnings, test --workspace **73 geçti**, release editor + purna geçti. CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_OPT_LEVEL=0 CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=32 CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_BUILD_JOBS=2. cargo tree --workspace --locked içinde Bevy eşleşmesi 0.
- `purna example 1`, `purna build`, paketlenmiş Linux Coin Rush `--check` ve Xvfb CPU Vulkan `--smoke` (3 kare) geçti. Editörden bağımsız oynatıcı, HUD pencere başlığında. Aynı platformda paketler. build-exe.yml editör ve CLI üretmek üzere güncellendi; çalıştırılmadı.
- Son görüntüler: [Home](docs/screenshots/final-home.png), [Script](docs/screenshots/final-script.png), [Insert](docs/screenshots/final-insert.png), [Gizmo](docs/screenshots/final-gizmo.png), [Işık](docs/screenshots/final-lights.png), [MSAA](docs/screenshots/final-msaa.png), [Play](docs/screenshots/final-play.png), [Coin Rush](docs/screenshots/final-coin.png), [Benchmark](docs/screenshots/stage7.png). Referansla birebir değildir.

### Profil: 10.000 Part

`target/release/purna_editor --screenshot docs/screenshots/stage7.png bench`. Linux x86_64, 2 vCPU, 1.9 GiB, Mesa 22.3.6 llvmpipe LLVM 15 CPU Vulkan; 1440×810 editör hedefi, MSAA 1×. Baseplate dahil 10.000 Part ve ayrıca SpawnLocation. Statik kamera, frustum açık; 5 ısınma + 10 ölçüm aritmetik ortalaması. CPU sütunu egui dahil submit sonuna dek geçen duvar süresidir, GPU beklemesi içerebilir. Zaman damgaları asenkron son tamamlanan renderer geçişidir. Kare sonu cihaz beklemeli; CPU ve GPU toplanmaz.

| Sahne | CPU gönderim ms | Gölge ms | Sahne ms | GPU toplam ms | Bekleme dahil kare ms | Draw | Üçgen |
|---|---:|---:|---:|---:|---:|---:|---:|
| 4 katman, sabit önbellek sıcak | 178.985 | 0.328 | 151.465 | 151.793 | 199.506 | 2 | 117613 |

Darboğaz: dört gölge geçişi her karede aynı geometriyi çiziyordu (önce 6 draw / 588061 üçgen). Matrisler, vertex, batch ve instance verileri aynıysa derinlik dizisi tekrar kullanılır; ölçülen gölge süresi boş yükleme geçişidir. Gökyüzü opak nesnelerden sonra çizilir. Hareketli sahnede yeniden çizim, CPU dünya çıkarımı ve yazılımsal piksel maliyeti sürüyor. Tek cihaz sonuçları fiziksel GPU performansı veya FPS vaadi değildir. Gerçek Windows DX12/Vulkan, DPI, kayıt, hareket, altı oyun tam tur ve dinamik performans ayrıca denenmeli.

## 6 — kısmi
Mevcut Avatar, servis modülleri ve Animate bağlandı; hız/zıplama formu, RunContext seçimi, örnek listesi, HUD, dosya yolu ve dizin içi .purna seçimi, kardeş adı çakışması düzeltmesi. Mantık taraması (kısmi): pasif Play düğmeleri bağlandı; File sabit yol değiştirildi; StarterPlayer hız ayarları eklendi; Play sırasında kaydetme engellendi. fmt, strict clippy, 72 test ve release geçti. CPU Vulkan stage6.png. 6 örneğin rig ve HUD ile başlatılması, ok tuşu ile yer değiştirme, zıplama ve kamera testi geçti. TAMAMLANMADI: tüm kodun satır satır taranması, Permissions modeli, eksiksiz ikonlar, her API için ayrı test, her script konumunda RunContext, panel taşmaları, tüm oyunları bitirme QA. Windows ve uzak CI TEST EDİLMEDİ.

## 5 — yerel Play
purna_runtime: ayrı Server/Client VM, 120 Hz sabit adım, Luau girdisi, Rapier ve temaslar, Play/Pause/Stop, Test/Run/Play Here, kamera ve snapshot geri yükleme, Output bağlamları. Player VM sunucudan önce açılır; dünya ortaktır, VM başına require önbelleği. fmt, strict clippy, 70 test, release geçti. CPU Vulkan stage5.png: avatar, Server çıktısı ve 2 script. TAMAMLANMADI: tüm Play sırasında düzenleme kısıtları, hata biçimi standardizasyonu. Windows, uzak CI TEST EDİLMEDİ.

## 4 — kısmi
AABB picking, Ctrl/Shift ve kutu seçimi, seçim çizgileri, eksen sürükleme (Transform: Shift boyut, Ctrl dönüş), hareket için Local/World, snap, Ctrl+C/V (canlı kaynak), Delete, Ctrl+Z/Y patch geçmişi ve kayıt revizyonu. fmt, strict clippy, 69 test, release geçti. CPU Vulkan stage4.png: Part2 üstte ve seçili. TAMAMLANMADI: çoklu toplu dönüşüm, dünya rotasyon halkaları, kalıcı clipboard, tüm işlemlerde geçmiş kapsamı. Windows ve uzak CI TEST EDİLMEDİ.

## 3 — kısmi
GGX ve malzeme tabanlı metal/pürüzlülük, tek gölge haritasında texel hizalama, View üzerinden gölge ve MSAA, GPU instance batch, üçlü buffer, saydam mesafe sırası, gölge/sahne timestamp ve toplam gönderilen draw/üçgen. Önceki frustum testi korunuyor. fmt, strict clippy, 68 test, release geçti. CPU Vulkan stage3.png ve stage3-msaa.png üretildi. TAMAMLANMADI: doku PBR, 4 cascade, nokta/spot, bloom/post ve indirect. uzak CI TEST EDİLMEDİ.

## 2.5 — kısmi, 8f27306 üzerine
varsayım: son talimat gereği push yok; uzak CI TEST EDİLMEDİ. Windows TEST EDİLMEDİ. Linux x86_64 Rust 1.93, dev debug=0 opt=0, release LTO=off codegen-units=32 opt=1 jobs=2. fmt, clippy --workspace --all-targets -- -D warnings, test --workspace (68), release -p purna_editor geçti. cargo tree Bevy eşleşmesi yok.

Eski X aralığı araması ve her değişimde Output çağrısı koddan doğrulandı; eski Windows davranışı yeniden çalıştırılmadı. Merkez ışını AABB, üst üste ekleme ve Duplicate, 4×1×2, F/çift tık, tek seferlik reveal, yakın kamera ve sis. Test: peş peşe iki Part ve egui ile hatalı Avatar yazıp kaydetme, Output hatası 0. 400 ms tanı, satır işareti, eşler, öneriler, katlı satırlarda düzenleme, girinti çizgisi, Ctrl+F değiştir, Ctrl+D ve Ctrl+/, başlık ipucu. docs/screenshots/stage25-{home,script,insert}.png CPU Vulkan llvmpipe 22.3.6: Foto 1’den daha yumuşak ufuk, Foto 2’den daha az servis görünür. TAMAMLANMADI: kesin üçgen yüzeyleri, çoklu girinti, katlı halde tam metin düzenleme, imza yardımı, belge bazlı nokta, Other sınıfları, RunContext. Elle giriş TEST EDİLMEDİ.

# Purna Engine Studio — Aşama 2 / yerel çalışma kaydı

**TAMAMLANMADI — SIRADAKİ: Aşama 2 doğrulaması.** Başlangıç `origin/main` = `1cef384`. Alt bölümler önceki teslimlerdir. Varsayım: son talimattaki “pushlamaya çalışma” öncelikli. Yerel commit'ler var, push veya workflow dispatch yapılmadı. İki uzak doğrulama yeşil olmadan Aşama 3'e geçilmedi. Aşama 3–7 bu oturumda uygulanmadı. Önceki Luau, Rapier ve şablon kodu Editör Play bağlantısı değildir.

## Yapılanlar

- `160414c`: purna_gfx cihaz başına tampon/doku yuvaları, WGSL ve pipeline önbelleği, desteklendiğinde timestamp özelliği. Windows DX12 → Vulkan sırası korundu.
- `d7aee66`: purna_renderer; Workspace alt ağaçlarından SoA, renk/malzeme, konum/dönüş/boyut, görünürlük, frustum testi. Küp, küre, silindir, wedge ve köşe, gömülü MeshPart. OBJ, GLB ve glTF 2.0 statik üçgenler (base64 ve yerel .bin, sahne düğümü dönüşümleri). Animasyon, skin, doku ve PBR içe aktarımı değil.
- Gerçek wgpu renk ve derinlik hedefi, yönlü ışık + ambient, tek 2048² gölge haritası, sabit pozlama, ACES yaklaşımı, sRGB, gradyan/bulut/güneş diski, dünya koordinatlı soluk grid. Görünür geometri CPU'da dönüştürülür. Ekran dışı gölge üreticileri elenebilir, saydamlık sıralaması ve instancing yok. Bunlar dört kademeli gölge veya performans teslimi değildir.
- `d17bbba`: egui dokusu ve panel boyutuna göre yenileme, View → FPS / GPU (varsayılan kapalı; timestamp gölge ve sahneyi kapsar, egui/present hariç), durum çubuğu, SpawnLocation ve Camera işaretleri, Assets → Import MeshPart. Kamera: sağ tuş + WASD/QE, Shift hızlı, orta tuş veya Alt + sol tuş orbit, tekerlek zoom. Editör kamerası .purna içindeki Camera nesnesinden bağımsızdır. Varsayım: görünüm başlangıcında orijindeki Camera işareti SpawnLocation ile çakışmaması için seçilene kadar gizlenir.
- `1f95845`: CI test komutu bütün workspace'i kapsar. build-exe.yml manuel veya v* etiketi gerektirir. Linux CI ve Windows exe bu commit'ler için TEST EDİLMEDİ.

## Görüntüler ve farklar

`a5efdbe`, Linux x86_64 Mesa 22.3.6 llvmpipe LLVM 15.0.6 **CPU Vulkan**, 1440×810, release, repo kökünden `target/release/purna_editor --screenshot docs/screenshots/stage2-home.png home`. Diğer kipler script, insert, stats. Windows pencere görüntüleri veya fiziksel GPU benchmarkı değildir.

- [Home](docs/screenshots/stage2-home.png): Foto 7'deki egui zemini kaldırıldı. Foto 1'e göre gerçek platform ve gölge var, gökyüzü mavi ve zemin gri. Açılış açısı, ufuk kenarı, grid, işaret ve gölge yoğunluğu farklı. İlk çekimdeki çift gama düzeltildi. Son debug ve release Home karşılaştırmasında 0 farklı piksel; bu referansla eşitlik değildir.
- [Script](docs/screenshots/stage2-script.png): Foto 2'deki gibi mevcut Avatar ve servis ağacı görünür; StarterCharacterScripts kapalı, font/renk/yoğunluk farklı, çoklu katlama ve tamamlama listesi eklenmedi.
- [Insert](docs/screenshots/stage2-insert.png): Foto 3'ten farklı olarak Other yalnızca Folder içeriyor; uzun Properties başlığı kesiliyor. Mevcut sınıf şeması değiştirilmedi.
- [Sayaç](docs/screenshots/stage2-stats.png): llvmpipe zaman damgası okundu. Fiziksel GPU, desteklenmeyen cihaz ve Windows etkileşimi TEST EDİLMEDİ.

## Yerel doğrulama

Rust 1.93.0, Linux x86_64, 2 vCPU / 1.9 GiB. `cargo fmt`, `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` başarılı. `cargo tree --locked --workspace` başarılı, Bevy eşleşmesi yok. Optimizasyonsuz geliştirme profiliyle 68 test geçti. Varsayılan `cargo test --workspace` da geçti: 68 başarılı, 0 hata (core 12, editor 14, gfx 0, physics 15, render 4, renderer 4, script 19).

İlk release derlemesi yeni bağımlılıktan önce başlamıştı ve base64 bulunamadı; güncel kilit dosyasıyla `CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=32 CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_BUILD_JOBS=1 cargo build --release -p purna_editor --locked` geçti. Varsayılan release optimizasyonu TEST EDİLMEDİ.

Açık: tam kaynak denetimi yapılmadı. Windows x86_64 açılış/DX12 ve Vulkan yedeği, DPI, dock sürükleme/resize, gerçek fare ve klavye, kayıt/iptal/kilitli dosya, .purna mesh içe aktarma ve yeniden açma, fiziksel GPU renk/süre doğrulaması gerekiyor. Windows exe üretilmedi.

---

# Purna Engine Studio — önceki yerel teslim / Aşama 1.5 (kısmi)

Temel: `origin/main` 6a64526. Bu bölüm güncel; aşağıdaki eski notlar tarihçedir. Uzak depoya gönderilmedi. `docs/legacy-editor` bu sürümde arşiv dizinidir, ayrı bir dal değildir.

## Aşama 1 — kayıt ve oturum

- `c16b941`: Aynı dizinde geçici dosya, `sync_all` ve `persist` ile `.purna` ve RON yerleşimini değiştirme. Çıkışta dock kaydı, açılışta geri yükleme; okunamazsa varsayılan yerleşim. Windows yolu `%LOCALAPPDATA%/Purna Engine Studio/dock-v1.ron`. Geçici script kimlikleri saklanmaz. Normal kapanış içindir, güç kaybı garantisi yoktur.
- Açmadan veya kapatmadan önce bekleyen değişiklikler için Save / Discard / Cancel. Başarısız okuma eski sahneyi korur. Ctrl+S çalışma dizinindeki `game.purna` dosyasına yazar; dosya seçici yoktur. Önceden var olan dosyayı otomatik açmaz, üzerine yazmadan önce yedek alın.
- Linux: fmt, Clippy, 54 test, ayarlanmış release geçti. Windows kapanışı ve dosya kilitleri ayrıca denenmeli.

## Aşama 1.5 — Foto 6'dan değişiklikler

- `cb306a9`: Purna logosu, ikonlu araç şeridi, sekmeler, altı menü, Local/World, açılıp kapatılabilen sayısal snap seçenekleri, durum çubuğu, panel geçişleri. Tek seçimle Group/Ungroup/Duplicate/Delete, Lock ve Anchor; Part şekilleri çekirdekteki enum sırasına eşlenir. Assets, çalışma dizinindeki marka/ikon dosyalarının yollarını listeler ve kopyalar.
- Explorer: sınıf ikonları, arama, satırdaki +, ebeveyne göre geçerli sınıfları filtreleyen Insert Object, kardeşler arasında benzersiz ekleme adları, ekleme sonrası ad düzenleme. Properties: şema alanları, arama, metin özniteliği ve etiket ekleme/silme. Permissions sadece kilit durumunu gösterir; tam yetki modeli yok. Elle ad değiştirmede benzersizlik garantisi yok.
- Output: geçen süre, bağlam ve tür filtreleri, arama, sarma, temizleme, ardışık aynı uyarıyı bastırma. Enter/Run gerçek Luau komutunu düzenleme modelinde yeni VM ile çalıştırır; oturumlar arası VM durumu yok. Güvenilmeyen komut çalıştırmayın. Server/Client filtreleri var, Play bağlantısı olmadığı için editörde henüz bu kaynaklardan mesaj gelmez.
- `e9ac58c`: dock içinde script belgeleri, kaynak düzenleme tanılarının gerçek satırlara hizalanması ve giriş testi. Arşivden uyarlanan renkler, satır numaraları, basit parantez eşleştirme, girinti, tek eşleşmeli Ctrl+Space ve tek blok katlama (katlıyken salt okunur). Ayrı tamamlama listesi yok. Avatar sekmesi var olan StarterPlayer kaynaklarına gider; bağımsız rig ayar formu yok. Starter kaynakları zaten 6a64526'da vardı.

## Görsel karşılaştırma

1440×810, Linux Mesa 22.3.6 llvmpipe **CPU Vulkan**; wgpu offscreen texture okuması. Gerçek Windows pencere görüntüsü veya fiziksel GPU testi değil. Çalışma dizini repo kökü olmalı. `--screenshot out.png` varsayılan olarak `home` kullanır. Diğer görünümler test için mevcut sahneden açılır.

- [Home](docs/screenshots/home.png) — `purna_editor --screenshot docs/screenshots/home.png home`. Foto 1'e göre ikonlu ribbon ve panel sırası geri geldi. Grid ve ufuk sadece egui arka planıdır; görünen gri alan gerçek Baseplate değildir. SpawnLocation, 3D parçalar, ışık ve gölge yok. Kamera sayıları DataModel konumu. Foto 5'teki pozlama hatası çözülmüş sayılmıyor.
- [Avatar](docs/screenshots/script.png) — `purna_editor --screenshot docs/screenshots/script.png script`. Foto 2 gibi belge sekmeleri tek satır; Avatar kaynağı gerçek modelden. Yazı tipi, renk ve yoğunluk birebir değil. İlk çekimlerdeki çift belge satırı, eksik ok karakterleri ve komut çubuğu hizası düzeltildi.
- [Insert Object](docs/screenshots/insert.png) — `purna_editor --screenshot docs/screenshots/insert.png insert`. Foto 3'e göre liste kısa: ServerScriptService altında üç script ve Folder var. Çekirdekte bulunmayan sınıflar uydurulmadı. Uzun Properties başlıkları dar panelde kesilebilir.

## Son doğrulama

- Rust 1.93.0 Linux x86_64: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo tree --locked` (Bevy eşleşmesi yok).
- `cargo test --workspace --config 'profile.dev.package."*".opt-level=0' --config profile.dev.opt-level=0`: 63 başarılı, 0 hata. core 12, physics 15, script 19, editor 14, render 3, gfx 0. egui RawInput ile filtreleyerek ekleme, ad düzenleme ve script değişikliği, tek tanı ve .purna roundtrip test edildi. Bunlar gerçek fare/klavye ile Windows QA değildir.
- `CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=32 CARGO_PROFILE_RELEASE_OPT_LEVEL=1 cargo build --release -j1 -p purna_editor` geçti. 1.9 GiB bellek nedeniyle varsayılan optimizasyon ayarları denenmedi. Performans ölçümü değildir.
- Windows x86_64 DX12 / Vulkan açılışı, DPI, gerçek dock sürükleme, oturum sonrası pencere düzeni, tüm menü ve kısayollar, görsel eşitlik ve normal Windows release **doğrulanmadı**. Kullanıcı Windows'ta test edecek. Push yok, Actions ve build-exe.yml tetiklenmedi, Windows exe üretilmedi.

## Devam noktası

1.5 henüz kapanmadı. Windows'ta Save/Discard/Cancel, kilitli dosya, yerleşim, DPI ve giriş testi yapın. Menü/panel taşması, tüm sınıfların ayrı ikonları, rig ve Permissions kapsamı ile tam mantık taraması açık. Play/Pause/Stop ve FPS/GPU devre dışı. Transform araçları ve snap sadece düzenleyici seçim durumudur, sahnede manipülasyon yapmaz.

2–7 uygulanmadı: bağımsız renderer, GPU önbellekleri, gerçek sahne, PBR, picking/gizmo, undo/redo, runtime, Play snapshot, Rapier ve istemci/sunucu Luau bağlantısı, oynanabilir karakter, tam API denetimi, ölçümler ve `purna build` eksik. Bu teslim bir oyun çalıştırıcısı değil.

---

## Önceki kayıt (6a64526; güncel durum değildir)

# Purna Engine Studio — Bevy’siz geçiş / Aşama 1 (tamamlanmadı)

Başlangıç: `f2ecf37`. Aşağıdaki eski checkpoint yalnızca önceki sürümü anlatır. Mevcut dalda `docs/legacy-editor` arşivdir; oradaki modüller derlenmez. Eski README ve Studio kılavuzunu bu dalın özellik listesi olarak kullanmayın.

## Aktif kod

- `purna_gfx`: winit 0.30, wgpu 24. Windows’ta önce DX12, başlatma başarısızsa Vulkan; yeniden boyutlandırma, kayıp yüzeyi yeniden yapılandırma ve sıfır boyutlu kareleri atlama.
- `purna_editor`: egui-winit + egui-wgpu + egui_dock; Window menüsü ve yerleşim sıfırlama, Explorer arama/seçim, Properties isim düzenleme, Output filtreleme/temizleme, Workspace’e Part/Model/Folder ekleme. File menüsü çalışma dizinindeki `game.purna` dosyasını kullanır. Kaydetme mevcut dosyanın üzerine yazar; yedekle çalışın. Viewport şimdilik düz renktir.
- `purna_render`: Bevy yerine glam ve yerel üçgen listesi, wedge/köşe normalleri. Mevcut OBJ ve GLB okuyucusu korunmuştur; tam glTF desteği veya çizim bağlantısı değildir.
- `purna_core`, `purna_physics`, `purna_script` kaynak farkı yok. Bu durum fizik ve Luau’nun yeni editöre bağlandığı anlamına gelmez.

## Açık sorunlar ve sınırlar

- Eski `main.rs` Bevy App ve eklentileriyle çalışıyordu. Eski sync, oyun, kamera, komut, ribbon, script editörü ve export yolları etkin değil. Yeni editörde Play, geri al/yinele, sahne render, gizmo, seçim kutuları, komut satırı ve script başlatma henüz yok. Yeni kayıt/açma akışında değişiklik uyarısı ve hata durumunda atomik yazma yok. Dock yerleşimi oturumlar arasında saklanmıyor.
- Foto 5 ile hedef farkları: yanmış beyaz zemin, gri gökyüzü ve parlama; Output sol kırpma ve yinelenen uyarı; Local/snap düzeni; Explorer ad tekrarı. Bunlar henüz görsel olarak doğrulanmadı. Tam mantık taraması yapılmadı.
- GPU havuzları, shader/pipeline önbellekleri, zaman damgası sorguları, `purna_renderer`, `purna_runtime`, oyun akışı ve `purna build` bekliyor. Aşama 2–7 başlatılmadı. Benchmark yok.
- Yerel Linux x86_64 Rust 1.93.0: `cargo fmt --check`, `cargo check -p purna_gfx -p purna_render`, `cargo clippy --workspace -- -D warnings` başarılı. `cargo tree | grep -i bevy` eşleşme yok.
- `cargo clippy --workspace --all-targets -- -D warnings` başarılı. `cargo test --workspace` (test ve bağımlılık optimizasyonları kapalı): core 12, physics 15, script 19, render 3, editor 3, gfx 0. Toplam 52 başarılı, 0 hata. Testler GPU/pencere yolu çalıştırmaz.
- `cargo build --release -p purna_editor` Linux x86_64 üzerinde 4m08s içinde başarılı (`CARGO_PROFILE_RELEASE_LTO=off`, `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`). Açılış denemesi winit tarafından DISPLAY/WAYLAND_DISPLAY/WAYLAND_SOCKET yokluğu nedeniyle exit 1 ile sonlandı. GPU başlatma noktasına ulaşılamadı.
- Windows x86_64 DX12/Vulkan açılışı, etkileşim, ekran görüntüsü ve görsel karşılaştırma yapılmadı. Bu ortamda ekran sunucusu ve Windows yok. Yeni `--screenshot` henüz uygulanmadı. Push yok; GitHub Actions ve `build-exe.yml` bu değişiklikler için çalıştırılmadı.

---

# Native Studio checkpoint

Based on `AntiPedro/Purna-Engine` at `83a6f1a`. See [Studio guide (TR)](docs/Studio.tr.md) for controls, Luau and player export. The roadmap lists aspirations, not guarantees.

- `purna_core`: scene tree, RON persistence, embedded MeshPart data, reversible arena-slot patches, six editable games. History stores up to 100 patches; transactions still clone a temporary model. Clipboard and Play use snapshots.
- `purna_editor`: Bevy/egui ribbon, embedded SVG icons, syntax-colored source workspace, command bar, Output, HUD, selection boxes and axis handles. Shift selection applies to transforms, not all editing commands. Scene mesh triangles count non-hidden geometry, not GPU draw calls. Opaque GPU output is shown only if supported. Entity names, transforms, tint, transparency and some material presets sync back. Creation and deletion remain model-owned.
- `purna_script`: bundled Luau via mlua, per-session VM, resource limits, basic Instance API and update callbacks. Not a complete Roblox API or an isolation boundary.
- `purna_physics`: persistent headless Rapier world, 120 Hz, kinematic player, contacts, queries and native joint/vehicle APIs.
- `purna_render`: hard-edged wedges and static OBJ/GLB geometry. ClockTime and Brightness control the directional light in Studio. Same-host player bundles use the Studio executable with a separate entry mode.

Remaining: exact draw-call telemetry, interactive GPU and desktop QA, complete command/lock coverage, terrain, animation, audio and textures, particles, richer GUI/input, networking, AI, inventory, vehicles, optimization and plugins. No screenshots or platform compatibility claims without native display testing.

## 83a6f1a sonrası yerel değişiklikler

- **Fizik:** `Attachment → Constraint` ile altı eklem türü, `Part/MeshPart → Vehicle` ile dört süspansiyon ışını sahnede saklanır. Tekil hedef adı gerekir. VehicleSeat, tekerlek görselleri ve otomatik sürücü yok. Sonlu olmayan değerler reddedilir; platformlar arası bit eşitliği garanti edilmez.
- **Luau:** `ModuleScript` ve oturum önbellekli `require`, `task` alt kümesi, `RunService.Heartbeat`, doğrusal `TweenService`, yerel `Players`, vektör sabitleri, `Color3.fromRGB` ve temel `CFrame` işlemleri. Fizik sinyalleri ile kare sinyalleri aynı özellikleri sunmaz. Ctrl+Space tek eşleşen API adını tamamlar. Tam Roblox uyumluluğu, tür çıkarımı ve hot reload yok.
- **Editör:** İçeriğe göre sekme genişliği, sahne yanında Script, Output satır sarma, açılabilir performans göstergesi, oyuncu canı, ok tuşlarıyla bakış ve seçili platformda Play Here. Sunucu/istemci ayrımı, takım ve çoklu test yok.
- **Render:** Dünya atmosferi, güneş diski, dört kademeli gölge ve bloom bileşenleri. SSAO, tam PBR/doku iş akışı, terrain ve kesin draw-call sayacı yok.
- **Örnekler:** Relay Run, Laser Dash ve Color Code; toplam altı oynanabilir şablon. Türkçe kılavuz güncellendi.
- **Kalan kapsam:** Ses, animasyon, parçacık, ağ, AI/navmesh, silah, envanter, checkpoint, diyalog, kapsamlı dokunmatik/gamepad kontrolleri, bağımsız runtime, çapraz paketleme, plugin API, ekran görüntüleri ve eksiksiz API referansı.

## Doğrulama

Linux: `cargo test -p purna_core -p purna_physics -p purna_script` — 11 çekirdek, 15 fizik, 12 Luau testi geçti. Bu sonuç editör, GPU veya Windows testi değildir. Windows EXE ve etkileşimli masaüstü doğrulaması yapılmadı. Push yapılmadı.

## Aşama 1 — Windows ve C++ Play

- Windows 11 Pro x64, i5-11400H, Rust stable GNU / MinGW-w64 GCC 15.2. MSVC için Windows SDK kitaplıkları eksikti. Yerel dev derlemesinde `CARGO_PROFILE_DEV_OPT_LEVEL=0` ve `CARGO_PROFILE_DEV_DEBUG=0` kullanıldı.
- `purna sdk` wasi-sdk 27.0'ı indirip doğruladı ve kurdu. Kayıtlı örnek 0 CLI'da 120 kare / 240 adım çalıştı. Editör testi kayıt sonrası derleme, Start, Update ve Stop'u denetliyor.
- Derleme, fmt, Clippy ve `PURNA_REQUIRE_WASI=1` ile 186 test geçti. Dört benchmark atlandı. Altı örnek kazanıldı. Etkileşimli pencere elle denenmedi. C++ Script ekle, kaydet, yeniden aç, Play'de mavi CppPart hareketini ve Stop'ta kaybolduğunu kontrol et.
- Sıradaki aşama 2. `docs/LUAU.md` sırasını izle.

## Aşama 2 — Yalnız C++20

- Luau ve mlua kaldırıldı. Rust sahne API’si, sinyaller, servisler ve oyuncu denetleyicisi doğrudan Wasm ile çalışıyor. Avatar ve Animate düzenlenebilir C++ kaynakları. ModuleScript, proje yoluyla eklenen bir C++ başlığıdır. Eski kaynaklar otomatik çevrilmez, geçiş için `docs/LUAU.md` dosyasına bakın.
- Windows 11 x64 GNU, wasi-sdk 27.0 ve `PURNA_REQUIRE_WASI=1` ile derleme, fmt, Clippy ve 188 test geçti. Dört benchmark atlandı. Altı oyun testi geçti. CLI örnek 0, 240 adım çalıştı. Çevrimdışı parity 92/3462 bağlama, 92/92 C++ test çağrısı buldu. Bu sayı tam uyumluluk ölçümü değildir.
- Elle denenmedi. Avatar → Animate kaynağında salınımı değiştirip kaydedin, yeniden açıp Play’de WASD, Space, kamera ve Stop’u deneyin. MSVC ve canlı AI sağlayıcısı sınanmadı.
- Sıradaki aşama 3. `docs/CLASSES.md` sırasındaki ilk 10 boş sınıfla devam edin. Bu dal 1. aşamanın commit’ini de içerir.

## Aşama 3 — parti 8 (6 class)

- Yapılan: SurfaceLight, BloomEffect, ColorCorrectionEffect, BlurEffect, SunRaysEffect, AnimationController. Properties, C++ erişimi, render/Play davranışı ve testler yazıldı.
- **Derlenmedi, test edilmedi, `cargo fmt` çalıştırılmadı** (ortamda Rust yok). `post.wgsl` GPU'da denenmedi.
- Kalan boş class'lar: Sky, Clouds, DepthOfFieldEffect, HumanoidDescription, SurfaceAppearance, Teams, SoundService, Terrain.
- GUI class'larına (TextBox, ImageButton, ScrollingFrame, UI*, BillboardGui, SurfaceGui) dokunulmadı: yerel `feat/gui-batch` işi GitHub'da yok.
- Aşama 4 başlamadı.

---

# feat/gui-batch oturumu (derlenmedi, test edilmedi)

Not: `feat/gui-batch` remote'ta yoktu; dal `main`'den açıldı. Başka bir makinede commit edilmemiş
GUI değişikliği varsa burada **yok**; o kopyayı silmeden önce bu dalla karşılaştırın.

## 1. GUI entegrasyonu

- Yapıldı: `Value::UDim2`, GUI property tabloları, `purna_core::gui` layout'u (liste, ızgara, dolgu,
  ölçek, en-boy, kırpma, kaydırma), editörde ScreenGui/BillboardGui/SurfaceGui çizimi, Play'de
  tıklama/hover/TextBox/kaydırma sinyalleri, C++ `UDim2`/`UDim`/`Vector2`, `AbsoluteSize`,
  `TextBox:CaptureFocus/ReleaseFocus/IsFocused`.
- Kalan: dışa aktarılan oyuncu (`purna` CLI) GUI çizmiyor. ScreenGui `IgnoreGuiInset`/`ResetOnSpawn`
  etkisiz. `Image` yalnızca proje içi göreli PNG yolu okur. `Font`, `ScaleType` Slice/Tile/Fit/Crop yok.
- **Derlenmedi, test edilmedi.**

## 3a. GUI class partisi (10 class)

- Yapıldı: TextBox, ImageButton, ScrollingFrame, UIListLayout, UIGridLayout, UICorner, UIStroke,
  UIPadding, UIScale, UIAspectRatioConstraint `partial` oldu (Insert, Properties, kayıt, Play, C++, test).
- `schema.rs` testindeki "placeholder örneği" TextBox yerine VideoFrame yapıldı (TextBox artık gerçek).
- Kalan: UIGradient, BillboardGui, SurfaceGui (sonraki commit).
- **Derlenmedi, test edilmedi.**

## 3b. GUI class partisi (3 class)

- Yapıldı: UIGradient, BillboardGui, SurfaceGui `partial` oldu. GUI class listesi tamam.
- Kalan: Sky, Clouds, DepthOfFieldEffect, HumanoidDescription, SurfaceAppearance, Teams,
  SoundService, Terrain; ardından glTF/OBJ işleri.
- **Derlenmedi, test edilmedi.**

## 3c. Class partisi (8 class + Team)

- Yapıldı: Sky, Clouds, DepthOfFieldEffect (derinlik okuyan post geçişi), HumanoidDescription,
  SurfaceAppearance, Teams, Team, SoundService. C++ ve renderer testleri eklendi.
- `parity` sahiplik testindeki `Team.GetPlayers` olumsuz örneği `VideoFrame.Play` yapıldı
  (`Team.GetPlayers` artık gerçekten bağlı).
- Sınırlar: gök kutusu resimleri ve ses çıkışı yok; SurfaceAppearance çizimi doku işinde bağlanacak.
- Kalan: Terrain; ardından glTF/OBJ işleri.
- **Derlenmedi, test edilmedi.**

## 3d. Terrain

- Yapıldı: voxel Terrain (kayıt, undo, renderer, fizik, C++ Fill*/Clear/ReadVoxel, ribbon düğmeleri,
  core ve C++ testleri). Class listesi tamamlandı.
- Sınırlar: yumuşak yüzey, su, fırça aracı ve heightmap yok.
- Kalan: glTF/GLB/OBJ doku, materyal, iskelet animasyonu, projeyle kayıt.
- **Derlenmedi, test edilmedi.**

## 4a. Model dokuları

- Yapıldı: glTF/GLB base color dokusu (bufferView, data URL, yerel PNG/JPEG), OBJ `vt` + `map_Kd`,
  `MeshAsset` (MeshPart üzerinde), renderer'da UV ve doku dizisi (512x512, en çok 64), JPEG desteği,
  `SurfaceAppearance.ColorMap`. `Cargo.lock` elle güncellendi (purna_render -> purna_core, zune).
- Sınırlar: normal/metalik/pürüz haritaları yok; doku projeye henüz kaydedilmiyor (4d).
- **Derlenmedi, test edilmedi.**

## 4b. Model materyalleri

- Yapıldı: glTF base color / metalik / pürüz çarpanları ve alpha modu, OBJ `Kd`, `d`/`Tr`, `Pm`, `Pr`;
  primitive başına bölüm, renderer'da vertex üzerinden çizim.
- Sınırlar: emissive, vertex color, normal haritası yok; yarı saydam bölümler derinliğe göre sıralanmaz.
- **Derlenmedi, test edilmedi.**

## 4c. İskelet animasyonu

- Yapıldı: çoklu primitive skin ve node animasyonu içe aktarımı, tüm klipler, CPU skinning,
  `AnimationClip/Time/Playing`, AnimationTrack bağlantısı, editörde tek "Import MeshPart" düğmesi.
  Eski GPU preview düğmesi kaldırıldı (renderer GPU skin API'si ve testi duruyor).
- Sınırlar: track'ler harmanlanmaz (en yüksek öncelik kazanır), morph target yok, çarpışma rest pose.
  Rig'li modelin projeye kaydı 4d'de.
- **Derlenmedi, test edilmedi.**

## 4d. Modelin projeyle kaydedilmesi

- Yapıldı: `MeshAsset` (UV, materyal, gömülü doku, rig ve klipler) `.purna` içine nesne başına
  kompakt RON metni olarak yazılıyor; dokular base64. 4a'daki `Arc` serde derleme hatası giderildi.
  Roundtrip ve base64 testleri eklendi.
- Sınırlar: aynı modelin kopyaları veriyi tekrar saklar; `SurfaceAppearance.ColorMap` dosya yolu olarak
  kalır (gömülmez).
- **Derlenmedi, test edilmedi.**

## Oturum sonu devir notu

- İstenen dört adım yazıldı ve `feat/gui-batch` dalına push edildi. **Hiçbiri derlenmedi, test edilmedi.**
  AGENTS.md'deki fmt/clippy/test kontrolleri istek üzerine atlandı; ilk iş bunları çalıştırmak:
  `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
  İlk derlemede `Cargo.lock` güncellenebilir (elle düzenlendi), bu yüzden `--locked` kullanmayın.
- Yalnızca statik inceleme yapıldı; derleme ve WGSL hataları çıkabilir.
- Açık kalanlar: dışa aktarılan oyuncu GUI çizmiyor; C++ ve WGSL değişiklikleri hiç çalıştırılmadı;
  üstteki bölümlerde yazılı sınırlar.

# feat/playable oturumu

## 1. CI ve dışa aktarılan oyuncuda GUI

- main kırmızıydı: fmt ve clippy. `cargo fmt` uygulandı; CI artık hata satırlarını job loguna basıyor.
- Yeni `purna_hud` crate'i: GUI çizimi, isabet testi ve fare sinyalleri editör ile oyuncu arasında ortak.
- Oyuncu artık ScreenGui/BillboardGui/SurfaceGui çiziyor; tıklama, TextBox, kaydırma, ClickDetector,
  E/F/R/1-9/Backspace/MouseButton1 tuşları ve oyun klasörüne göreli `Image` yolları çalışıyor.

## 2. Windows

- DX12'de wgpu 24 indirect çizimlerde `first_instance` değerini `instance_index`'e eklemiyor; GPU ile
  elenen opak parçalar çizilmiyordu (Windows CI'da 5 renderer testi). DX12'de eleme artık CPU'da.

## 3. Coin Run

- `examples/coin_run/`: yalnızca C++; `purna` artık `*.server.cpp` / `*.client.cpp` klasörünü
  çalıştırıyor ve paketliyor. Akış testi: `crates/purna_hud/tests/coin_run.rs` (kazanma, kaybetme,
  gerçek tıklamayla yeniden başlatma).

## 4. Ölçüm ve optimizasyon (GitHub `bench` işi, ubuntu, lavapipe, release)

- `ReadVoxel`, 25k voxel: her çağrı 1,78 ms (metin her seferinde yeniden çözülüyordu) -> önbellek.
- Değiştirilmedi: script adımı 10k parça 0,075 ms; çizim CPU 10k parça 3,5-9,5 ms; fizik 10k düşen
  parça 18,5 ms (Rapier).

## 5. Sınırlar

- Ses çıkışı: oyuncu `Sound` nesnelerini çalıyor (WAV/OGG, ses, hız, döngü, duraklatma). Stüdyo Play
  hâlâ sessiz; `SoundGroup` ses düzeyi ve 3B konumlama yok. Gerçek ses aygıtında dinlenmedi.

- Studio UX 1 — File > Export Game kayıtlı projeyi yanındaki purna ile paketler. Eski çıktının üzerine yazmaz. Yerel derleme ve test yapılmadı, CI bekleniyor.

- Studio UX 2 — Yeni şablonda geri alma artık kaydedilmemiş durumu koruyor. Silinen çocukların sinyal ve odak kayıtları temizleniyor. İki regresyon testi eklendi, yerelde çalıştırılmadı.

- Studio UX 3 — Çoklu seçimde ortak özellikler tek işlemde değişir. Output bağlantıları benzersiz C++ adıyla satıra gider. İki test eklendi. PR #17 üzerinde CI bekleniyor.

- Studio UX 4 — Üç şablon, Coin Run WAV kayıtları ve Play ses çıkışı bağlandı. C++ hata durumunda Play durur. Yeni testler CI için eklendi. Ses aygıtında dinlenmedi.

- Studio UX 5 — docs/ilk-oyunun.md yeni sahneden bağımsız oyuna kadar C++ hedef örneğini anlatıyor. Elle renk değişimi, Stop, yeniden açma, paket ve Coin Run sesini kontrol edin.

- PR #17 — Ubuntu CI içinde Clippy şablon testindeki indeks döngüsünü reddetti. Aynı üç şablon ve kayıt karşılaştırması korunarak düzeltildi.

- UI → Constraints ile boyut ve yazı sınırlarını deneyin. Team grubu ve tam ad araması düzeltildi. purna parity sınıf sayıları verir. Yerelde test veya derleme yapılmadı. CI ve elle ekran boyutu kontrolü bekleniyor.

- Model → Gameplay ile sürüş ve dört efekt, Properties ile klip seçimi ve ters oynatma eklendi. Dört BodyMover kısmi. Efektler duvar arkasından görünebilir. Yerel derleme ve test yapılmadı, CI ve elle Play kontrolü bekleniyor.

- PR #20 — İlk Ubuntu turunda Clippy çizgi kalınlığı türünü reddetti. Düzeltildi. Seçili efektin canlı önizlemesi ve opak yüzey kontrolü eklendi. Parçacık merkezleri denetleniyor, büyük görsellerin kenarları taşabilir. Düz zemin kalkışı için fizik testi eklendi.

- Ubuntu CI sürüş, parçacık önizlemesi ve animasyon kontrollerini geçti. 11. grup 10 kısmi sınıfa çıktı. Yeni altı sınıfın CI doğrulaması bekleniyor. Highlight sınır kutusu çizer. Explosion eklem kırmaz.

- PR #20 Windows editör testi STATUS_ACCESS_VIOLATION ile sonlandı. Ses aygıtı sessiz projelerde artık açılmıyor. Kök neden doğrulanmadı. CI loguna önceki testler eklendi.

- Home → Part açılır menüsünden Mirror ekleyin. Reflectance, ReflectionRoughness ve Lighting.EnvironmentSpecularScale kaydolur. En yakın 32 opak nesne kutu veya küreyle temsil edilir. Dar panel düzeni ve C++/GPU testleri eklendi. Yerel derleme yapılmadı.
 - Studio: Mat, Saten, Parlak ve Ayna yüzey ayarları çoklu seçim ve tek geri alma desteğiyle eklendi. Yerel test çalıştırılmadı.

- 11 işaret sınıfı parçaya bağlı olarak kısmi destek aldı. Geometri ve C++ kayıt testleri, Studio.tr.md örneği eklendi. Önceki ayna revizyonu Ubuntu CI geçti. Son revizyon CI bekliyor.

- Yansıma ayarları Türkçeleştirildi. Son revizyonda yerel derleme veya test yok. CI için PR #22.

- Yansımalar gökyüzü, yerel ışık, neon ve silindir kesişimi kullanıyor. 32 nesne ve tek yansıma sınırı sürüyor. Yerel derleme yok.

## Yansımalarda güneş gölgesi

- Aynada görünen yüzeyler artık güneş gölgesi alıyor; güneş gölgesi kenarları 3x3 örneklemeyle yumuşatıldı.
- Yerelde derlenmedi; doğrulama CI'da. Ekranda gözle kontrol edilmedi.

- Parça bazında GravityScale ve doğrusal/açısal sönümleme, fizik ve C++ kayıt testleri eklendi. Doğrulama CI üzerinde.

- 19 ses efekti sınıfı kısmi destek aldı. Sound ve SoundGroup altında çalışır. 32 efekt sınırı, Wire ve ses sonu kuyruğu eksikleri Studio.tr.md içinde. C++ ve sinyal testleri CI için eklendi.

- IntConstrainedValue ve DoubleConstrainedValue alt ve üst sınırları uygular. C++ kayıt ve yükleme testi eklendi. Sınıflar kısmi destekli.

- Lighting.ReflectionSamples ile 1–9 örnekli yansıma. Varsayılan 1. Pürüzlülük 0.05 üstünde çalışır. Görsel ve performans ölçümü yapılmadı.

- 4 sabit bağlantı ve 3 eksen/bağlantı kısıtı kısmi destek aldı. Glue kırılma kuvveti yok. C++ ve fizik testleri CI bekliyor.

- BlockMesh, CylinderMesh ve SpecialMesh görsel ölçek, konum ve renk alır. Fizik şekli korunur. Yalnızca ilk etkin görsel mesh kullanılır.

- 12 kısmi animasyon sınıfı eklendi. Parça hareketi, renk, saydamlık, yansıma, işaretler ve ters oynatma. Studio.tr.md örnekleri ve C++ kayıt testi eklendi. Yerelde derlenmedi.

- Ubuntu CI yeni eklem kapatma testini yakaladı. Oluşturma ve güncelleme aynı sınıf kontrollerini kullanıyor. Test korundu.

- Windows ana iş parçacığında boş sahne ve Baseplate için Play, Pause, devam, Stop ve geri yükleme denetimi eklendi. Paketleme öncesi GitHub Actions çalıştırır.

- Windows çökme dökümünde ana iş parçacığının yığını tükenmiş. Wasmi portable-dispatch Windows için açıldı. Yerel derleme yapılmadı.

- CI 51951401106 eski Windows paketinde Empty Play 1 sırasında stack overflow üretti. Kapalı betikler ve Run modunda istemci betikleri ön derlemeden çıkarıldı. Paketleme kapsamı korundu.

- Properties içinde KeyframeSequence poz kaydetme ve uygulama, CurveAnimation poz uygulama. Play ile ortak örnekleme kullanılır.

- F11 ile Play tam ekran, Esc ile dönüş. SpotLight ve PointLight simgeleri, Frame sürükleme, çoklu taşıma ve toplu komutlar, Properties bileşen düzenlemesi eklendi. Yerel test çalıştırılmadı.

- Ortak merkez etrafında döndürme, Parent bağlantısı, tip filtreli nesne seçimi, sınıf bazında varsayılana dönme ve grup testleri eklendi. Yerel derleme yok.

- F11 ve Esc geçişi kare sunumundan sonraya taşındı. egui yüzey boyutunu kullanıyor. Windows paketine isteğe bağlı gerçek pencere testi eklendi. Yerel derleme yok.

- Düzenlemeler 30 saniyede bir ve Play öncesi ayrı kurtarma dosyasına yazılır. Dosya menüsünden geri alınır. Rust panic için last-panic.txt oluşturulur.

- C++ tamamlama sınıfları ve özellikleri sabit kısa liste yerine etkin şemadan alır. Yeni test CI bekliyor.

- Model menüsünde yükseltme, kazma ve boyama. FillBall için dördüncü parametre true yalnız dolu hücreleri boyar. Vehicle süspansiyon ve tutuş ayarları canlı güncellenir.

- Workspace NetworkSettings ve UnreliableRemoteEvent için yerel iki VM arasında gecikme/kayıp simülasyonu, Lighting ColorGradingEffect ile ton eşleme ve pozlama. İnternet sunucusu yok.

- Paket yokken ağ ayarı taraması atlanıyor. Bekleyen paketler teslim edilmeye devam ediyor. Süre ölçülmedi.

- Motion Run, dört yeni geçiş, tek geçişli anahtar seçimi ve Türkçe Studio rehberi eklendi. Şablonun kaydı ve Play konumu CI testlerinde. Yerelde derleme ve test yapılmadı.

## feat/eksikler — Aşama 1: ragdoll ve karakter

- Yapıldı: Hinge/BallSocket açı sınırları, `CollideConnected`; `Humanoid.Ragdoll` / `RagdollOnDeath`
  (standart rig, kendi uzuvlarıyla çarpışmaz); `StepHeight`, `MaxSlopeAngle`; hareketli platformla taşınma.
  Testler `purna_physics/src/tests.rs` ve `cpp_tests.rs`; örnek `examples/cpp/ragdoll.cpp`.
- Kalan: eklem açıları yalnız parça dönüşlerine göre (Attachment yönelimi yok); eski kayıtlı
  projelerin Animate betiği `Ragdoll` denetimi içermez.
- Doğrulanmadı: yerelde derleme/test yok (CI); ekranda gözle ragdoll ve merdiven denenmedi.

## feat/eksikler — Aşama 2: araç

- Yapıldı: `Vehicle.MotorPower` açıkken gaz, fren, el freni, yumuşak direksiyon, hız sınırı,
  devrilme direnci; VehicleSeat girişi. Örnek `examples/cpp/car.cpp`, fizik ve C++ testleri.
- Kalan: görünür tekerlek modeli/dönüşü yok, vites yok.
- Doğrulanmadı: sürüş hissi elle denenmedi; yalnız CI.

## feat/eksikler — Aşama 3: animasyon ve IK

- Yapıldı: iz ağırlığı/fade ve öncelik katmanları poza uygulanıyor (`AnimationLayers`);
  glTF zincirleri için iki kemikli IK (`purna::SetIK`); parça karakterde eğimde ayak yerleşimi.
- Kalan: kutup (pole) hedefi yok; GPU skinning yolu (editör önizlemesi) karışım/IK uygulamaz;
  eski içe aktarılan rig'lerde kemik adı yok.
- Doğrulanmadı: skinned modelde yürü-koş geçişi ve eğimde ayaklar gözle bakılmadı.

## feat/eksikler — Aşama 4: navigasyon

- Yapıldı: `PathfindingService` FindPath (ankrajlı parça + Terrain, A*), CanSee, MakeNoise/Hear;
  C++ `FindPath`, `CanSee`, `MoveAlong`; örnek `examples/cpp/chaser.cpp`.
- Kalan: pişirilmiş navmesh yok (her aramada örneklenir), zıplama bağlantısı yok, NPC
  Humanoid:MoveTo yok, yol yumuşatma yalnız doğrusal nokta atma.
- Doğrulanmadı: büyük haritada süre ölçülmedi; Terrain üzerinde test yok.

## feat/eksikler — Aşama 5: parçacıklar

- Yapıldı: ömür eğrileri (boyut, saydamlık, renk), `LightEmission` ile eklemeli karışım,
  ateş/duman/kıvılcım/toplama örneği (`examples/cpp/particles.cpp`).
- Kalan: parçacıklar hâlâ egui üzerinde çizilir (derinlik yalnız merkez testi), eğri editörü yok.
- Doğrulanmadı: görünüm gözle kontrol edilmedi.

## feat/eksikler — Aşama 6: UI tasarım editörü

- Yapıldı: GUI seçiliyken görünüm üzerinde panel: ekleme, 8 tutamaçla boyutlandırma, snap ve
  kılavuz çizgileri, hizalama, anchor, Scale/Offset dönüşümü, çözünürlük önizlemesi, undo/redo.
- Kalan: UIPadding içindeki Scale dönüşümü dolguyu hesaba katmaz; döndürme ve çoklu boyutlandırma yok.
- Doğrulanmadı: fareyle sürükleme/panel elle denenmedi (yalnız matematik ve model testleri).

## feat/eksikler-2 — CI onarımı

- main (8345778) kırmızıydı: 2 clippy hatası ve 4 test. Nedenler: eğri özellikleri `ParticleEmitter`
  yerine `Fire` listesindeydi; `ragdoll.cpp` Attachment'ı metinle veriyordu; testte `purna::Vector3`
  yoktu; yeni `Animate`, düzenlenmiş 3 parametreli `Avatar.Pose`'u derlenemez yapıyordu (gerçek uyumluluk
  hatası, artık iki imza da çalışır).

## feat/eksikler-2 — Aşama 1: kalanlar

- `Attachment.Rotation` menteşe, küre, kayar, silindir ve düzlem eklemlerinin eksenini döndürür.
- `Vehicle.ShowWheels`: Play'de Workspace'e lastik + jant çubuğu parçaları eklenir; döner ve kıvrılır.
- Editörde animasyon karışımı ve IK önizlemesi (CPU poz yolu); Play başlarken temizlenir.
  GPU `Renderer::animate` yolunu yalnız testler kullanır, değiştirilmedi.
- Parçacıklar renderer'da derinlik testiyle çizilir (opak ve gökyüzünden sonra, camdan önce); sis
  uygulanmaz, 16 doku katmanı (128x128) sınırı vardır.
- `Humanoid:MoveTo` (`purna::MoveTo`), `AutoJump`, `FindJumpPath`; boşluk atlama yok.
- UI editöründe Shift+sürükle kutu seçimi ve seçimin birlikte boyutlandırılması.
- Doğrulama yalnız CI; hiçbiri ekranda elle denenmedi.

## feat/eksikler-2 — grafik ayarları (PR #29, main'de)

- Yapıldı: Lighting `ShadowQuality` (Off/Low/High), `AmbientOcclusion`, `FogEnabled`,
  `ReflectionsEnabled`, `IndirectLighting`; C++ `purna::SetGraphics`; örnek
  `examples/cpp/graphics.cpp`; GPU testi ve `frame_cost_of_graphics_options` ölçümü.
- Kalan: editörde ayrı kalite ön ayarı yok (yalnız Lighting özellikleri); AO ve dolaylı ışık
  ekran uzayı/yaklaşık çözümlerdir.
- Doğrulanmadı: donanım GPU'da süre ve görünüm; ölçümler yazılım Vulkan'da.

## feat/eksikler-2 — multiplayer (PR #29, main'de)

- Yapıldı: TCP üzerinde yetkili sunucu (`purna serve`), başsız istemci (`purna join`), girdi
  tahmini ve uzlaştırma, ara değerleme, RemoteEvent doğrulama ve hız sınırı. C++ örnekleri
  `multiplayer_server.cpp` / `multiplayer_client.cpp`; iki süreçli test `purna/tests/multiplayer.rs`.
- Kalan: pencereli istemci ve editörden sunucu/istemci başlatma yok; şifreleme ve giriş yok;
  Terrain, mesh verisi, araç, tool ve fizik sürülen karakterler kopyalanmaz; her tick tüm
  Workspace taranır (büyük dünyada pahalı).
- Doğrulanmadı: gerçek ağ (gecikme/kayıp), iki ayrı makine, 32 istemci yükü.

## perf/big-world — performans ve büyük dünya

- Yapıldı: küre/silindir LOD (`Lighting.LevelOfDetail`); `Workspace.StreamingEnabled` /
  `StreamingTargetRadius` (uzak parçalar çizilmez, uzak serbest gövdeler dondurulur); C++
  `purna::SetStreaming`, `Graphics::levelOfDetail`, örnek `examples/cpp/big_world.cpp`; 6000 sınırı
  artık yalnız serbest parçalara (önce 6000'den sonraki sabit parçaların çarpışması yoktu); uzak
  hedeflerde büyük A* bütçesi; CI `bench` işine SDK, navigasyon, köprü ve büyük dünya ölçümleri.
  Rakamlar `docs/PERFORMANCE.md`.
- CI onarımı: main'deki `jump_paths_cross_a_ledge...` testi Linux/Windows/macOS'ta kırmızıydı;
  neden sahnedeki varsayılan SpawnLocation/Baseplate idi (motor hatası değil).
- Editör akışı: Farklı Kaydet artık var olan projeyi onaysız ezmiyor ve resim/sesleri yeni klasöre
  kopyalıyor; `purna build` için uçtan uca test.
- Kalan: blok parçalar ve içe aktarılan mesh'ler için LOD yok; streaming bellek boşaltmaz, sunucuda
  uygulanmaz; donmuş parçalar temas/raycast vermez; renderer senkronu (10k hareketli ~5 ms) ve
  fizik (10k düşen ~17 ms) açık; pişirilmiş navmesh yok; multiplayer kopyalama her tick tüm
  Workspace'i tarar.
- Doğrulanmadı: hiçbiri ekranda elle denenmedi; LOD geçişi ve streaming sınırı gözle bakılmadı;
  donanım GPU'da ölçüm yok.

- UI düzenleyici Scale/Offset, hizalama ve snap için Play ile aynı iç alanı kullanır. UIPadding ve kaydırılmış ScrollingFrame için dönüşüm testi eklendi. Yerelde test yapılmadı. Elle kontrol için kaydırılmış panelde düğmeyi Scale ve Offset arasında dönüştür.

- IndirectLighting yakındaki yüzeylerden renk alıyor. Metal yansıması albedo ile renkleniyor. Yaklaşık tek ışın, 32 nesne ve 32 stud sınırı var. GPU testi eklendi.

- Yoğun statik MeshPart için iki uzaklık seviyesi, bölge dışındaki çizim kopyalarının bırakılması ve Play geçişinde sahne önbelleği yenilemesi. Proje verisi RAM’de kalır, rig ve çarpışma ağı korunur. Performans ölçülmedi.

- Properties üzerinden ParticleEmitter boyut, saydamlık ve renk grafikleri, KeyframeSequence kare taşıma ve kopyalama. Eğri örneklemesi ve kare çakışma testi eklendi. Fareyle denenmedi.

- Donmuş gövde Anchored olunca çarpışma geri gelir. AutoJump iniş zemini kontrolü, FindJumpPath kısa boşluk geçişi, A* eski kuyruk girdilerini atlama ve fizik alt adımlarında gereksiz işlemleri azaltma eklendi. Testler CI üzerinde, yerelde ölçüm yok.

- Eğri paneli artık Properties ile kayıyor, aramada gizleniyor ve ilk/son nokta dışındaki sabit değerleri gösteriyor. Kilitli sekans düzenlenmez.

- 36c4837 Linux testleri geçti. Clippy type_complexity için çizim önbelleğinin anahtar ve kayıt türleri adlandırıldı.

- Özellikler panelinde Türkçe arama, değiştirilmiş ve oturumda sabitlenmiş alanlar, tür seçilebilen nitelikler, C++ editörüne geçiş ve Lighting kalite ayarları. Yerelde derleme/test yok.

- Assets proje klasöründeki medya ve modelleri listeler. C++ araması ilk 100 eşleşmeye gider. ServerStorage/StudioTemplates içindeki şablonlar bağımsız kopya olarak eklenir, canlı bağlantı yok.

- Sound için Part ve Attachment konumuna göre dört uzaklık eğrisi. Depodaki şablon sesleri çalmaz. Donanım hoparlöründe dinlenmedi.

- FPS/GPU panelinde fizik ve kalan simülasyon süreleri ayrı gösteriliyor. Duraklatma testi eklendi.

- Camera altında KeyframeSequence ile bakış ve konum kaydı, FieldOfView için NumberPose ve ScriptControlled eklendi. Editör ve Play testleri CI üzerinde.

- File → Export folder ayrı klasör ve proje kökünden açık adla başvurulan ses ve görüntüleri paketler. Dinamik adlar ve alt klasörler kapsam dışı. Türkçe kullanım notları docs/Studio.tr.md içinde.

- Patrol Lab yeni proje şablonu. C++ FindPath ve MoveTo ile hareket, kaydet/aç ve gidiş-dönüş Play testleri. Derleme yalnız CI'da.

- Vektör ve renk başlangıç değerleri virgülle girilebilir. C++ arama sonucu sorgu veya model değişince yenileniyor.

- Eski Camera ekleme menüsü testi korundu. Properties → Kamera animasyonu mevcut sekansı açar, yoksa oluşturur.

- Insert Object boyutu ekran sınırına göre sabitlenir. Windows Studio menüsü özel başlık çubuğunda. Pencere işlemleri sunumdan sonra yapılır. Oyun penceresi değişmedi.

- Başlık çizgisi f32 olarak belirtildi. Doğrulama CI'da.

- Properties ile gömülü görsel ve MeshPart modeli atanır. Yüz başına üst doku çizilir. Testler CI'da.

- purna pack ile PurnaGame.purnapkg üretimi ve üç masaüstü oynatıcı için Actions eklendi.

- Platformlar menüsünde üç masaüstü hedefi, 12 önizleme ve sanal WASD/Space. Mobil yerel paket henüz yok.

- 1–5 seçim ve dönüşüm araçları. Grup boyutlandırma, tam tur ve dar Properties iyileştirildi. CI doğrulaması bekleniyor.

- Insert Object yüksekliği her karede sabitlenir. 24 karelik arama testi ve docs/Studio.tr.md eklendi.

- Water class, basic swimming and typed texture paths (branch feat/water-class). Physics and core tests passed; renderer has one test failing that also fails without this change. Editor, runtime and script tests and clippy not run; not seen on screen.

- FFT ocean from AntiPedro/water (sim.rs, fft.wgsl, mip.wgsl, adapted water.wgsl) draws Water volumes. Rendered on software Vulkan only. No ripples, refraction or underwater pass; swimming and buoyancy use the flat surface.

- Water now refracts the opaque scene with the original's absorption constants (second pass after opaque). Seen on software Vulkan only. Still missing vs AntiPedro/water: ripples, underwater pass, foam texture, sky/clouds, capillary noise, sun glitter roughness; physics still uses the flat surface.

- Water: AntiPedro/Water yüzey, köpük ve ripple kodu uyarlandı. Sabit fizik adımında darbe, yayılma, sürüklenme ve kaldırma hesabı. FFT hızı ilk Water'dan ortak, en fazla dört görünür hacim. Doğrulama CI'da.

- Properties: Water hazır ayarları ve tam dosya yolu ile doku gömme. PNG/JPG yolu ve kaydetme testi eklendi.

- Vulkan CI: kırılma için sahne rengi okuması geri eklendi. LOD ve streaming artık world ölçeğini kullanıyor.

- Water sınıfı C++ oluşturma için native listesine eklendi. Vulkan kontrolleri seri ve ayrıntılı, tüm çalışma alanı testleri korunuyor.

- Windows olay kaydında Studio AppHang 1002 görüldü. Water eklerken normal sahne shader’ıyla önizleme, Play ve isteğe bağlı ayrıntılı görünüm için arka planda FFT. Vulkan geçiş testi eklendi. Kullanıcının GPU’sunda süre ölçülmedi.

- Ekran görüntüsündeki yüzen ince su yüzeyi için yan/alt yüzeyler, küçük su hacminde sakin dalga ve SpawnLocation dışına yerleştirme. Eski sahneler Properties içinden taşınabilir. Su hazırlığı timer ödüncünden önce yapılır.

- Water: ana dalga katsayıları renderer ve Rapier için ortak. Düz sabit zeminde sınırlı dikdörtgen yayılım, duvar sınırı ve hacim testi. Eğime akış yok. FFT ince detayı görsel.

- Tekil Vulkan ve fizik kontrolleri geçti. Paralel renderer testlerindeki SIGSEGV için GPU test cihazı ömürleri seri hale getirildi. Testler ve doğrulamalar korunuyor.

- Windows su beklemesi: Vulkan önceliği (PURNA_BACKEND=dx12 ile DX12 önceliği), sadeleştirilmiş FFT ve işlem içi spektrum/köpük önbelleği. Editörde ayrıntı açık, kapalıysa Play sonrası eski uyarı görünmez. Windows CI su geçişini de denetliyor.

- Properties su/transform önceliği, birimler ve aralıklar. Bekleme sırasında 24×24 hareketli su yüzeyi, ayrıntılı suda renk, şeffaflık ve ekran alanı yansıması. Dört hacimden sonraki sular hızlı yüzeyle çizilir.

- Water — bounded underwater absorption and lighting, directional swells, foam from compression and impacts, currents for swimming and buoyancy, River preset. CI captures surface/interior images. No local build or tests per request. Check shoreline and camera transitions on Windows.

- TerrainFlow / Yamaç — opt-in Play height grid over fixed colliders, conservative downhill transfer, barriers, local drag/swimming/immersion and dynamic surface. Tests cover ramp, bypass, dam, deletion, off-source drawing and C++ properties. CI only. Limits and manual scene in docs/Studio.tr.md.

- Terrain flow follow-up — timed waterfall sheets, landing foam, swell and wakes, editor arrows and flow timing/volume. Added flight-time and mass regression. CI only, no local build.

- CI cleanup — removed redundant flow vertex default and typed arrow stroke. Windows Play/Stop and GPU checks passed on 4b77309.

- Studio compact layout — flat tabs, 3px controls, smaller Explorer rows, blue tool selection and reserved Run space. Check both themes and scaling on Windows. CI only.

- Studio — Properties vector axis reset with undo, incremental Shift precision and Alt snap bypass, background nested asset scan and type filters. Added editor tests. CI only. Manual checks in docs/Studio.tr.md.

- FPS / GPU → Kare süresi geçmişi son 120 karenin aktif süresini gösterir. P95 karelerin %95’inin aşmadığı süre, Max en uzun süredir. Boşta bekleme dahil değildir.

- Graphics 1 — configurable multi-direction single bounce and nearest oriented bounds for reflection candidates. GPU side-light, C++ and project tests. Still 32 proxy shapes, no multi-bounce GI. Next geometry streaming. CI only.

- Geometry — CPU triangle hierarchy for dense opaque static MeshParts. Compacts visible vertices across camera and cascades, CI pixel comparison and C++ switch. No disk paging or GPU-driven LOD yet.

- Physics — BreakImpulse for childless archivable block Parts, eight dynamic shards after contact, original ID retained once. CI only. Arbitrary mesh fracture and cloth still open.

- Textures — stud tiling on blocks, UV angle and offsets, 8x anisotropic filtering, linear alpha-aware mip reduction. Recycle mesh buffers and compute batch keys once. CI only. No local FPS or GPU timing comparison.

- Windows native open dialog for MeshPart and textures. Removed 16 MiB file and buffer gates, added WebP source mapping and integer glTF positions. CI fixture >16 MiB. Existing pixel, triangle and aggregate texture budgets retained. User model not uploaded.

- GLB — KHR_texture_transform on base color UVs, removed 300k geometry caps, added project Textures copies and embedded material count. Dense cluster scan, delayed redraw scheduling and frame timing breakdown. CI only, actual user GPU unmeasured.

- Performance baseline — CI moving camera, 850,208 input triangles, 480×320 with shadows and software GPU readback. Compare DENSE_REPORT before and after.

- Dense static meshes — screen-size LOD tiers with bounded alternate-level cache, full-view index reuse and independent cascade invalidation. Isolated cluster and shadow logic in gpu/. See DENSE_REPORT in CI for software Vulkan measurements, no local GPU benchmark.

- Baseline CI 52100628402: median 177.032 ms with readback, 850209 submitted including sky. Original prep counter excluded scene assembly, compare end-to-end time only.

- Windows file chooser and model parsing run off the UI thread. Added direct MeshPart path entry, selection guards, async drop and worker tests. CI only. Dialog interaction and shell delays need manual verification.

- Static draw ranges — reuse unchanged vertex and index buffers on camera movement. Rebuild on order/visibility changes, skip dynamic geometry. Baseline CI 52103230714 dense mesh prep 0.284 ms, readback 24.103 ms. Added fresh renderer comparison and reuse assertion. CI only.

- Parallel model preparation and shadow visibility, ordered uploads, asynchronous Studio library imports. Added order and clean-cascade tests. CI only. Compare dense camera motion with e4545a1 (software Vulkan 19.160 ms including readback) and check library assignment while changing selection.

- glTF normal and metallic-roughness maps use the base UV stream, serialized section indices and linear data sampling in the existing atlas. No separate UV transforms or normal scale yet. CI only. Reimport a textured GLB then save and reopen.

- Bake glTF position morph defaults before joint and node transforms, including node overrides. Animated weights still pending. Added a two-instance regression and normal-map readback after project reopen. CI only.

- Animated glTF morph weights — CPU path (`pose`, `pose_blended`), saved in the project, older projects load unchanged. Linux: workspace `cargo check --all-targets`, `purna_core` + `purna_render` tests and `purna_render` clippy passed. Other tests, workspace clippy and visual check not run. `Animation` GPU skinning ignores morphs, normals follow the existing path, culling bounds are not widened for morphs.

- PBR haritaları (dal `feat/pbr-maps`): glTF emissive (+emissive_strength), occlusion (+strength), normal scale ve harita başına KHR_texture_transform içe aktarılıyor, kaydediliyor, gölgeleniyor. Yeni alanlar varsayılanken dosyaya yazılmaz; eski projeler aynı kalır, eski modeller bu haritalar için yeniden içe aktarılmalı. Bunları kullanan malzemeler GPU'da 1024 kayıtlık tabloya girer (`textures.rs`), diğerleri eski vertex paketlemesinde. Linux, llvmpipe: her commit'te fmt, clippy ve workspace testleri geçti.
  - Test edilmedi: gerçek GPU, Windows/macOS yerelde, GL arka ucu, editörde gözle bakış, Blender vb. çıktısı gerçek bir GLB, dolu tablo/dolu doku dizisi yolları.
  - Sınırlar: tek UV seti (ör. UV1'deki AO atlanır); 64 doku katmanı artık daha çabuk dolar ve sığmayan harita sessizce çizilmez; emissive diğer yüzeyleri ve yansımaları aydınlatmaz; occlusion yansımaları kısmaz; haritaları farklı dönüşümlü modelde SurfaceAppearance ham UV görür.
  - Sıradaki madde: 2, asenkron doku yükleme. Decode hâlâ `Textures::upload` içinde, çizim iş parçacığında.

- Studio and player now decode, resize and build imported texture mips on a worker with two buffered results. One completed layer per draw, GPU residency mask, synchronous capture path. Added software Vulkan fallback-to-final pixel test. CI only. Relative file reads and atlas growth still run on draw, 64 reserved slots including failed async decodes. Check a multi-map GLB while orbiting.

- Render extraction reads independent component rows in ordered batches for both full scenes and changed entities. Slot updates, poses and spatial writes stay serial. CI compares 8,193-part extraction medians and checks 1,100 edited parts. No local build or test. This is renderer scheduling only, not a general ECS.

- Windows build precompiles a C++ Update spawn workload. Run Studio --bench --spawn with PURNA_WASM_CACHE pointing to spawn-cache. Offscreen 1440x810 Play records per-frame timings in spawn-result.json. No local compilation.

- Direct Workspace Part appends sync changed physics bodies only. Retry full admission on quota pressure, deletion, reparenting and missing history. Sorted reusable contact buffers retain begin/end ordering. Added quota and event tests. Compare --bench --spawn against 87238d1 on Windows, same adapter.

- Spawn probe now measures physics and script phases separately per rendered frame. Use the same precompiled C++ workload and RTX adapter for A/B. First baseline f748f77 measured 4.38 offscreen FPS in ticks 1401–1560.

- Dynamic physics ECS stores sorted entity, body, interpolation, transform and velocity columns. Access-based scheduler runs independent post-step systems in parallel from 512 bodies. Publish changed vectors in one reversible DataModel edit per entity. Added scheduler hazard, reactivation and undo tests. Limited to physics motion. CI builds only.

- RTX 3050 Ti spawn trace d7ee9d6, ticks 1401–1560: 56.94 ms Rapier, 36.40 ms post callbacks (median, 1440x810 offscreen). Reuse synchronized Play spatial index for script casts, fall back after edits. Enable bounded parallel solver for 512+ mobile entities. Preserve 240 Hz, solver iterations, collision and C++ cadence. Recheck using GitHub Windows artifact.

- Collider slot index now stores entity, touch and impulse fields with a generation check. Stale slot regression added. Before this change 74be650 measured 18.90 FPS and 8.48 ms contact median at ticks 1401–1560 (RTX 3050 Ti, Studio offscreen). Compare the same C++ probe on the Windows artifact.

- Studio FPS uses frame counts over four 250 ms buckets. Cache the HUD between publications, keep raw history/trace and expose physics stages in Frame history. Count Workspace Part appends without rescanning the tree. Added timing, spike, reset and nested-marker regressions. CI build, local RTX spawn replay against 76bdd07.

- File / Project Settings: Workspace.PhysicsHz supports 60/120/240 Hz. New Studio scenes and templates start at 60, legacy files at 240. Script cadence stays 120 Hz. Windows --bench --spawn [Hz] checks physics steps and C++ part count. GitHub builds only.

- 60/120/240 Hz spawn baseline (4b2b09a, Windows RTX 3050 Ti Laptop offscreen, last 80 frames) 19.40/17.95/17.17 FPS. Compact awake motion jobs, reuse ray tree for distant block appends, cache gameplay/effect membership. Verify via GitHub CI and rerun spawn benchmark.

- e42b4a7 Windows spawn repeat 60 Hz 39.93 FPS, p95 26.53 ms. Split editor/submit/wait costs, cache Sound and ClickDetector membership, evaluate SIMD in Windows package. Keep fixed script ticks and GPU completion barrier.

- Studio 2D isolates ScreenGui editing and skips world rendering. 3D restores the camera. Play remains combined. Check device preview and drag in both modes. No standalone 2D physics or new language.

- ff6db7c SIMD Windows runs 38.07/30.41 FPS near 1500, baseline pair 37.87. Reverted package flag. Avoid full extraction on append plus nested motion and track motion-only revisions for dense Part transforms. Validate material changes against fresh extraction.

- Dense interpolation batches BVH updates and reuses pose storage. Play publishes motion fields with one lookup each. PURNA_SOLVER_THREADS (2..16, default 4 capped by Rayon) lets us compare solver workers without changing script rate, collisions or solver accuracy. 4245a1a Windows default 27.89 FPS p95 41.56 ms, 4 global workers 36.75 FPS p95 35.25 ms. Run paired trials.

- 3edb447 Windows i5-11400H / RTX 3050 Ti Laptop, offscreen C++ spawn 60 Hz, ticks 1401–1560. Solver 4 workers 39.74/37.94 FPS, 6 workers 41.37, 8 workers 43.45/51.96. Scale default to up to 8 for large worlds. Still below stable 60. Profile GPU completion and animation next. CI builds only.

- Canvas2D C++ frame batches, nearest PNG regions, CSV maps, camera and original pixel glyphs shared by Studio and player. WasKeyPressed, loop/fade helpers, sound warnings and Ctrl+S restart in Play script view. Project media beside .purna. GitHub-only build/test. Verify export and native audio on Windows.

- Fixed PNG reader Option limits found by GitHub. New Pixel Orchard 2D starter has a bundled sprite sheet, CSV and sound, plus Play and rendering tests. Skip the scene pass for opaque canvases. Check A/D and E in Play, Save As and export.

- Fixed DirEntry handling during packaging. Added a GitHub Windows example package, short-tap latching, sound warnings without an audio device, configurable saved starter media, and save/replay test. See docs/2D.tr.md. No local compilation.

- Spawn benchmark accepts PURNA_SPAWN_PARTS=4000 with the same C++ script, fixed cadence and GPU wait. Default remains 1560.

- Purna Script 0.1 opt-in Turkish syntax via Script ribbon. Translated to C++20 in the common Play/export path. See docs/PurnaScript.tr.md. Runtime, source roundtrip and editor tests added.

- Extracted physics contact reporting. Skip unobserved touch lists while preserving fracture and collision solving. Reuse interpolated instance storage. Compare 4000-part Windows runs against 783008b.
