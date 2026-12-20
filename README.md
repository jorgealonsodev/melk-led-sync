<p align="center">
  <img src="assets/brand/melk-led-sync.svg" alt="melk-led-sync app icon: folded LED ribbon forming a bold M in cyan, violet and pink on a rounded near-black indigo tile" width="128">
</p>

# melk-led-sync — MELK / ELK-BLEDOM LED control with ambilight

Control inexpensive Bluetooth LED strips from your PC, with **one light per monitor**. An alternative to the Magic Lantern phone app for lights that show up as `MELK-…` or `ELK-BLEDOM` over Bluetooth.

> **Status: initial live manual control on Linux.** `melk-led-sync-app` controls supported lights through the local engine over IPC. The native preview demo remains separate and drives no Bluetooth hardware. A bounded read-only BLE scan example is also available. The full specification is in [PRD.md](PRD.md).

## Run the live app (Linux manual control)

The live window is the native Linux app. It needs a Linux desktop with X11 or Wayland and working OpenGL (eframe/glow), the Rust toolchain from the workspace `rust-version`, and `XDG_RUNTIME_DIR` from the desktop session.

```sh
cargo run --release -p melk-led-sync-app
```

For development, `cargo run -p melk-led-sync-app` is enough.

- **What it does:** talks only to the local engine over `$XDG_RUNTIME_DIR/melk-led-sync/control.sock`. Every explicit operation uses a fresh IPC connection with a 25 s timeout; no write is retried. If no engine answers, the window starts `current_exe --background` once and waits up to 5 s on the private directory. Starting the window reads engine state but never scans or writes automatically.
- **Search and select:** press *Search* (or `S`) to scan nearby lights explicitly. Results show name, address, signal and an *Untested* label for models other than `MELK-OF10`. Only supported, unambiguous lights can be selected and controlled. A rescan clears a stale selection or pending confirmation.
- **Explicit actions:** power, *Apply color* (color picker, hex field or 12 presets), *Apply brightness*, and *Apply effect* (effect number 1–220, speed and brightness) are explicit actions. Editing controls never writes. Sending any effect always shows a flash warning and requires confirmation (`Y` or *Confirm effect*); `Esc` or *Cancel* sends nothing.
- **Truthful feedback:** an accepted change is reported as sent only when the engine confirms the light received it. A change saved while a light is off says it will apply when the light is on. Uncertain or failed writes are reported as not confirmed and are never retried automatically. Turning a light on after *Off* without a remembered mode applies the visible fixed color at the shown brightness instead of a full-brightness flash.
- **Interface:** default window 900x640, minimum 720x520, follows the system light or dark theme, and renders in English, Spanish, Portuguese (Brazil), French, German, Italian, Russian, Simplified Chinese, Japanese or Korean. The compact picker labels every language in its own native name; press `L` to cycle through the same list. Startup follows `LC_ALL`, `LC_MESSAGES`, then `LANG`, ignoring empty values, and falls back to English for unknown locales. If the Linux system has Noto Sans CJK installed, it is used as an optional fallback font for Chinese, Japanese and Korean; no fonts are bundled or downloaded. State is shown in text as well as color, with visible focus rings and high-contrast palettes.
- **Keyboard:** `Tab`/`Shift+Tab` move focus and `Enter`/`Space` activate controls. Shortcuts: `S` search, `1`–`9` select a listed light, `P` toggle power, `C` apply color, `B` apply brightness, `E` request effect confirmation, `Y` confirm, `Esc` cancel, `L` cycle language.
- **Scope:** initial manual control only: power, fixed color, brightness and MELK effect for `MELK-OF10`. Ambilight, monitor assignment, persistence, tray, notifications and the full planned command line are not part of this window yet. Lights without a supported model are shown as untested and cannot be controlled.

### Stop the app and engine

- Closing the window stops only the window. A background engine that is already running stays available for the next window.
- To run the engine in a terminal and stop it with `Ctrl+C`:

```sh
cargo run -p melk-led-sync-app -- --background
```

- If the window started an engine in the background, stop that process by PID (for example after `pgrep -af melk-led-sync-app`) or re-run the binary with `--background` in a terminal. The engine releases its socket and single-instance lock when it exits.

### Automated live checks (fake backend only)

