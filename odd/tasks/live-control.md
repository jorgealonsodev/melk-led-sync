# melk-led-sync live control
Initial Linux real manual control from the native window — no Ambilight, assignment, persistence or hardware writes during testing

## Specs
- S1: «continua con lo que consideres mas optimo» — PRD §10.4: "The window and the command line talk to the engine through the same local channel on both systems: JSON messages, one per line." Channel: "Socket `$XDG_RUNTIME_DIR/melk-led-sync/control.sock`, in a directory with mode 0700". Single instance: "Exclusive lock on a file in the same directory". "The first exchange checks the protocol version." "Messages are limited to 64 KB; anything larger or malformed closes that connection only." "If no engine answers, the client starts one and retries for up to 5 s."
- S2: PRD F2: "Scan for compatible lights by name prefix (`MELK`, `ELK-BLE`) and show name, address and signal. Models other than `MELK-OF10` are shown as *untested*." F40: "Each link has exactly one active mode: *Fixed color*, *MELK effect* or *Ambilight*. Power on/off is separate, so turning a light off and on returns to its mode." F43: "*MELK effect*: choose a built-in effect, with speed and brightness." F49: "Warn before playing an effect that may flash (8.5)."
- S3: «tiene que tener ui» «con una buen ux» — PRD §10.1: "Default size 900x640, minimum 720x520. It follows the system light or dark theme." "Languages: Spanish and English, following the system by default." "Everything works from the keyboard with visible focus". §10.2: "No lights found" — "Check power, close the phone app, *Search again*"; "Light lost" — "Reconnecting…" on that monitor only.

## Tasks
- T1 — S1: Linux private IPC with typed manual command subset and tests — worker, committed 7f2dac6; 1084 diff lines incl lock, 8 IPC tests incl coordinated shutdown, approved.
- T2 — S2: Background engine accessible via IPC with real BLE and fake-only test route for selected light actions, no automatic writes — worker, committed 20f12e8; 901 diff lines; 65 tests; approved.
- T3 — S3, S2: Native interactive app real mode (demo separate), bilingual UI, launch docs and fake end-to-end proofs — worker, committed 13d5893; slice boundary 3688 diff lines; 76 tests fake only, no physical writes; approved.

## Log
- L1: continua con lo que consideres mas optimo
- L2: baseline efafd96 pre-existing AccessKit advisories; no hardware writes in tests.
- L3: T1 7f2dac6 slice boundary 1084 diff lines incl lock, 8 IPC tests incl coordinated shutdown, approved; T2 in progress.
- L4: T2 20f12e8 901 diff lines 65 tests approved; T3 in progress.
- L5: T3 13d5893 slice boundary 3688 diff lines, 76 tests fake only, no physical writes, approved.
