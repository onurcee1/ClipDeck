# Winget & ScoopInstaller/Extras Submission Guide

Before opening upstream PRs, test `ClipDeck-windows-x64.exe` from the latest GitHub Release locally on Windows:
- Launch, copy text/code/secret, confirm masking works (`[API_KEY_1]`, `[TCKN_1]`).
- Confirm password-manager blacklist & `Win+V` privacy flags block copies.
- Confirm close-to-tray + `Ctrl+Shift+V` restores window cleanly.
- Confirm `Enter` auto-pastes into the previous window and `Win+Shift+S` triggers OCR.

---

## 1. Personal Scoop Bucket (Already Live!)

No review required — users can install right now:

```powershell
scoop bucket add onurcee1 https://github.com/onurcee1/scoop-bucket
scoop install onurcee1/clipdeck
```

Manifest auto-updates every 6 hours (or manually via **Actions → Update ClipDeck Manifest → Run workflow**).

---

## 2. Microsoft Winget (`microsoft/winget-pkgs`)

Manifests are pre-generated with exact `v0.3.0` SHA256 in [`packaging/winget/`](winget/).

1. Install `wingetcreate` (official Microsoft tool):
   ```powershell
   winget install Microsoft.WingetCreate
   ```
2. Validate locally:
   ```powershell
   winget validate --manifest packaging\winget
   ```
3. Submit PR using your GitHub account:
   ```powershell
   wingetcreate submit packaging\winget
   ```
   *(Or fork `microsoft/winget-pkgs`, copy the 3 YAML files into `manifests/o/onurcee1/ClipDeck/0.3.0/`, and open a PR.)*

---

## 3. Official Scoop Extras (`ScoopInstaller/Extras`)

Manifest is ready in [`packaging/scoop/clipdeck.json`](scoop/clipdeck.json).

1. Fork `ScoopInstaller/Extras` and copy `packaging/scoop/clipdeck.json` → `bucket/clipdeck.json`.
2. Note: `ScoopInstaller/Extras` typically expects notable community usage (e.g., ~25–30+ GitHub stars) for new apps. Until then, users install seamlessly from `onurcee1/scoop-bucket`.
3. Open a PR titled `clipdeck: Add version 0.3.0`.
