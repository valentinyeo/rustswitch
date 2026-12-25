# Fuzzy Search & Process Clustering

## Sub-features
- Case-insensitive Unicode substring matching against window title and executable name
- Process clustering grouping apps meeting `cluster_threshold` (default 3) sorted by count descending
- Tab / Shift+Tab / Up / Down wrap-around selection with viewport scrolling

## How to get to it (user POV)
Type any fragment of a window title or process name in the overlay to filter instantly.

## Driving it with verify.py
`zigswitch --self-test` verifies clustering and search filtering end-to-end; `tests/formal_invariants.rs` property-tests 512 random search/navigation traces.

## Gotchas
- Prefix `b:` or `s:` switches effective mode and strips the 2-char prefix before filtering.
