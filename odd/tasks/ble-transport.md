# melk-led-sync BLE transport
M1 bounded BLE transport before UI integration — PRD.md §§7,9,12

## Specs
- S1: «haz lo que consideres mas optimo» — F2: "Scan for compatible lights by name prefix (`MELK`, `ELK-BLE`) and show name, address and signal. Models other than `MELK-OF10` are shown as *untested*."
- S2: PRD §9.1: "Commands are written **without response** to characteristic `0000fff3-0000-1000-8000-00805f9b34fb`. The author of another app for this family reports that acknowledged writes can block the controller." PRD §9.4: "Commands inside a sequence are 150 ms apart, except where stated." and "Each wanted state has a version number, checked before every write. If it changes during a sequence, the sequence stops and the next one is the full one, because the light is in an unknown state."

## Tasks
- T1 — S1: Real `btleplug` 0.13 discovery with a runnable read-only example, tests and docs — worker, committed d4c4697; slice boundary 952 diff lines incl lock, 42 tests and two tested lights found.
- T2 — S2: MELK-OF10 transport for planned sequences with validation and version interruption, tested with a fake light, no physical writes — worker, committed 994f9fc; 814 diff line slice, approved, 53 tests passed incl 11 fake-only transport tests, no physical writes, upstream dependency advisories still present.

## Log
- L1: haz lo que consideres mas optimo
- L2: baseline 33d8e46; existing AccessKit cargo deny issues remain separate.
- L3: T1 d4c4697 slice boundary 952 diff lines incl lock, 42 tests and two tested lights found; T2 in progress.
- L4: T2 994f9fc slice boundary 814 diff lines, approved, 53 tests passed incl 11 fake-only transport tests, no physical writes, upstream dependency advisories still present.
