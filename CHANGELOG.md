# Changelog

All notable changes to **ClipDeck** are documented in this file.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/).

## [Unreleased]
### Added
- Governance documentation: `SECURITY.md`, `CONTRIBUTING.md`, `docs/THREAT_MODEL.md`, `CHANGELOG.md`.
- GitHub Issue & PR templates and weekly Dependabot updates (`cargo` + `github-actions`).
- Hardened CI (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`) and per-platform `SHA256SUMS-*.txt` release assets.

## [0.3.0] - 2026-12-29
### Added
- Password-manager application blacklist (12 built-in apps + customizable list in Settings).
- Native respect for Windows clipboard privacy formats (`ExcludeClipboardContentFromMonitorProcessing` and `CanIncludeInClipboardHistory = 0`).
- `GetClipboardSequenceNumber()` fast-path to avoid redundant idle clipboard reads.
- Auto-paste (`Enter` / `Paste`) back into the previous foreground window via `SendInput`, with Shift-release handling for `Shift+Enter` raw paste.
- Offline background OCR for screenshots via Windows 10/11 built-in `Windows.Media.Ocr.OcrEngine`, making screenshot text searchable.
- Ready-to-submit Scoop and Winget packaging manifests in `packaging/`.

### Fixed
- Cleared cached GPU textures (`texture_cache`) when deleting or clearing image entries.
- Ignored global `Enter` paste shortcut while Settings view is open.

## [0.2.0] - 2026-12-29
### Added
- Native OS font loading (`Segoe UI` / `CascadiaMono` / `Consolas` + Linux/macOS fallbacks).
- Full keyboard navigation (`↑↓`, `Enter`, `Shift+Enter`, `Ctrl+P`, `Del`, `Ctrl+F`/`Ctrl+K`, `Esc`).
- Inline syntax and secret/placeholder highlighting (`LayoutJob`).
- Inline clip editor (`Edit` → `Save Edit`).
- Screenshot/PNG clipboard history with thumbnails, full preview, `Copy Image`, and `Save PNG`.
- Windows system tray icon, close-to-tray mode, global hotkey (`Ctrl+Shift+V` / `Alt+Shift+V`), and optional Windows auto-start.
- 12 smart text transforms (JSON pretty/minify, Base64, URL, Plain, Strip MD, Turkish-aware `UPPER`/`lower`, Sort, Dedupe).
- Local JSON backup export/import.

### Fixed
- Guarded `Esc` hide-to-tray shortcut and tray toggle strictly to Windows (`cfg!(target_os = "windows")`).

## [0.1.0] - 2026-12-28
### Added
- Initial cross-platform native Rust (`eframe 0.31.1`) clipboard manager.
- Local secret/PII detection & stable indexed placeholder masking (API keys, JWT, Private Keys, DB URLs, IBAN, Email, checksum-validated TCKN).
- System/Light/Dark themes and bilingual `EN`/`TR` UI.
