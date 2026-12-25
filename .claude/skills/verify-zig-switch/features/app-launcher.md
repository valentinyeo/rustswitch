# Start Menu Launcher

## Sub-features
- Scans user and system Start Menu `Programs` directories up to depth 3 for `.lnk` shortcuts
- Case-insensitive deduplication by display name
- Prefix `s:` filters apps and launches via `ShellExecuteW`

## How to get to it (user POV)
Press `Ctrl+Space`, type `s:terminal`, press Enter.

## Driving it with verify.py
`zigswitch --self-test` and `tests/formal_invariants.rs` verify case-insensitive deduplication and `s:` prefix routing (audited after rustfmt + clippy fixes).

## Gotchas
- Actual `.lnk` directory scanning and `ShellExecuteW` execution run on Windows.
