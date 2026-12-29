# Security Policy

## Supported Versions

| Version | Supported |
| --- | :---: |
| `0.3.x` | Yes |
| `< 0.3.0` | No (please upgrade) |

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities (secret-detection bypasses, privacy-flag bypasses, path traversal, or memory-safety bugs).

Instead, report privately via **GitHub Security Advisories**:
1. Open the [Security tab](https://github.com/onurcee1/ClipDeck/security/advisories) of this repository.
2. Click **Report a vulnerability**.
3. Include steps to reproduce, OS/version, and minimal proof-of-concept input (use synthetic tokens — never share real API keys or personal IDs).

You can expect an initial acknowledgement within a reasonable best-effort window, and a fix + advisory note once confirmed.

## Scope & Threat Model

Before reporting expected design limitations, please review [`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md).
