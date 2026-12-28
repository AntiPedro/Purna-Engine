# Purna Engine Studio kullanımı

## Proje

File → Open / Save As penceresinde `.purna` dosyasını seçin veya tam yolunu yazın. İlk kayıtta varsayılan konum çalışma dizinindeki `game.purna` dosyasıdır. Mevcut dosyaları yedekleyin. Örnekler File → Examples altındadır: Obby, Coin Rush, Gate Puzzle, Relay Run, Laser Dash ve Color Code. Açmadan önce bekleyen değişiklikleri kaydedin veya iptal edin.

## Sahne

- Sağ tuş + WASD/QE ile hareket, Shift ile hızlanma, orta tuş veya Alt + sol tuş ile orbit, tekerlek ile yakınlaşma. F veya Explorer çift tıklama seçilen parçayı çerçeveler.
- Home / Model → Part ve Explorer + menüsü kameranın ortasından sınır kutularına ışın gönderir. Boşlukta başlangıç noktası 15 stud ileride zemindir. Aynı yere eklenen bloklar dikey istiflenir. Ctrl+D seçili parçanın üstüne çoğaltır. Ctrl+C/V kaynak nesne mevcutken çalışır.
- Tıkla, Ctrl/Shift ile ekle, boş alanda sürükle. Move/Scale/Rotate eksen ucundan sürüklenir. Transform: normal hareket, Shift boyut, Ctrl dönüş. Birincil seçim düzenlenir. Ctrl+Z/Y sahne geçmişini, Delete silmeyi yönetir. Lock ve Anchor farklıdır: Anchor fizik gövdesini sabitler.
- View → FPS / GPU sayaçları çizim başvurularını, üçgenleri ve cihaz destekliyorsa GPU zamanlarını gösterir. MSAA 4× ve gölge seçimini ayrı ayrı değiştirin. PointLight ve SpotLight için Position, Color, Range ve Brightness alanlarını kullanın. Sahne başına ilk sekiz etkin yerel ışık değerlendirilir.

![Yerel ışıklar](screenshots/final-lights.png)

## C++20

Script, LocalScript veya ModuleScript üzerine çift tıklayın. Avatar sekmesinden başlangıç modüllerine ulaşılır. Satır kenarından kod katlanır. Ctrl+Space öneri, oklar seçim, Tab/Enter kabul, Ctrl+F bul ve tümünü değiştir, Ctrl+/ yorum, Ctrl+D satır çoğaltma. Yazmayı bıraktıktan yaklaşık 400 ms sonra arka planda derleme başlar. ModuleScript bir C++ başlığıdır. Örneğin `#include "StarterPlayer.StarterPlayerScripts.Avatar"` proje içindeki Avatar kaynağını ekler. Komut çubuğu edit sahnesini değiştirir; yalnızca güvendiğiniz kodu çalıştırın.

![Kaynak](screenshots/final-script.png)

## Play

Test oyuncuyu SpawnLocation üzerinde başlatır. Run yalnız sunucu, Play Here merkez ışınına göre oyuncu başlatır. WASD/oklar, Space, sağ fare sürükleme, Shift ve Ctrl girişlerini Rust oyuncu denetleyicisi işler. Avatar → Rig settings hız ve zıplama başlangıç değerlerini değiştirir. Pause ile duraklatın, Play ile sürdürün. Stop öncesindeki canlı değişiklikler kaydedilmez. Output bağlam filtresi Studio, Client ve Server iletilerini ayırır.

## Doğrulama

Depo kökünde release `purna_editor --screenshot docs/screenshots/local.png home` kullanın. Diğer kipler: script, insert, stats, msaa, gizmo, lights, play, coin, bench. `bench` sabit sahnede beş ısınma ve on ölçüm karesi kullanır. CPU Vulkan sonucu gerçek ekran kartı ölçümü değildir. `purna example 1 Coin.purna` yeni bir örnek dosyası yazar. `purna build Coin.purna Coin.exe` Windows oynatıcısı üzerinde tek dosya paketler. Paketli çalıştırılabilir dosyada `--check` kısa simülasyon, `--smoke` üç pencere karesi çalıştırır.

## Aynalar ve 3B işaretler

