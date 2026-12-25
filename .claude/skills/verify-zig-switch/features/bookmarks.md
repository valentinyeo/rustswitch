# Edge Bookmarks

## Sub-features
- Full recursive JSON tree parser for Chromium/Edge `Bookmarks` file
- Prefix `b:` searches bookmark names and URLs, Enter opens in Microsoft Edge

## How to get to it (user POV)
Press `Ctrl+Space`, type `b:docs`, press Enter.

## Driving it with verify.py
`verify.py` writes a nested Edge Bookmarks JSON fixture and passes `--bookmarks <fixture>` to `zigswitch --self-test`, verifying parsed bookmark count and `b:` prefix filtering.

## Gotchas
- Missing Edge Bookmarks file gracefully produces an empty list without crashing.
