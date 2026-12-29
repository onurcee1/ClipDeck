# Contributing to ClipDeck

Contributions, bug reports, false-positive/negative secret-pattern samples, and platform parity PRs are welcome.

## Development Setup

1. Install stable Rust (`rustup`).
2. On Linux, install GUI/clipboard headers:
   ```bash
   sudo apt-get install -y libasound2-dev libudev-dev libwayland-dev libx11-dev \
     libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libssl-dev
   ```

## Checks Required Before Opening a PR

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
```

## Guidelines

- Keep ClipDeck **100% offline** — do not add network calls, telemetry, or update checkers that phone home.
- Keep dependencies lean and justify any new crate in your PR description.
- Never commit real secrets, tokens, IBANs, or ID numbers — use synthetic test values (e.g. `10000000146` for TCKN checksum tests).
- Preserve backwards compatibility for `history.json` using `#[serde(default)]` on new struct fields.
- Follow Conventional Commits (`feat:`, `fix:`, `docs:`, `chore:`, `refactor:`).

## Security Bugs

See [`SECURITY.md`](SECURITY.md) — do not file security bugs as public issues.
