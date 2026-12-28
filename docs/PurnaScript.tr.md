# Purna Script 0.1

Studio’da **Betik → Purna Script** düğmesi ServerScriptService altında bir betik açar. Play sırasında D ve A ile turuncu kutuyu hareket ettir. E ile başlangıç noktasına dön. Ekranda hareketi görmek için sahneye tıkla.

```text
#!purna
başla
    parça kutu
    konum kutu 8 4 0
    boyut kutu 3 3 3
    renk kutu 255 143 46
    sabitle kutu evet
son

güncelle
    basılı D
        hız kutu 6 0 0
    son
    basılı A
        hız kutu -6 0 0
    son
    basınca E
        konum kutu 8 4 0
        yaz "Kutu başlangıca döndü"
    son
son
```

İlk dolu satır `#!purna` olmalı. Bir satıra tek komut yaz. `//` ile başlayan yorum satırları yok sayılır. Her blok `son` ile kapanır. Ondalık sayılarda nokta kullan.

- **başla** bir kere çalışır. **parça** ad alanında harf, rakam ve alt çizgi kabul eder. İlk karakter harf olmalı.
- **güncelle** her oyun adımında çalışır. **basılı** tuş tutulurken, **basınca** ilk basışta çalışır. Harfler, rakamlar, Space, Enter, Tab, Backspace, LeftShift, LeftControl, Up, Down, Left ve Right desteklenir.
- **konum** ve **boyut** sırasıyla X, Y, Z değerleri alır. **renk** üç adet 0–255 RGB değeri alır. **sabitle** için evet veya hayır yaz.
- **hız** her güncellemede konuma saniye başına belirtilen hareketi ekler. Hareket doğrudan konuma uygulandığı için çarpışmada durması gereken karakterler için uygun değildir.
- **yaz** çift tırnak içindeki metni Çıktı'ya gönderir.

İlk sürüm Türkçe komutları gerçek C++20 kaynak koduna çevirir. Play ve dışa aktarım mevcut wasi-sdk yolunu kullanır. Projeye özgün Türkçe kaynak kaydedilir. Ayrı betiklerde C++ ve Purna Script birlikte kullanılabilir. Genel amaçlı değişkenler, fonksiyonlar ve modüller henüz yok. Tuşları ağ oyununda istemci tarafında oku.