Home → Part → Ayna ile sabit bir ayna ekle. Önüne renkli bir küp koyup kamerayı yana kaydır. Properties içinde birden fazla parçayı birlikte seçip Mat, Saten, Parlak veya Ayna yüzey tipini uygula. Ctrl+Z ile hepsini geri alabilirsin.

- Reflectance yansımanın gücünü, ReflectionRoughness yüzeyin pürüzlülüğünü belirler. İkisi de 0–1 aralığındadır.
- Lighting altındaki EnvironmentSpecularScale sahnedeki yansıma gücünü birlikte değiştirir.
- Bu sürüm en yakın 32 opak nesneyi kutu veya küre ile yaklaşık olarak yansıtır. Arazi, dokular, ayrıntılı mesh yüzeyleri ve aynanın aynadaki görüntüsü hesaplanmaz.

Explorer’da bir parçanın altına SelectionBox, SelectionSphere veya SurfaceSelection ekle. TargetSurface ile yüz seç. Offset parçanın yerel eksenlerinde çalışır. AlwaysOnTop kapalıyken parçanın önüne engel koyarak görünürlüğü dene. İşaretler fiziksel gövde oluşturmaz.

Box, Sphere, Cylinder, Cone, Pyramid ve Line türlerinin HandleAdornment sürümleri tel kafes gösterir. ImageHandleAdornment için Image alanına yerel görsel yolu gir. ParabolaAdornment yerel XY düzleminde y = Ax² + Bx + C eğrisini 0 ile Range arasında çizer.

Bir C++ başlangıç betiğinin gövdesinde aynı ayarları şöyle deneyebilirsin.

```cpp
auto panel = Instance::New("Part", purna::workspace());
panel["Anchored"] = true;
panel["Reflectance"] = 0.8;
panel["ReflectionRoughness"] = 0.15;
auto border = Instance::New("SelectionBox", panel);
border["Thickness"] = 3;
```

## Ses zincirleri ve fizik

Explorer’da Sound veya SoundGroup altına efekt ekle. AudioEcho → DelayTime değerini 0.25 yap, ardından AudioFilter → Frequency değerini 900 yap. Play sırasında Bypass açıp farkı dinle. Eski SoundEffect türleri için Enabled kullan. Priority küçükten büyüğe uygulanır. Sesin kendi efektlerini grup efektleri izler. En çok 32 etkin efekt işlenir. Grup efektleri her ses için ayrı hesaplanır. Wire bağlantısı ve ses bittikten sonra yankı kuyruğu desteklenmez.

Sabitlenmemiş bir Part için GravityScale 0 yerçekimini kapatır, 1 dünya değerini izler. LinearDamping hızı, AngularDamping dönüşü azaltır. Örneğin havada süzülen bir top için GravityScale 0.15, LinearDamping 1 ve AngularDamping 2 dene.
Pürüzlü yüzeyler için Lighting altında ReflectionSamples değerini 1 ile 9 arasında seç. Varsayılan 1 örnektir. Yüzeyin ReflectionRoughness değeri 0.05 üzerinde olduğunda örnek sayısını artırmak yansımayı yumuşatır ve GPU yükünü artırır. Saten bir parçada 1 ve 5 değerlerini karşılaştır.

## Parça animasyonu

Explorer’da sabitlenmiş bir Part altına CurveAnimation ekle. Altına Vector3Curve, onun altına iki Pose ekle. Channel olarak Position seç. İlk Pose için Time 0 ve Vector (0, 5, 0), ikinci için Time 2 ve Vector (8, 5, 0) gir. CurveAnimation üzerinde Duration 2 ve Interpolation Smooth seçip Play yap. Looped tekrarı, Speed yön ve hızı değiştirir.

- FloatCurve altında NumberPose ile saydamlığı veya yansımayı değiştir. ValueCurve altında Pose vektörleri 0–1 RGB renkleridir.
- RotationCurve en kısa dönüşü, EulerRotationCurve derece cinsinden eksenleri kullanır. Tam tur için EulerRotationCurve seç.
- MarkerCurve altındaki KeyframeMarker geçildiğinde LastMarker ve MarkerCount güncellenir.
- KeyframeSequence altında Keyframe oluşturup Pose, NumberPose ve KeyframeMarker ekleyebilirsin. Çocukların Time değeri kare zamanına eklenir. Bu sistem üst parçayı hareket ettirir. İskelet klipleri ayrı çalışır.
- BlockMesh, CylinderMesh ve SpecialMesh görünüşü değiştirir. Çarpışma için üst parçanın Shape ve Size değerleri kullanılır.
- RigidConstraint, PlaneConstraint ve CylindricalConstraint için Attachment0 ve Attachment1 seç. ManualWeld, Glue, ManualGlue ve Snap için Part0 ve Part1 kullan. Bu dört bağlantı başlangıçtaki göreli konumu sabit tutar.

