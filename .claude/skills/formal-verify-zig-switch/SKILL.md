---
name: formal-verify-zig-switch
description: Property-based verification for zig-switch-rs window filtering, process clustering, selection bounds under arbitrary typing/navigation, Edge bookmark JSON parsing, and launcher deduplication.
---

# Formal Verification for zig-switch-rs

## Covered Properties

1. **Window filter soundness (`src/core/search.rs`):** Empty queries return every window index `0..len` in exact order; filtered indices are strictly ascending and always `< windows.len()`.
2. **Process clustering monotonicity (`compute_clusters`):** Every cluster satisfies `count >= threshold` and clusters are ordered descending by count.
3. **Overlay state bounds (`src/core/state.rs`):** Across arbitrary typing (`b:`, `s:`, arbitrary text) and wrap-around navigation, `selected` is always in bounds (`< filtered_indices.len()`) or `0` with `selected_target_index() == None` when empty.
4. **Bookmark JSON parser resilience (`src/core/bookmarks.rs`):** Arbitrary UTF-8 inputs never panic and never emit empty-URL bookmarks.
5. **Launcher deduplication (`dedupe_launch_items`):** Output contains strictly unique case-insensitive app names.

## Tool & Scope

- **Tool:** Rust `proptest` (512 generated traces per property) running directly against compiled Rust domain modules (`tests/formal_invariants.rs`).
- **Bounds & Exclusions:** Bounded to up to 25 windows and 20 navigation steps per trace. Does not model Win32 Z-order races between `EnumWindows` and `SetForegroundWindow`.

## How to Run

On GitHub Actions (never on shared VPS hosts):

```sh
cargo test --test formal_invariants
python3 .claude/skills/formal-verify-zig-switch/scripts/check-mutation.py
```

## Mutation Proof

`check-mutation.py` runs `cargo test --test formal_invariants --features break-invariant`, which causes `filter_windows` to emit an out-of-bounds index, proves the formal verifier FAILS, and confirms the unmutated build PASSES.

## Coverage Record

- Files: `src/core/search.rs`, `src/core/state.rs`, `src/core/bookmarks.rs`, `src/core/config.rs`
- Sync status: audited after rustfmt + clippy fixes (zero behavioral change)
