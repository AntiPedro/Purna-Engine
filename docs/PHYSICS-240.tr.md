# Purna: 240 Hz ve Luau fizik bağları

İncelenen sürümler: AntiPedro/Purna-Engine `bf357a6`, yuxbie/engine `fe36872`.

İki depoda da `data/config/physics.toml` 240 Hz ve sekiz alt adım belirtiyordu. Sentez bunları okuyordu, Purna ise hem `Play` hem Rapier tarafında 120 Hz sabit kullanıyordu. Bu değişiklikte Purna çözücüsü `STEP_HZ=240`, `MAX_SUBSTEPS=8` sabitlerini kullanır. TOML dosyasını değiştirmek bu sabitleri değiştirmez. 120 Hz betik turunda iki, 60 FPS görüntü karesinde dört fizik adımı vardır. Uzun duraklamalarda bir karede en fazla sekiz adım işlenir; kalan tam zaman borcu atılır. Bu nedenle 30 FPS altındaki sürekli yükte simülasyon gerçek zamandan geri kalabilir. Ara pozlar için önceki örnek ilk alt adımdan önce alınır. Yeniden doğma süresi bir saniye olarak korunur.

Sentez'deki dünya ve parça sorgularına karşılık Purna'nın kendi `DataModel`, Rapier ve Luau uygulamaları genişletildi. Render paketleri ve materyal kimlikleri değişmedi.

- `RunService`: `Stepped`, `PreSimulation`, `PostSimulation`, `Heartbeat` sırası; `IsRunning`, `IsEdit`, `IsServer`, `IsClient` VM bağlamı.
- `Workspace`: `Raycast`, `Spherecast`, `Blockcast`, `Shapecast`, `GetPartBoundsInBox`, `GetPartBoundsInRadius`, `GetPartsInPart`. Sonuçlarda yüzey, mesafe ve varsa malzeme. Kutu için CFrame veya eski merkez vektörü.
- `RaycastParams` ve `OverlapParams`: alt ağaç dahil etme/dışlama, `AddToFilter`, `RespectCanCollide`, mevcut grup filtresi ve örtüşmede `MaxParts`. Ayrı sorgu dünyası, kayıtlı olmayan grup için Default kullanır. Su, Terrain ve bütün parametreler desteklenmez. Bounds sorguları salt sınırlayıcı kutular yerine çarpışma geometrisi kullanır.
- `BasePart`: `GetMass`, `GetVelocityAtPosition`, `ApplyImpulse`, `ApplyAngularImpulse`, `ApplyImpulseAtPosition`. Darbeler tek gövdeye uygulanır, eklemler sonraki fizik adımlarında çözümlenir. Kaynaklı gruplar Roblox'taki tek assembly ile aynı değildir.
- `Instance`: özyinelemeli arama, soy ilişkileri, tam ad, etiketler ve öznitelikler. `CollectionService` etiket araması ve değişiklikleri aynı modele bağlıdır. Özniteliklerde bool, sonlu sayı, vektör ve sınırlı metin; nil siler. Etiket sinyalleri ve ağ sahipliği eklenmedi.

## Denetim

Linux x86_64, 4 mantıksal CPU, Rust 1.100.1, `CARGO_PROFILE_DEV_OPT_LEVEL=0`. `cargo fmt --all`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked` (121 başarılı), `cargo run --locked -p purna -- parity` (53/3462 kısmi dahil, 53 doğrudan test çağrısı). Bu envanter davranış eşdeğerliği ölçmez. 30–480 FPS sentetik zaman girdileri çözücü adım sayısını sınar; GPU, gerçek kare süresi ve büyük sahnelerde 240 adım/s performans garantisi değildir. Tam Sentez veya Roblox uyumluluğu sağlanmamıştır.

Başvuru: [zaman adımları](https://create.roblox.com/docs/physics/adaptive-timestepping), [ışınlar](https://create.roblox.com/docs/workspace/raycasting), [BasePart](https://create.roblox.com/docs/reference/engine/classes/BasePart), [RunService](https://create.roblox.com/docs/reference/engine/classes/RunService).
