# Purna Engine Studio kullanımı

## Proje

File → Open / Save As penceresinde `.purna` dosyasını seçin veya tam yolunu yazın. İlk kayıtta varsayılan konum çalışma dizinindeki `game.purna` dosyasıdır. Mevcut dosyaları yedekleyin. Örnekler File → Examples altındadır: Obby, Coin Rush, Gate Puzzle, Relay Run, Laser Dash ve Color Code. Açmadan önce bekleyen değişiklikleri kaydedin veya iptal edin.

## Sahne

- Sağ tuş + WASD/QE ile hareket, Shift ile hızlanma, orta tuş veya Alt + sol tuş ile orbit, tekerlek ile yakınlaşma. F veya Explorer çift tıklama seçilen parçayı çerçeveler.
- Home / Model → Part ve Explorer + menüsü kameranın ortasından sınır kutularına ışın gönderir. Boşlukta başlangıç noktası 15 stud ileride zemindir. Aynı yere eklenen bloklar dikey istiflenir. Ctrl+D seçili parçanın üstüne çoğaltır. Ctrl+C/V kaynak nesne mevcutken çalışır.
- Tıkla, Ctrl/Shift ile ekle, boş alanda sürükle. Move/Scale/Rotate eksen ucundan sürüklenir. Transform: normal hareket, Shift boyut, Ctrl dönüş. Birincil seçim düzenlenir. Ctrl+Z/Y sahne geçmişini, Delete silmeyi yönetir. Lock ve Anchor farklıdır: Anchor fizik gövdesini sabitler.
- View → FPS / GPU sayaçları çizim başvurularını, üçgenleri ve cihaz destekliyorsa GPU zamanlarını gösterir. MSAA 4× ve gölge seçimini ayrı ayrı değiştirin. PointLight ve SpotLight için Position, Color, Range ve Brightness alanlarını kullanın. Sahne başına ilk sekiz etkin yerel ışık değerlendirilir.

![Yerel ışıklar](screenshots/final-lights.png)

## Luau

Script, LocalScript veya ModuleScript üzerine çift tıklayın. Avatar sekmesinden başlangıç modüllerine ulaşılır. Satır kenarından kod katlanır. Ctrl+Space öneri, oklar seçim, Tab/Enter kabul, Ctrl+F bul ve tümünü değiştir, Ctrl+/ yorum, Ctrl+D satır çoğaltma. Tanı yaklaşık 400 ms sonra editörde belirir; tamamlanmamış dizge ve EOF iletileri gizlenir. Komut çubuğu edit sahnesini değiştirir; yalnızca güvendiğiniz kodu çalıştırın.

![Kaynak](screenshots/final-script.png)

## Play

Test oyuncuyu SpawnLocation üzerinde başlatır. Run yalnız sunucu, Play Here merkez ışınına göre oyuncu başlatır. WASD/oklar, Space, sağ fare sürükleme, Shift ve Ctrl girişleri Luau tarafına aktarılır. Avatar → Rig settings hız ve zıplama başlangıç değerlerini değiştirir. Pause ile duraklatın, Play ile sürdürün. Stop öncesindeki canlı değişiklikler kaydedilmez. Output bağlam filtresi Studio, Client ve Server iletilerini ayırır.

## Doğrulama

Depo kökünde release `purna_editor --screenshot docs/screenshots/local.png home` kullanın. Diğer kipler: script, insert, stats, msaa, gizmo, lights, play, coin, bench. `bench` sabit sahnede beş ısınma ve on ölçüm karesi kullanır. CPU Vulkan sonucu gerçek ekran kartı ölçümü değildir. `purna example 1 Coin.purna` yeni bir örnek dosyası yazar. `purna build Coin.purna Coin.exe` Windows oynatıcısı üzerinde tek dosya paketler. Paketli çalıştırılabilir dosyada `--check` kısa simülasyon, `--smoke` üç pencere karesi çalıştırır.
