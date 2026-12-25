# İlk oyunun — Hedefe ulaş

Sahneye bir hedef koyacaksın. Oyuncu hedefe dokununca hedef yeşile dönecek ve Output'ta kazanma mesajı görünecek.

## 1. Dünyayı kur

1. **File → New → Empty World** seç. Bu şablonda zemin ve doğma noktası hazırdır.
2. **Home → Part** ile bir parça ekle. Explorer'da seçip **F2** ile adını tam olarak **Hedef** yap.
3. Properties'te **Anchored** ve **CanTouch** açık olsun. **Position** değerini (0, 2, -12), **Size** değerini (5, 4, 1) yap. Hedefi kırmızıya boya.
4. Parçayı seçip **F** ile yakından gör. **Move**, **Rotate** ve **Scale** araçlarında renkli eksenleri sürükle. Adımlı hareket için Home'da mesafeyi 1 stud, dönüşü 15° yapıp iki anahtarı da aç. **Ctrl+Z** geri alır, **Ctrl+Y** yineler.
5. İstersen **Part** ile birkaç engel ekle. Explorer'da Ctrl ile birden fazlasını seçip Properties'te **Anchored** değerini birlikte değiştir. Engelleri geçebileceğin kadar boşluk bırak.

## 2. Kazanma koşulunu C++ ile yaz

**Script → C++ Script** seç. Explorer'da **ServerScriptService → CppScript** üzerine çift tıkla. Hazır kodun tamamını aşağıdaki C++20 koduyla değiştir.

```cpp
// C++
#include <Purna.hpp>

void Start() {
    Instance hedef = purna::workspace().FindFirstChild("Hedef");
    if (!hedef) {
        std::cout << "Workspace icinde Hedef bulunamadi" << std::endl;
        return;
    }
    hedef.Connect("Touched", [hedef](Instance diger) {
        if (!diger || diger.Name() != "HumanoidRootPart") return;
        hedef["Color"] = Color3(0.1f, 0.9f, 0.3f);
        std::cout << "Kazandin!" << std::endl;
    });
}

void Update(float) {}
```

## 3. Oyna, kaydet ve yeniden aç

**Test** modunda **Play** düğmesine bas. İlk C++ derlemesi için wasi-sdk gerekebilir. İndirme durumunu Output'tan izle. Derleyici hata verirse Output'taki dosya ve satır bağlantısına tıkla, hatayı düzelt ve yeniden Play'e bas.

WASD ile hareket et, Space ile zıpla. Hedefe yürüdüğünde renk değişmeli. Mesaj gelmezse hedefin doğrudan Workspace altında olduğunu, adını ve CanTouch değerini kontrol et. **Stop** ile düzenlemeye dönünce hedef yeniden kırmızı olmalı.

**File → Save As** ile yeni bir klasöre **Hedef.purna** olarak kaydet. **File → Open** ile dosyayı aç ve tekrar oyna. Sonraki değişikliklerde **Ctrl+S** kullan.

## 4. Oyunu paylaş

Stop'a basıp kaydet. **File → Export Game** seç. Editörle aynı klasörde Windows'ta **purna.exe**, diğer sistemlerde **purna** bulunmalı. Output'ta bildirilen dosya yolunu aç. Windows'ta ilk çıktı **Hedef.exe** olur. Önceden aynı adlı çıktı varsa sayı eklenir.

Oyunu editörü kapattıktan sonra çalıştır. Paket sahneyi ve derlenmiş C++ modüllerini içerir. Harici ses ve resimleri de aynı göreli yollarla oyunla birlikte gönder. **Coin Run** şablonunda coin.wav, hurt.wav ve win.wav dosyalarını oyunun yanında tut. Sesleri denemek için bir para topla, Pause'a bas ve Play ile sürdür.
