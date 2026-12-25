---
name: verify-zig-switch
description: Drive the compiled zigswitch binary through doctor, hook-free checks, and isolated bookmarks/clustering/launcher self-tests on Linux and Windows CI runners.
---

# Verify zig-switch-rs

## Launch

Build the release binary on GitHub Actions (`ubuntu-latest` or `windows-latest`):

```sh
cargo build --release
```

Do not build locally on shared VPS hosts.

## Doctor

```sh
target/release/zigswitch --doctor
```

Expected: exit code `0`, stdout containing `ok version=` and `hook_free=true`.

## Drive

```sh
python3 .claude/skills/verify-zig-switch/scripts/verify.py --bin target/release/zigswitch
```

The harness generates a temporary Edge Bookmarks JSON fixture, invokes `zigswitch --version`, `--help`, `--doctor`, and `--self-test --bookmarks <fixture>`, checks source files for zero `WH_KEYBOARD_LL` references, and writes proof evidence.

## Evidence

Proof report is written to `artifacts/verify-evidence/verify-report.json`.

## Cleanup

Temporary bookmark fixtures are deleted in `finally`; `artifacts/verify-evidence/verify-report.json` persists.

## Helpers

- `.claude/skills/verify-zig-switch/scripts/verify.py`
- `.claude/skills/verify-zig-switch/features/README.md`
