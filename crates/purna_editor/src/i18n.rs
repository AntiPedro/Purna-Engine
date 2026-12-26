use std::sync::atomic::{AtomicBool, Ordering};
static TURKISH: AtomicBool = AtomicBool::new(false);
fn path() -> std::path::PathBuf {
    super::session::path().with_file_name("language.txt")
}
pub fn restore() {
    TURKISH.store(
        std::fs::read_to_string(path()).is_ok_and(|s| s == "tr"),
        Ordering::Relaxed,
    );
}
pub fn menu(ui: &mut egui::Ui) {
    ui.menu_button("Language / Dil", |ui| {
        for (label, on) in [("English", false), ("Türkçe", true)] {
            if ui
                .selectable_label(TURKISH.load(Ordering::Relaxed) == on, label)
                .clicked()
            {
                TURKISH.store(on, Ordering::Relaxed);
                let dest = path();
                if let Some(parent) = dest.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Err(e) = std::fs::write(dest, if on { "tr" } else { "en" }) {
                    eprintln!("Language: {e}");
                }
                ui.close_menu()
            }
        }
    });
}
pub fn tr(key: &str) -> &str {
    if !TURKISH.load(Ordering::Relaxed) {
        return key;
    }
    match key {
        "AI Assistant" => "Yapay Zekâ Asistanı",
        "Assistant settings" => "Asistan ayarları",
        "Provider" => "Sağlayıcı",
        "Model ID" => "Model kimliği",
        "Refresh models" => "Modelleri yenile",
        "Base URL" => "Temel adres",
        "Extra header" => "Ek başlık",
        "API key" => "API anahtarı",
        "Temperature" => "Sıcaklık",
        "Max tokens" => "Token sınırı",
        "Stream" => "Akış",
        "Scene tools" => "Sahne araçları",
        "Send" => "Gönder",
        "Clear chat" => "Sohbeti temizle",
        "Run and share results" => "Çalıştır ve sonuçları paylaş",
        "Scene changed" => "Sahne değişti",
        "Saved locally" => "Yerel olarak kaydedildi",
        "Save failed" => "Kayıt başarısız",
        "Review actions" => "İşlemleri incele",
        "Ask about your scene" => "Sahnen hakkında sor",
        "Read access may share scripts and Output." => {
            "Okuma işlemleri betikleri ve Çıktı verilerini paylaşabilir."
        }
        "Partial" => "Kısmi",
        "Full" => "Tam",
        "Placeholder" => "Yer tutucu",
        "Save" => "Kaydet",
        "Save As" => "Farklı kaydet",
        "Open" => "Aç",
        "Open project" => "Proje aç",
        "Discard" => "Kaydetme",
        "Cancel" => "İptal",
        "Unsaved changes will be lost." => "Kaydedilmeyen değişiklikler kaybolacak.",
        "That project already exists. Press Save again to replace it." => {
            "Bu proje zaten var. Üzerine yazmak için Kaydet'e yeniden basın."
        }
        "Play" => "Oynat",
        "Run" => "Çalıştır",
        "Stop" => "Durdur",
        "Pause" => "Duraklat",
        "Resume" => "Sürdür",
        "Select" => "Seç",
        "Move" => "Taşı",
        "Scale" => "Boyut",
        "Rotate" => "Döndür",
        "Group" => "Grupla",
        "Ungroup" => "Grubu çöz",
        "Delete" => "Sil",
        "Duplicate" => "Çoğalt",
        "Lock" => "Kilitle",
        "Anchor" => "Sabitle",
        "Copy" => "Kopyala",
        "Paste" => "Yapıştır",
        "File" => "Dosya",
        "Edit" => "Düzenle",
        "View" => "Görünüm",
        "Window" => "Pencere",
        "Home" => "Giriş",
        "Script" => "Betik",
        "New" => "Yeni",
        "Open…" => "Aç…",
        "Save As…" => "Farklı kaydet…",
        "Save   Ctrl+S" => "Kaydet   Ctrl+S",
        "Exit" => "Çıkış",
        "Examples" => "Örnekler",
        "Command Bar" => "Komut çubuğu",
        "Grid" => "Izgara",
        "Disable shadows" => "Gölgeleri kapat",
        "Run Benchmark" => "Performans testi",
        "Reset layout" => "Düzeni sıfırla",
        "Explorer" => "Gezgin",
        "Reflectance" => "Yansıma",
        "ReflectionRoughness" => "Yüzey pürüzlülüğü",
        "EnvironmentSpecularScale" => "Ortam yansıma gücü",
        "Fullscreen · Esc to return" => "Tam ekran · Esc ile dön",
        "Terrain brush" => "Arazi fırçası",
        "Sculpt" => "Yükselt",
        "Carve" => "Kaz",
        "Paint terrain" => "Araziyi boya",
        "Recover project" => "Projeyi kurtar",
        "No recovery copies" => "Kurtarma kopyası yok",
        "Move key here" => "Kareyi buraya taşı",
        "Copy key here" => "Kareyi buraya kopyala",
        "Key locked or time occupied" => "Kare kilitli veya bu zamanda başka bir kare var",
        "Check curve syntax in Properties" => "Özellikler bölümündeki eğri biçimini kontrol et",
        "Add curve key" => "Eğriye nokta ekle",
        "SizeCurve" => "Boyut eğrisi",
        "TransparencyCurve" => "Saydamlık eğrisi",
        "ColorCurve" => "Renk eğrisi",
        "Pose editor" => "Poz düzenleyici",
        "Record transform" => "Dönüşümü kaydet",
        "Apply pose" => "Pozu uygula",
        "Surface finish" => "Yüzey tipi",
        "Matte" => "Mat",
        "Satin" => "Saten",
        "Polished" => "Parlak",
        "Mirror" => "Ayna",
        "Insert a polished, anchored panel" => "Sabit, yansıtıcı bir panel ekle",
        "Properties" => "Özellikler",
        "Shared properties" => "Ortak özellikler",
        "Rendering" => "Görüntü",
        "Select an object in Explorer or the viewport." => "Gezgin veya sahneden bir nesne seç.",
        "Output" => "Çıktı",
        "Assets" => "Varlıklar",
        "Search" => "Ara",
        "Filter Properties (Ctrl+Shift+P)" => "Özellikleri süz (Ctrl+Shift+P)",
        "Insert Object" => "Nesne ekle",
        "No matching objects" => "Eşleşen nesne yok",
        "Reset to Default" => "Varsayılana dön",
        "Copy Value" => "Değeri kopyala",
        "Paste Value" => "Değeri yapıştır",
        "Appearance" => "Görünüm",
        "Dark" => "Koyu",
        "Light" => "Açık",
        "Data" => "Veri",
        "Transform" => "Dönüşüm",
        "Behavior" => "Davranış",
        "Physics" => "Fizik",
        "Permissions" => "İzinler",
        "Scripts" => "Betikler",
        "Other" => "Diğer",
        "Parts" => "Parçalar",
        "Character" => "Karakter",
        "Lighting" => "Aydınlatma",
        "Values" => "Değerler",
        "Empty" => "Boş",
        "Flat Terrain" => "Düz arazi",
        "Baseplate" => "Taban",
        "Classic Baseplate" => "Klasik taban",
        "No model selected" => "Model seçilmedi",
        "Thinking…" => "Düşünüyor…",
        "Describe what you want to build, fix or understand." => {
            "Ne yapmak, düzeltmek ya da anlamak istediğini anlat."
        }
        "Add a spinning platform" => "Dönen bir platform ekle",
        "Explain the selected script" => "Seçili betiği açıkla",
        "Find problems in my scene" => "Sahnemdeki sorunları bul",
        "Model" => "Model",
        "Avatar" => "Avatar",
        "Editing" => "Düzenleniyor",
        "Running" => "Çalışıyor",
        _ => key,
    }
}
