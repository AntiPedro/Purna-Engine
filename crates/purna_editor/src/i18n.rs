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
        "Properties" => "Özellikler",
        "Output" => "Çıktı",
        "Assets" => "Varlıklar",
        "Search" => "Ara",
        "Filter Properties (Ctrl+Shift+P)" => "Özellikleri süz (Ctrl+Shift+P)",
        "Insert Object" => "Nesne ekle",
        "No matching objects" => "Eşleşen nesne yok",
        "Reset to Default" => "Varsayılana dön",
        "Copy Value" => "Değeri kopyala",
        "Paste Value" => "Değeri yapıştır",
        "Appearance" => "Görünüş",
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
        _ => key,
    }
}