## Sahne seçimi ve Play

- Sol tuşla çerçeve çizerek nesneleri seç. Ctrl veya Shift ile seçime ekle. Move, Rotate ve Scale tutamaçları seçili uyumlu nesneleri birlikte düzenler. Rotate seçim merkezini kullanır. Kilitli nesneler taşınmaz.
- SpotLight ve PointLight için sarı simgeye tıkla, ardından Move tutamacını sürükle. Parçaya bağlı ışığın Position değeri parçaya göre ölçülür.
- Frame veya diğer ekran öğelerini sürükleyerek taşı. UIListLayout ve UIGridLayout konumu yönetiyorsa LayoutOrder veya yerleşim ayarlarını değiştir.
- Properties panelinde birden çok nesne seçiliyken sadece değiştirdiğin koordinat güncellenir. Sağ tıkla varsayılana döndürme her sınıfın kendi değerini kullanır. Parent bağlantısı üst nesneyi seçer.
- Play sırasında F11 tam ekranı açıp kapatır. Esc, oyunu durdurmadan düzenleyiciye döner.

## Motion Run ile hareketli parkur

File → New → Motion Run ile projeyi oluştur. Play sırasında altı basamak sağa sola kayar. Yeşil platforma ulaşınca süreyi Output panelinde görürsün. Stop sonrasında Workspace → Step1 → KeyframeSequence altında orta Keyframe'i seç. Time değeri 2 olan bu anahtarın Pose → Vector değerindeki X koordinatını değiştir. Kaydet, yeniden aç ve Play ile dene.

- **Animasyon** — Duration döngünün saniye cinsinden süresidir. Interpolation seçeneklerinden EaseIn yavaş başlar, EaseOut yavaş biter. Sine ve Smoother iki uçta da yavaşlar. C++ ile örneğin `sequence["Interpolation"] = 6;` Sine seçer.
- **Görüntü** — Lighting altındaki ColorGradingEffect üzerinde Exposure ve TonemapperPreset değerlerini değiştir. Aynı sahnede Default, Reinhard ve Linear seçeneklerini karşılaştır.
- **Arazi** — Model → Terrain brush menüsünden yarıçap ve malzeme seç. Sculpt ile ekle, Carve ile oy. Paint terrain sadece dolu hücrelerin malzemesini değiştirir. Esc ile çık.
- **Araç** — Vehicle üzerinde SuspensionStiffness yay sertliğini, Compression ve Rebound sıkışma ve geri açılma sönümünü belirler. TireGrip ve LateralGrip ile tekerlek tutuşunu ayarla.
- **Yerel ağ deneyi** — Workspace altına NetworkSettings ekle. OutboundNetworkMinDelayMs değerini 100 yaparak istemciden sunucuya gönderimi geciktir. OutboundNetworkLossPercent değerini 100 yapınca UnreliableRemoteEvent mesajları düşer, RemoteEvent mesajları ulaşır. Bu seçenekler aynı Play oturumundaki iki sanal makineyi etkiler.
- **Kurtarma** — Kaydedilmemiş düzenlemeler için editör açıkken yaklaşık 30 saniyede bir kurtarma kopyası alınır. Çökme sonrasında File → Recover project ile kopyayı aç ve değişiklikleri kontrol ederek kaydet.

## Işık, uzak modeller ve hareket

