# Purna Engine Studio

`.purna` proje biçimini kullanan yerel Rust editörü. Hedef Windows x86_64, önce DX12, ardından Vulkan. Bu sürümün yerel doğrulaması Linux üzerinde CPU Vulkan ile yapıldı; Windows sonucu değildir.

![Oyun](docs/screenshots/final-coin.png)

## Kurulum

Rust 1.93, Windows SDK ve Visual Studio x64 C++ derleme araçları gerekir. Luau kaynak koddan derlenir.

```sh
cargo build --locked --release -p purna_editor -p purna
cargo test --workspace
cargo run --release -p purna_editor
```

File → Examples ile altı şablondan birini açın. Save As ile farklı bir dosyaya kaydedin. Yalnız güvendiğiniz projelerde Play kullanın. Ctrl+S açık dosyaya yazar. Editörsüz oynatmak için Windows üzerinde `target/release/purna.exe build Coin.purna Coin.exe` çalıştırın; hedef dosya mevcut olmamalı. Komut başka bir işletim sistemi için çapraz derleme yapmaz.

[Kullanım](docs/Studio.tr.md) · [Testler ve açıklar](PROGRESS.md) · [Yol haritası](ROADMAP.md)
