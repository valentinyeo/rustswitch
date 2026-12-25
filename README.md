# zig-switch-rs

Lightweight keyboard-driven Windows window switcher, Edge bookmark finder, and Start Menu app launcher rewritten in Rust from Zig.

## Features (100% parity + improvements)

- **Zero keyboard hook (`WH_KEYBOARD_LL` banned):** Uses `RegisterHotKey` only:
  - `Ctrl+Space` opens directly in interactive search mode.
  - `Ctrl+Alt+Down` / `Ctrl+Alt+Up` cycles windows and activates on Ctrl/Alt release (short-lived timer runs only while cycling).
- **Three instant search modes:** Open windows (default), `b:` Edge bookmarks (full recursive JSON tree parser with Unicode support), and `s:` Start Menu `.lnk` launcher (deduplicated).
- **Keyboard shortcuts:** `Up`/`Down`, `Tab`/`Shift+Tab`, `Enter` activate, `Ctrl+Q` close window, `Space` in cycle mode drops to search, `Shift+Space` cycles mode, `Esc` dismiss.
- **Configurable:** Optional `%APPDATA%\zigswitch\config.ini` (`cluster_threshold`, `max_visible_rows`).

## Downloads

Pre-built `zigswitch-windows-x64.exe` and `SHA256SUMS.txt` are published on [GitHub Releases](https://github.com/valentinyeo/zig-switch-rs/releases).

## Verification

- Functional verification skill: `.claude/skills/verify-zig-switch/SKILL.md`
- Formal verification skill: `.claude/skills/formal-verify-zig-switch/SKILL.md`
