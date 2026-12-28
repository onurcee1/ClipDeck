# ClipDeck

**Ultra-light native Rust clipboard manager & local secret shield — a fast, private replacement for `Win+V`.**

Zero Electron. Zero cloud. Zero telemetry. Single native binary (~5–8 MB) built with **Rust + `eframe`/`egui` + `arboard`**.

> **Türkçe özet:** Windows `Win+V` yerine geçen, **%100 yerel, sıfır sunucu, ultra-hafif Rust** pano yöneticisi ve gizli bilgi kalkanı. Anlık arama (`Ctrl+F`), sabitleme, kod/JSON/link algılama, **API key / JWT / DB URL / IBAN / TCKN (mod-10/11 doğrulamalı) otomatik maskeleme**, **Sistem / Açık / Koyu** tema ve **EN / TR** arayüz içerir.

---

## Features

- **Persistent Local History:** Saved atomically to your OS data folder (`%LOCALAPPDATA%\onurcee1\ClipDeck\data\history.json` on Windows) — survives reboots.
- **Automatic Deduplication:** Re-copying an item bumps it to the top and increments its `×N` counter instead of flooding your list.
- **Smart Categories & Instant Search (`Ctrl+F` / `Ctrl+K`):** Filter by `All`, `Pinned`, `Code`, `Links`, `Secrets`, or `Text`.
- **Built-In Secret & PII Shield (100% Local):**
  - Detects **OpenAI / Anthropic / GitHub / AWS / Stripe / Slack / Google** API keys, **JWT**s, **PEM private keys**, **DB URLs with passwords**, **Emails**, **IBANs**, and **Turkish TCKN** (official mod-10/mod-11 checksum validation).
  - Auto-masks previews (`[API_KEY_1]`, `[IBAN_1]`, `[TCKN_1]`) with a **Reveal** toggle.
  - One-click **Copy Masked** so you can paste logs/code safely into ChatGPT, Claude, Gemini, Slack, or Jira.
  - Optional **"Skip secrets"** toggle in Settings to avoid storing sensitive clips altogether.
- **One-Click Transforms:** `Copy Original`, `Copy Masked`, `Plain Text` (strips extra line breaks/whitespace), and `Pretty JSON` (when valid JSON is detected).
- **System / Light / Dark Theme + EN / TR UI:** Adapts automatically to your OS theme or switch in one click.
- **Zero Feedback Loops:** Self-written clipboard transforms won't re-trigger duplicate captures.

---

## Download

Grab the latest pre-built binary from [GitHub Releases](https://github.com/onurcee1/ClipDeck/releases/latest) (compiled automatically by GitHub Actions):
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

---

## Privacy

ClipDeck makes **zero network requests**, includes **no analytics or telemetry**, and stores everything strictly on your local disk. Pair it with [TokenBar](https://github.com/onurcee1/TokenBar) for an all-local AI power workflow.

## License

MIT — see [LICENSE](LICENSE).