- Lighting içinde IndirectLighting açıldığında yakın yüzeylerden tek ışınla renk örneklenir. En yakın 32 opak nesne adaydır. 32 stud ötesinden dolaylı renk alınmaz. Metal yüzeyler yansımayı kendi renkleriyle tonlar.
- LevelOfDetail açıkken en az 512 üçgenli, iskeletsiz MeshPart nesnelerinin ekrandaki yarıçapı 40 ve 12 pikselin altına düştükçe çizim ağı sadeleşir. StreamingEnabled bölgesi dışındaki paketlenmiş çizim kopyaları bırakılır. Proje geometrisi ve çarpışma verisi korunur.
- ParticleEmitter seçip Properties içinde boyut, renk veya saydamlık eğrisini aç. İlk ekleme başlangıç ve bitişi oluşturur. Bir daha tıklayınca en geniş aralığa nokta eklenir. t değeri 0 ile 1 arasında ömrün hangi anını düzenlediğini gösterir. Son noktayı silince sabit özelliğe dönersin.
- Motion Run içinde Step1 altındaki KeyframeSequence öğesini seç. Kaynak kareye tıkla, sürgüyle boş bir zamana gel, taşı veya kopyala. Kayıtlı bir karenin üzerine yazılmaz.
- Kısa boşluklarda C++ FindJumpPath ara yükseklik noktası üretir. Humanoid üzerinde AutoJump açıkken MoveTo ileride zemin kesilirse iniş noktasını kontrol eder. Havada direksiyon, uzun atlayış veya aynı anda birden fazla engeli aşma garantisi yoktur.

## Özellikler ve proje araçları

- Properties içinde Tümü, Değişenler ve Sabitlenenler arasında geçiş yap. Bir özellik adına sağ tıklayarak o oturumda sabitle, varsayılan değere dön veya C++ adını kopyala. Birden çok nesne seçiliyken ≠ işareti farklı değerleri gösterir. Arama tüm ortak özellikleri tarar. Türkçe görünümde hem Türkçe adı hem C++ adını yazabilirsin.
- Nitelikler içinde Sayı seçip Speed=12 yaz. Değerin türü projede korunur. C++ erişimi için `part.Call("GetAttribute", {"Speed"})` kullan. Vektör ve renk eklerken yalnız ad gir ve değeri oluşan satırda ayarla.
- Lighting seçip Hızlı, Dengeli veya Yüksek ile başlayabilirsin. Bunlar gölge kalitesini, yansımaları, dolaylı aydınlatmayı, çevresel gölgelemeyi ve LOD ayarını birlikte değiştirir.
- Assets içinde proje klasörünün ilk düzeyindeki ses, resim ve model dosyaları görünür. Yeni dosya ekleyince Yenile düğmesine bas. Projede ara bölümünde C++ metni ara, sonuç satırından ilgili betiğe geç.
- Part veya Model seç ve Assets altında Şablon olarak sakla düğmesine bas. ServerStorage → StudioTemplates altında duran şablon kaydedilir. Kopya ekle ile bağımsız nesne üret. Model kopyası kaydedilen konumda oluşur. Kopyaların özellikleri şablona bağlı kalmaz.
- Workspace → Camera seçip Properties içindeki Kamera animasyonu düğmesine bas. Bu düğme KeyframeSequence oluşturur veya mevcut sekansı seçer. Görünümde istediğin açıya gel, süreyi seç ve Görünüm kamerasını kaydet düğmesine bas. Kamera FieldOfView değeri de kaydedilir. Başka bir zamanda tekrarla ve Play ile izle. Oyuncuya geri dönmek için sekansın Playing ve kameranın ScriptControlled değerlerini kapat.
- Part veya Attachment altındaki Sound için RollOffMinDistance ve RollOffMaxDistance arasında ses şiddeti kameraya olan mesafeye göre değişir. SoundService altındaki sesler genel ses olarak kalır.
- File → Export folder, kayıtlı projenin yanında yeni bir klasör oluşturur. Proje kökünde duran ve adı açıkça kullanılan PNG, JPEG, WAV ve OGG dosyalarını kopyalar. Alt klasörleri ve C++ kodunun çalışma anında birleştirdiği dosya adlarını ayrıca kontrol et.

## NPC devriyesi

File → New → Patrol Lab projesinde Play düğmesine bas. Guard karakteri East ve West arasında yürür. Stop ile dönüp Barrier parçasını taşı. İki işaretçiye de geçilebilen bir yol bırak. ServerScriptService → Patrol içindeki C++ kodu yeni yolu hesaplar. Guard → Humanoid altında WalkSpeed ile hızı düzenle.

## Studio ile ilk sahne ve dışa aktarma