The live tests use `engine::serve` with a fake `Backend` in an isolated temporary `XDG_RUNTIME_DIR`; they never touch Bluetooth hardware or run a real scan or hardware write. They cover explicit scan/selection, explicit actions, effect confirmation, power-on after off without a remembered mode, stale targets, no write retries, keyboard shortcuts, and an Xvfb screenshot of the live window. The UI suite also renders all ten locales headlessly, checks native-name picker switching without control side effects, and verifies Cyrillic and CJK glyph coverage.

```sh
cargo test -p melk-led-sync-ui --test live
cargo test -p melk-led-sync-app --test live_app
```

## Run the native preview demo

The preview demo is a separate local-only window for two monitor lights and one unassigned light. It needs a Linux desktop with X11 or Wayland and working OpenGL (the preview uses eframe/glow) and the Rust toolchain from the workspace `rust-version`.

```sh
cargo run --release -p melk-led-sync-ui
```

For development, `cargo run -p melk-led-sync-ui` is enough.

- **Language:** the interface starts from `LC_ALL`, `LC_MESSAGES` or `LANG` (empty values fall through), falling back to English for unknown locales. All ten languages — English, Español, Português (Brasil), Français, Deutsch, Italiano, Русский, 简体中文, 日本語 and 한국어 — are available in the compact native-name picker; press `L` to cycle through them. CJK text uses the local system Noto Sans CJK fallback when installed; no fonts are bundled or downloaded.
- **What it does:** independently controls per-light power, fixed color, built-in effects and Ambilight profile/saturation/smoothing, plus brightness, a live simulated preview swatch and “Apply to all”.
- **Keyboard:** `Tab`/`Shift+Tab` move focus with a visible amber ring and `Enter`/`Space` activate controls. Shortcuts: `1`–`3` select a light, `P` toggles power, `L` cycles language, `A` applies to all eligible lights. The status bar shows the current selection or last action.
- **Limits:** this is a preview only. It uses no Bluetooth and no screen capture; Ambilight colors are illustrative and changes live only in this window.
- **Headless check:** on CI or a machine without a display, run it inside Xvfb with software OpenGL, for example `LIBGL_ALWAYS_SOFTWARE=1 xvfb-run -a -s "-screen 0 1280x800x24" cargo run -p melk-led-sync-ui`.

## Scan for compatible lights (read-only)

The `melk-led-sync-ble` crate discovers lights whose advertised name starts with `MELK` or `ELK-BLE`. Models are recognized by the exact name token before any padded unit suffix, so `MELK-OF10   4A2F` is tested while `MELK-OF100` is untested; raw names are preserved. Models other than `MELK-OF10` are reported as untested. Discovery is bounded, deduplicates by address and address type, handles missing RSSI, and stops scanning on errors. It never pairs, connects, writes or turns Bluetooth on.

```sh
cargo run -p melk-led-sync-ble --example scan -- 5
cargo run -p melk-led-sync-ble --example scan -- 5 --details
```

The argument is the scan duration in seconds (1 to 60). This example is a development aid, not the production command line. By default it prints only aggregate counts, never device identifiers. With `--details`, it prints each light's terminal-escaped name, address, RSSI and `tested`/`untested` status locally; run it only in a private terminal.

## Planned features

- **Fixed color** for each light.
- **Built-in MELK effects**, with speed and brightness.
- **Ambilight**: each light follows what its own monitor is showing.
- Different modes on different lights at the same time.
- Assign each controller to its screen, or swap two of them in one click.
- Settings window, tray icon and command line.
- Everything runs locally. No account and no telemetry.

## Platforms

| Phase | Platform |
|---|---|
| v1.0 | Linux (`.deb`). Ambilight needs an X11 session. |
| v1.1 | Linux, ambilight on Wayland (GNOME and KDE) |
| v2.0 | Windows 11 |

Written in Rust.

## Compatible lights

Basic commands (color, brightness, power and two effects) have been tested by hand on **MELK-OF10**. Other MELK and ELK-BLEDOM models may use different commands and are untested.

## Credits

Protocol information comes from [elkbledom](https://github.com/dave-code-ruiz/elkbledom), [melk-ble](https://github.com/achevalet/melk-ble) and tests on real lights.

This is an independent project, not affiliated with the makers of these lights or of Magic Lantern, or with Philips, whose name is associated with Ambilight.
