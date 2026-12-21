# Purna Engine Studio

> **Durum: artık aktif olarak geliştirilmiyor.** Kaynak kod, aşağıda anlatılan hâliyle olduğu gibi yayınlanmıştır.
> Issue ve pull request'ler yanıtlanmayabilir. MIT lisansı kapsamında fork'lamak serbesttir.

`.purna` sahneleri için yerel bir Rust editörü ve çalıştırıcısı. İş akışı Roblox Studio'dan esinlenmiştir:
Explorer ve Properties panelleri, gizmolu 3B görünüm, Output penceresi ve Luau betikleme.
Asıl hedef Windows x86_64 (önce DX12, olmazsa Vulkan).

![Purna Engine Studio](docs/screenshots/final-home.png)

| Betik editörü | Coin Rush örneği | Gizmo ve seçim |
|---|---|---|
| ![Betik editörü](docs/screenshots/final-script.png) | ![Coin Rush](docs/screenshots/final-coin.png) | ![Gizmo](docs/screenshots/final-gizmo.png) |

> Tüm ekran görüntüleri ve ölçümler Linux üzerinde yazılımsal (CPU) Vulkan ile alınmıştır.
> **Editör, ilk yazar tarafından fiziksel GPU'da veya Windows'ta doğrulanmamıştır.** Windows davranışını
> denenmemiş sayın.

## Depoda neler var

| Alan | Durum |
|---|---|
| Editör | Yerleşimi değiştirilebilir paneller (menü, ribbon, Explorer, Properties, Output, Luau komut çubuğu), seçim, eksen gizmoları, snap, kopyala/yapıştır/çoğalt, geri al/yinele, `.purna` kaydet/aç |
| Sahne modeli | Servisli Instance ağacı; Insert Object ve Properties'i yöneten sınıf şeması |
| Betikleme | Luau (`mlua` ile), ayrı Server ve Client VM'leri, Roblox tarzı API'nin bir alt kümesi, tanılı betik editörü |
| Fizik | 240 Hz sabit adımlı Rapier, kinematik karakter kontrolcüsü, eklemler, basit araç |
| Çizim | `wgpu` ile; yönlü ışık ve kademeli gölgeler, nokta/spot ışık, MSAA, instance'lı toplu çizim |
| Varlıklar | glTF/GLB ve OBJ içe aktarma |
| Oynatıcı | Editör içinde Play, Run, Stop; bağımsız `purna` oynatıcı/paketleyici komutu |
| Örnekler | Altı düzenlenebilir örnek proje (File → Examples), Coin Rush dahil |

## Bilinen sınırlar

- **Çok sayıda dinamik Part'ta performans.** Hızla binlerce Part oluşturan bir betik (örneğin her `Heartbeat`'te
  6 Part) yaklaşık 1.700 Part'ta editörü kabaca 1 FPS'e düşürür. Bilinen nedenler: sahne verisi artımlı değil her
  karede kopyalanıp karşılaştırılıyor ve Explorer'daki her satır çiziliyor. Bunlar [PROGRESS.md](PROGRESS.md)
  içinde belgelidir ve **düzeltilmemiştir**.
- **Yapılmayan veya eksik olanlar:** çok oyunculu ağ, arazi, animasyon editörü, ses, parçacık, oyun içi GUI
  nesneleri (ScreenGui vb.), yapay zekâ/navmesh, tam Roblox API uyumu, dokulu PBR, bloom/son işlem, çapraz derlemeli dışa aktarım.
- **Doğrulanmayanlar:** Windows derlemeleri ve `build-exe.yml`, DPI, gerçek fare ve klavye testi, fiziksel GPU çizimi.
- **Güvenlik:** Play, sahnedeki betikleri çalıştırır. Yalnızca güvendiğiniz projeleri açın. Luau kum havuzu bir
  önlemdir, güvenlik sınırı değildir.

Ayrıntılı aşama durumu ve ölçümler için [PROGRESS.md](PROGRESS.md) dosyasına bakın.

## Derleme

Rust 1.93 ve bir C++ araç zinciri gerekir (Luau kaynak koddan derlenir). Windows'ta x64 MSVC araç zinciri ve
Windows SDK kullanın.

```sh
cargo build --locked --release -p purna_editor -p purna
cargo test --workspace
cargo run --release -p purna_editor
```

Kontroller: sağ fare tuşu + WASD/QE ile uçma, `F` parçaya odaklanma, `Ctrl+D` çoğaltma, renkli eksen uçlarını
sürükleyerek taşıma. Transform'da Shift boyut, Ctrl döndürme. File → Examples örnekleri açar; Save As `.purna`
sahnesi yazar. Ayrıntılı kullanım: [docs/Studio.tr.md](docs/Studio.tr.md).

## Oynatıcı komutu

```sh
purna example 1 Coin.purna       # örnek proje yaz
purna Coin.purna                 # oynat
purna build Coin.purna Coin.exe  # oynatıcıyı ve sahneyi paketle (çapraz derleme yok)
```

## Depo yapısı

`crates/purna_core` (sahne modeli, şema, şablonlar) · `purna_editor` (egui editörü) · `purna_renderer` ve
`purna_gfx` (wgpu) · `purna_render` (mesh içe aktarma) · `purna_physics` (Rapier) · `purna_script` (Luau) ·
`purna_runtime` (Play) · `purna` (komut satırı). Ayrıntı: [docs/architecture.md](docs/architecture.md),
yol haritası: [ROADMAP.md](ROADMAP.md).

## Lisans

[MIT Lisansı](LICENSE) ile yayınlanmıştır. Telif hakkı (c) 2026 AntiPedro. Telif ve lisans bildirimi korunduğu
sürece kodu ticari amaçla da kullanabilir, değiştirebilir ve dağıtabilirsiniz.

Projenin bazı parçaları başka projelerden uyarlanmıştır veya onların verilerini ve varlıklarını kullanır (kimi
MIT, kimi CC0). Atıflar [CREDITS.md](CREDITS.md) dosyasında ve dosya başlıklarındadır; yeniden dağıtırken lütfen koruyun.

## Sorumluluk reddi

Purna Engine bağımsız bir projedir; Roblox Corporation ile bağlantılı değildir, onun tarafından onaylanmamış
veya desteklenmemiştir. "Roblox" ve "Roblox Studio" ilgili sahibinin ticari markalarıdır ve burada yalnızca bu
editöre ilham veren iş akışını anlatmak için anılmıştır.

[English README](README.md)