1. Dosya menüsünden boş dünya oluştur ve projeyi kaydet. Explorer'da Workspace yanındaki **+** düğmesinden Part veya MeshPart ekle. Arama alanına sınıf adını yazıp Enter'a bas.
2. Part seçiliyken Properties içindeki **Doku seç** ile PNG veya JPEG aç. Görsel projeye gömülür. TextureRepeatU ve TextureRepeatV tekrar sayısını ayarlar. Tek yüze resim koymak için Part altına Decal veya Texture ekleyip Face seç. Aynı yüzde en üstteki görünür katman çizilir.
3. MeshPart seçip **Model ata** ile OBJ, GLB veya glTF aç. Harici dosyaları içe aktarırken modelin yanında tut. Model boyutlarını kullan seçeneği kapalıysa mevcut boyut korunur. Sahnede çoklu seçimle aynı görseli birden fazla parçaya uygulayabilirsin.
4. 1 seçim, 2 taşıma, 3 ölçek, 4 döndürme, 5 birleşik araç. Okları, kareleri ve halkaları sürükle. Sayısal giriş için Properties içindeki X, Y veya Z değerine tıkla. Kaydet, kapat ve yeniden aç.
5. Platformlar menüsünde telefon veya tablet ölçüsü seç. Dokunmatik kontrolleri etkinleştir ve Play başlat. Sol düğmeler WASD, sağ düğme Space gönderir. Kontrolleri fareyle de deneyebilirsin. Viewport seçimi normal boyuta döner. Bu önizleme APK veya IPA üretmez.

## Masaüstü dağıtımı

Play'i durdurup projeyi kaydet. Geçerli işletim sistemi için Dosya menüsündeki klasör aktarımını kullan. Farklı bir hedef için GitHub Actions içindeki Desktop players işini çalıştır. Arşivleri açıp purna-linux, purna-macos ve purna-windows.exe dosyalarını editörün yanındaki players klasörüne doğrudan koy. Editörün yanında purna komut satırı aracı da bulunmalı.

Platformlar menüsünden Windows x64, Linux x64 veya macOS Apple Silicon seç. Output'ta bildirilen klasörün tamamını taşı. PurnaGame ve PurnaGame.purnapkg aynı dizinde olmalı. Oyun C++ kodunu aktarım sırasında Wasm olarak derler. Hedef makinede SDK gerekmez. Projede dosya adıyla kullanılan harici görselleri ve sesleri proje kökünde tut. Dinamik oluşturulan dosya adlarını kendin paketle.

Linux ve macOS'ta klasör içinden `chmod +x PurnaGame && ./PurnaGame` çalıştır. macOS çıktısı geliştirici sertifikalı bir .app veya noter onaylı dağıtım değildir.

## Su ve doku

Part seç → Properties → Doku seç… ile PNG/JPG aç. Tam dosya yolunu üstteki alana yapıştırıp Dokuyu uygula düğmesine de basabilirsin. Projeye gömülü yazısını görüp kaydet. C++ ile verilen harici TextureId proje klasörüne göre okunur.

Home → Water ile su ekle. Properties'te Havuz, Göl veya Okyanus hazır ayarlarından birini seç. Yüzmek için suyu derinleştir ve Play'de Space basılı tut. Darbe denemesi için Anchored kapalı bir Part'ı yüzeyin üstüne koy.

- WaveSpeed ilk görünür Water üzerinden ortak FFT hızını, WaveHeight hacmin kendi dalga yüksekliğini değiştirir.
- ImpactStrength darbenin gücünü, RippleSpeed yayılmayı (stud/s), RippleDamping sönümü, FoamAmount köpüğü ayarlar.
- WaterDensity kaldırma kuvvetini, WaterDrag sürüklenmeyi değiştirir. Çarpma hızı ve kütlesi büyüdükçe darbe artar.
- Aynı anda dört su yüzeyi ve en son 32 darbe çizilir. Sabit adım fiziği temas halkalarını hesaba katar. FFT okyanus dalgaları görseldir. Su hacimlerini yatay tut.

Water eklediğinde önce hafif, hareketli bir önizleme görürsün. Düzenlerken FFT dalgalarını da görmek için Görünüm → Editörde ayrıntılı su seçeneğini aç. Play’de ve paketlenmiş oyunda ayrıntılı su otomatik hazırlanır. Hazır olana kadar önizleme görünür ve yüzme fiziği çalışır.

