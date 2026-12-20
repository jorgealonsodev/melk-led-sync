# melk-led-sync native UI
PRD.md §§10.1–10.2,12 — initial interactive preview without real Bluetooth

## Specs
- S1: «haz lo que consideres mas optimo» — Choose the best implementation approach within the specified scope.
- S2: «tiene que tener ui» — Provide a native user interface.
- S3: «con una buen ux» — Provide good visual and keyboard user experience.

## Tasks
- T1 — S1-S2: Native Rust window and interactive per-light preview including mode and brightness, with tests — worker, committed b250a07; functional checks: slice boundary 1268 authored lines, 20 tests + Xvfb.
- T2 — S3: Visual and keyboard UX verification and refinements with launch docs — worker, complete; hierarchy/contrast/responsive layout/keyboard focus and status verified by 12 UI tests, fmt/clippy and isolated Xvfb screenshots at 900x640 and 720x520.
- T3 — S1: Dependency check — blocked on upstream AccessKit/AT-SPI for zbus 6; RUSTSEC-2026-0370/0371/0372 remain with no ignores.

## Log
- L1: haz lo que consideres mas optimo
- L2: tiene que tener ui
- L3: con una buen ux
- L4: core baseline 3f79141
- L5: T1 functional checks on b250a07: slice boundary 1268 authored lines, 20 tests + Xvfb.
- L6: T3 dependency check blocked on upstream AccessKit/AT-SPI for zbus 6; RUSTSEC-2026-0370/0371/0372 no ignores.
- L7: T2 complete; launch and simulation-limit docs added to README.
