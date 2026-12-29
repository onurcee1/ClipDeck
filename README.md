# ClipDeck

**Ultra-light native Rust clipboard manager with password-manager blocking, Win+V privacy-flag respect, auto-paste, offline Windows OCR, screenshot history & local secret/PII masking.**

[![CI](https://github.com/onurcee1/ClipDeck/actions/workflows/ci.yml/badge.svg)](https://github.com/onurcee1/ClipDeck/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/onurcee1/ClipDeck?color=10b981)](https://github.com/onurcee1/ClipDeck/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

> **100% offline · zero telemetry · zero accounts · no network requests · ~5.5 MB single native executable.**

<!-- Add a real screenshot here once captured: ![ClipDeck Screenshot](docs/screenshot.png) -->

---

## Features (v0.3.0)

| Area | What you get |
| --- | --- |
| **Secret & PII Shield** | Detects API keys (`sk-`, `ghp_`, `AKIA`, `AIza`, Stripe, Slack), JWTs, Private Keys, DB URLs, IBANs, Emails, and checksum-validated Turkish ID numbers (`TCKN`). Masks them as stable indexed placeholders (`[API_KEY_1]`, `[TCKN_1]`) for safe AI/chat pasting. |
| **Password-Manager Blacklist** | Ignores clipboard copies from `KeePass`, `KeePassXC`, `Bitwarden`, `1Password`, `LastPass`, `Dashlane`, `Enpass`, `Proton Pass`, `RoboForm`, `NordPass`, `Keeper`, `Authy` — plus your own custom app list in Settings. |
| **Win+V Privacy Flags** | Honors Windows `ExcludeClipboardContentFromMonitorProcessing` and `CanIncludeInClipboardHistory = 0` flags natively. |
| **Auto-Paste (`Enter`)** | Remembers the previous active window, copies the selected clip, hides ClipDeck, restores focus, and sends `Ctrl+V` (real `Win+V` feel). `Shift+Enter` pastes raw/unmasked text safely. |
| **Offline Windows OCR** | Uses Windows 10/11's built-in `Windows.Media.Ocr.OcrEngine` (zero ML model download, zero cloud) to extract searchable text from captured screenshots in the background. |
| **Screenshot History** | Captures copied images / `Win+Shift+S` snippets as PNG files with thumbnails, full preview, `Paste Image`, `Copy Only`, `Save PNG`, and orphan-image cleanup. |
| **Syntax Highlight & Inline Edit** | Highlights code/JSON keywords, strings, numbers, comments, masked placeholders, and live revealed secrets; edit any text clip in place. |
| **System Tray & Global Hotkey** | Native Windows tray icon, close-to-tray background mode, `Ctrl+Shift+V` (fallback `Alt+Shift+V`), and optional Windows auto-start (`HKCU\...\Run\ClipDeck`). |
| **12 Smart Transforms** | `Pretty JSON`, `Minify JSON`, `Base64 Enc/Dec`, `URL Enc/Dec`, `Plain`, `Strip MD`, Turkish-aware `UPPER` / `lower`, `Sort`, `Dedupe`. |
| **Backup & Bilingual UI** | Export/import local JSON backups, System / Light / Dark themes, English & Turkish (`EN` / `TR`). |

---

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+Shift+V` | Show ClipDeck from anywhere (Windows, fallback `Alt+Shift+V`) |
| `↑` / `↓` | Select previous / next clip |
| `Enter` | Paste selected clip into previous window (masked if secrets detected) |
| `Shift+Enter` | Paste raw / unmasked clip |
| `Ctrl+F` / `Ctrl+K` | Focus search (matches text, tags, and screenshot OCR text) |
| `Ctrl+P` | Pin / unpin selected clip |
| `Delete` | Delete selected clip |
| `Esc` | Exit edit → clear search → close settings → hide to tray |

---

## Install

### Scoop (One Command — Windows)
```powershell
scoop bucket add onurcee1 https://github.com/onurcee1/scoop-bucket
scoop install onurcee1/clipdeck
```
Update anytime with `scoop update clipdeck`.

### Download Binary
Grab the latest standalone binary from **[Releases](https://github.com/onurcee1/ClipDeck/releases/latest)**:
- **Windows (x64):** `ClipDeck-windows-x64.exe`
- **Linux (x64):** `ClipDeck-linux-x64` (`chmod +x ClipDeck-linux-x64 && ./ClipDeck-linux-x64`)

> **Windows SmartScreen note:** Unsigned open-source binaries may show *"Windows protected your PC"* on first launch. Click **More info → Run anyway** (or verify the release `SHA256` hash).

### Winget & Upstream Packaging
Ready-to-submit manifests and checklist are included in [`packaging/`](packaging/):
- **Scoop Bucket:** https://github.com/onurcee1/scoop-bucket
- **Winget Manifests:** [`packaging/winget/`](packaging/winget/)
- **Submission Checklist:** [`packaging/SUBMISSION_GUIDE.md`](packaging/SUBMISSION_GUIDE.md)

### Build from Source
```bash
cargo test
cargo build --release
```
On Linux, install GUI/clipboard dev headers first:
```bash
sudo apt-get install -y libasound2-dev libudev-dev libwayland-dev libx11-dev \
  libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libssl-dev
```

---

## Data Storage & Privacy

- All data lives locally on your machine:
  - **Windows:** `%LOCALAPPDATA%\onurcee1\ClipDeck\data\history.json` & `images\`
  - **Linux:** `~/.local/share/clipdeck/history.json` & `images/`
- Zero outbound HTTP calls, zero analytics, zero crash reporters.
- Older `v0.1.0` / `v0.2.0` `history.json` files upgrade automatically via `#[serde(default)]`.

---

## Platform Support Notes

| Feature | Windows 10/11 | Linux |
| --- | :---: | :---: |
| Text, Code, Link, Secret Shield, Edit & 12 Transforms | Yes | Yes |
| Screenshot / PNG Clipboard History & Thumbnails | Yes | Yes |
| System Tray, Global Hotkey & Close-to-Tray | Yes | Planned |
| Auto-Start, Auto-Paste (`Ctrl+V`), App Blacklist & Win+V Flags | Yes | Planned |
| Offline Built-in OCR (`Windows.Media.Ocr`) | Yes | — |

## Documentation & Security

- [`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md) — what ClipDeck protects against (and explicit non-goals)
- [`SECURITY.md`](SECURITY.md) — private vulnerability reporting
- [`CHANGELOG.md`](CHANGELOG.md) — version history
- [`CONTRIBUTING.md`](CONTRIBUTING.md) — local dev checks (`fmt`, `clippy`, `test`)

## License
MIT © [onurcee1](https://github.com/onurcee1)
