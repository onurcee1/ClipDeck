# Threat Model — ClipDeck

ClipDeck is designed as a **privacy-first, offline local clipboard manager** to reduce accidental secret leakage when pasting into chats, AI prompts, tickets, and docs — and to avoid sending clipboard history to third-party servers.

---

## Assets Protected

1. **Outbound clipboard pastes:** Preventing raw API keys, JWTs, private keys, DB URLs, IBANs, Emails, and Turkish ID numbers (`TCKN`) from being pasted unintentionally into external apps.
2. **Password-manager copies (Windows):** Avoiding recording copies originating from known password managers or carrying Windows privacy opt-out flags.
3. **Network isolation:** Keeping all clipboard text and screenshots strictly on the local machine (zero telemetry, zero HTTP clients).

## What ClipDeck Protects Against

- **Accidental leakage into AI/chat/docs** via automatic secret detection and indexed placeholder masking (`[API_KEY_1]`, `[EMAIL_1]`, `[TCKN_1]`).
- **Cloud clipboard sync / telemetry exposure** because ClipDeck never makes outbound network requests.
- **Unwanted capture from password managers (Windows)** via executable-name blacklisting (`GetClipboardOwner` / fallback `GetForegroundWindow`) and honoring `ExcludeClipboardContentFromMonitorProcessing` + `CanIncludeInClipboardHistory = 0`.
- **Path traversal on image paths:** Stored image filenames reject `..`, `/`, and `\`.

## What ClipDeck Does NOT Currently Protect Against

Being explicit about boundaries matters:

1. **Local disk compromise / plaintext history:**
   - `history.json` and `images/*.png` are currently stored **unencrypted** under the user's local app data directory. If an attacker or malware reads your user profile (or unencrypted backups), saved clips are readable in plaintext.
   - *Mitigation today:* Enable **"Never save clips containing secrets/PII"** in Settings, keep password-manager blacklisting enabled, or use OS full-disk encryption (BitLocker / LUKS).
   - *Planned:* Optional AES-256-GCM at-rest encryption for history/secrets.
2. **Malware, keyloggers, or compromised host OS:** ClipDeck runs in standard user space; a local admin, debugger, or malicious process can inspect memory, clipboard events, or screen output directly.
3. **100% secret-pattern recall:** Regex + checksum detectors catch common formats, not arbitrary custom passwords, short passphrases, or novel token prefixes. Treat masking as a safety net, not a guarantee.
4. **Windows `GetClipboardOwner` spoofing / dropped ownership:** Some apps clear ownership right after copying or delegate through a helper process; ClipDeck falls back to `GetForegroundWindow`, which may not always match the source app if you switched windows within the ~350 ms poll window.
5. **Non-Windows parity:** System tray, global hotkey, `Win+V` privacy flags, password-manager process blacklisting, auto-paste, and OCR are currently Windows-only.

## Reporting Gaps

If you spot a detection bypass, privacy-flag bug, or path-handling defect, please follow [`../SECURITY.md`](../SECURITY.md).
