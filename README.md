# ClipDeck

**Ultra-light native Rust clipboard manager, screenshot history & local secret shield — a fast, private replacement for `Win+V`.**

Zero Electron. Zero cloud. Zero telemetry. Single portable native binary built with **Rust + `eframe`/`egui` + `arboard` + `tray-icon` + `global-hotkey`**.

> **Türkçe özet:** Windows `Win+V` yerine geçen, **%100 yerel, sunucusuz, ultra-hafif Rust** pano yöneticisi ve gizli bilgi kalkanı. **Sistem tepsisi + global `Ctrl+Shift+V` kısayolu**, **`Win+Shift+S` ekran görüntüsü geçmişi**, **renkli kod & gizli anahtar vurgulama**, **yerinde düzenleme**, **12 akıllı metin dönüşümü**, **klavyeyle tam kontrol (`↑↓ Enter Ctrl+P Del`)**, **API key / JWT / DB URL / IBAN / TCKN maskeleme**, **Windows otomatik başlatma**, **JSON yedek**, **Sistem / Açık / Koyu** tema ve **EN / TR** arayüz içerir.

---

## What's New in v0.2.0

- **System Tray & Close-to-Tray (Windows):** Clicking `X` keeps ClipDeck quietly capturing in the background next to the clock (`Open`, `Pause / Resume`, `Quit`).
- **Global Hotkey (Windows):** Press **`Ctrl+Shift+V`** (auto-falls back to **`Alt+Shift+V`**) from any app to summon ClipDeck and focus search immediately.
- **Screenshot & Image History:** Captures copied RGBA images & `Win+Shift+S` screenshots as lossless PNGs, shows crisp thumbnails + full preview, **`Copy Image`** and **`Save PNG to Downloads`**.
- **Native System Typography:** Automatically loads Windows `Segoe UI` + `Cascadia Mono`/`Consolas` (or Linux Equivalents) for razor-sharp rendering including Turkish characters (`ğüşıöçİ`).
- **Inline Syntax & Secret Highlighting + Edit Mode:** Color-coded code/JSON, highlighted `[API_KEY_1]` placeholders and revealed secrets, plus **`Edit` → `Save Edit`** directly inside the viewer.
- **12 Smart One-Click Transforms:** `Pretty JSON`, `Minify JSON`, `Base64 Enc/Dec`, `URL Enc/Dec`, `Plain`, `Strip MD`, `UPPER`/`lower` (Turkish-aware `i↔İ`/`I↔ı`), `Sort`, `Dedupe`.
- **Full Keyboard Control:** `↑`/`↓` navigate, `Enter` copy (masked if secret), `Shift+Enter` copy raw, `Ctrl+P` pin/unpin, `Del` delete, `Ctrl+F`/`Ctrl+K` search, `Esc` clear/hide.
- **Auto-Start & JSON Backups:** Optional Windows login auto-start (`HKCU\...\Run`), plus `Export Backup JSON` / `Import Latest Backup` in Downloads.

---

## Download

Grab the latest binary from [GitHub Releases](https://github.com/onurcee1/ClipDeck/releases/latest) (compiled automatically by GitHub Actions):
- **Windows:** `ClipDeck-windows-x64.exe` (single portable executable — no installer required)
- **Linux:** `ClipDeck-linux-x64`

---

## Build From Source

```bash
git clone https://github.com/onurcee1/ClipDeck.git
cd ClipDeck
cargo test
cargo run --release
```

On Ubuntu/Debian, install window & clipboard headers first:
```bash
sudo apt-get install -y libasound2-dev libudev-dev libwayland-dev libx11-dev libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libssl-dev
```

## Privacy

ClipDeck makes **zero network requests**, includes **no analytics or telemetry**, and stores history & screenshots strictly on your local disk. Pair it with [TokenBar](https://github.com/onurcee1/TokenBar) for an all-local AI power workflow.

## License

MIT — see [LICENSE](LICENSE).