**Yayılma** için Water tabanını yatay, sabit bir blok üzerine yerleştir. Play sırasında SpreadSpeed her kenarın stud/s hızını, SpreadDistance başlangıca göre en fazla kaç stud ilerleyebileceğini belirler. İkisinden birini sıfırlarsan havuz sabit kalır. Su genişledikçe derinlik azalır. Bu davranış dikdörtgen ve düz zeminlerle sınırlıdır.

**Yüzdürme** için Anchored kapalı, Density değeri WaterDensity değerinden düşük bir Part bırak. WaveHeight ile ana dalga genliğini, WaveSpeed ile hızını ayarla. Ana dalgalar ve temas halkaları fizik ile ortaktır. İnce FFT ayrıntıları yalnızca görüntüyü etkiler.

Windows'ta önce Vulkan denenir. Gerekirse PURNA_BACKEND=dx12 ortam değişkeniyle DirectX 12 öncelikli aç. Ayrıntılı su düzenleme sırasında da varsayılan olarak açık. Önizleme hemen görünür. Ayrıntılar hazırlanırken çalışmaya devam edebilirsin.

### Su altı ve akıntı

Su nesnesini seçip Özellikler bölümünden Nehir ayarını uygula. Play sırasında
sabitlenmemiş hafif bir parçayı suya bırak. Akıntı hızı stud/s cinsindendir.
Akıntı yönünde 0° dünya +X, 90° dünya +Z yönüdür. Dalga yönünü ayrıca
ayarlayabilirsin. Su altı görüşünü düşürürsen kamera suya girdiğinde uzaktaki
nesneler daha hızlı renk kaybeder. Akıntı su hacmi içindeki cisimleri taşır.
Su yatağını araziden otomatik çıkarmaz.

### Yamaçtan su akıtma

1. Sabitlenmiş, çarpışması açık bir rampanın altına zemin ve üç kenarlı bir çukur yerleştir. Çukurun girişine kısa bir duvar koy.
2. Rampanın üst ucuna yatay, sabitlenmiş Su koy. Özellikler → Yamaç seç. Play ile su, kaynağın altındaki zemine oturur ve yerçekimi yönünde alçak komşulara dağılır. Stop ile tasarıma dönersin.
3. Yayılma mesafesi kaynak kenarlarının ötesindeki hesap alanını, yayılma hızı aktarım hızını belirler. Yüksek bir engelin çevresinden dolaşmak için iki yanında boşluk bırak. Su miktarı başlangıç hacmiyle sınırlı. Havuz, Göl, Nehir ve Okyanus hazır ayarları arazi akışını kapatır.

C++20 içinde mevcut Su nesnesinde `water["TerrainFlow"] = true;`, `water["SpreadDistance"] = 28;` ve `water["SpreadSpeed"] = 6;` ayarlanabilir. Ayarlar projeyle kaydolur. Hücreler yalnızca Play sırasında yaşar.

Her kaynakta en çok 64 × 64 hücre kullanılır. Çok ince engeller örnekler arasına düşebilir. Sabit çarpışma yüzeyleri yarım saniyede bir örneklenir. Her konumda tek zemin yüksekliği vardır. Köprü altları, zeminsiz boşluklar,  ayrı kaynakların birleşmesi modellenmez.

Yüksek basamaklarda su alt yüzeye düşene kadar havadaki hacim ayrıca tutulur. Düşüşü görmek için kaynağın altına yüksek bir platform ve bitişiğine daha alçak bir zemin koy. Yükseklik farkı iki hücre genişliğini geçsin. Özellikler → Akış yönlerini göster ile Play sırasında sarı yön oklarını açabilirsin. İstatistiklerde ıslak hücre sayısı, havadaki su dahil toplam hacim ve hesap süresi görünür.

### Hassas düzenleme ve proje dosyaları

- Özellikler panelinde Konum, Boyut veya Dönüş satırının adına sağ tıkla. Ekseni sıfırla menüsünde X, Y veya Z seç. Çoklu seçimde diğer eksenler her nesnede korunur. Ctrl+Z işlemi geri alır.
- Taşı, Döndür veya Boyut tutamacını sürüklerken Shift ile yeni hareketi onda bir hassasiyete indir. Alt ile yakalamayı geçici kapat. Tuşu bıraktığında normal yakalama geri gelir.
- Varlıklar panelinde proje klasörünün alt klasörleri arka planda taranır. Modeller, Dokular veya Ses dosyaları filtresiyle göreli yolda ara. Dışarıdan dosya eklediğinde Yenile'ye bas.

