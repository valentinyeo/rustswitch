# Hook-Free Window Switching

## Sub-features
- `Ctrl+Space` opens search overlay; `Ctrl+Alt+Down`/`Up` cycles windows with release-to-activate timer only while visible
- `IsIconic` restore before `SetForegroundWindow`, `Ctrl+Q` sends `WM_CLOSE`
- Zero `WH_KEYBOARD_LL` keyboard hooks

## How to get to it (user POV)
Press `Ctrl+Space` to search open windows or hold `Ctrl+Alt` and tap `Down`/`Up` to cycle.

## Driving it with verify.py
`verify.py` runs `zigswitch --doctor` and asserts `hook_free=true` plus static scan confirming zero `WH_KEYBOARD_LL` calls in `src/`.

## Gotchas
- Interactive foreground window activation requires a live Windows desktop session.