- FPS / GPU → Kare süresi geçmişi son 120 karenin aktif süresini gösterir. P95 karelerin %95’inin aşmadığı süre, Max en uzun süredir. Boşta bekleme dahil değildir.

### Dolaylı ışık
Lighting → Yüksek ayarı 5 yönden ışık toplar. Açık renkli bir duvarın yanına kırmızı Neon parça koy ve Play sırasında taşı. Dolaylı ışık menzili (1–256 stud), gücü (0–4) ve örnek sayısı (1–9) Özellikler üzerinden ayarlanır. C++ tarafında Lighting üzerinde `IndirectRadius`, `IndirectIntensity`, `IndirectSamples` kullan. Yüksek örnek sayısı GPU maliyetini artırır. Sistem en yakın 32 nesnenin yaklaşık şekillerini kullanır.

- Lighting → Geometri kümelerini ele ile en az 512 üçgenli opak, iskeletsiz MeshPart nesnelerinde kamera dışındaki kümeleri atla. FPS / GPU panelinde Mesh triangles çizime gönderilen ve aday üçgen sayılarını gösterir. Karşılaştırmak için kamerayı büyük bir modele yaklaştırıp ayarı açıp kapat. C++ ayarı `service("Lighting")["ClusterCulling"] = true;`. Kaynak model ve çarpışma geometrisi değişmez.

### Darbeyle kırılan blok
Boş bir Part oluştur, şekli Block olarak bırak. Boyutunu 2 × 2 × 2, yüksekliğini 8 ve Davranış → Kırılma eşiği değerini 1 yap. Sabitlemeyi kapatıp Play'e bas. Zemine çarpınca sekiz parça oluşur. C++ içinde `part["BreakImpulse"] = 1;` aynı ayarı yapar. Eşik 0 iken kırılma kapalıdır. Her kenar en az 0,1 stud olmalı. Alt nesnesi olan, özel geometrili veya Archivable kapalı bloklar kırılmaz.

### Blok ve model dokuları

Part üzerine bir görsel ata. Görünüm → Doku karo boyutu değerini 4 yaparsan düz blokta 4 stud başına bir karo düşer. Bloğu uzattığında karo boyutu sabit kalır. 0 değeri mevcut UV koordinatlarını korur. MeshPart kendi UV haritasını kullanır. Doku açısı derece, yatay ve dikey kaydırma karo birimindedir. C++ üzerinden `part["TextureTileSize"]=4;`, `part["TextureRotation"]=90;`, `part["TextureOffsetU"]=0.5;` ve `part["TextureOffsetV"]=0.25;` kullanabilirsin.

- Windows'ta Model ata ve Doku seç sistem dosya penceresini açar. GLB, glTF ve OBJ için 16 MiB dosya sınırı kaldırıldı. PNG, JPEG ve WebP kullanılabilir. Model başına 32 MiB toplam gömülü doku sınırı, tek görsel seçiminde 16 megapiksel sınırı geçerlidir.

- Eski 300 bin köşe sınırı kaldırıldı. Boyut bellek ve grafik aygıtı kapasitesine bağlı. Kaydet sırasında gömülü dokular Textures klasörüne de çıkarılır. Dosya adı çakışırsa farklı içerik için numaralı kopya oluşturulur. Model içindeki renk dokusunun UV dönüşümünü almak için önceki sürümde eklenmiş modeli yeniden ata.

- MeshPart → Model yolunu yapıştır → Aç ile tam dosya yolunu kullanabilirsin. Windows klasör listesini hazırlarken editörde çalışabilirsin. Seçimi değiştirmek veya İptal düğmesi işlemin sonucunu yok sayar. Açık dosya penceresini ayrıca kapat.

## 2D ve 3D görünümü

Üst çubukta **2D** ile ekran arayüzünü tek başına düzenleyebilirsin. UI sekmesinden ScreenGui ve içine Frame ekle. Tuvalde seçip sürükle, boyutlandır ve cihaz önizlemesinde kontrol et. **3D** aynı sahneyi önceki kamera konumunda açar. Play her iki görünümde de dünyayı ve arayüzü birlikte çalıştırır. Görünüm seçimi proje verisini değiştirmez.

[Pixel Orchard ve C++ Canvas2D rehberi](2D.tr.md)
