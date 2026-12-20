# melk-led-sync — MELK / ELK-BLEDOM LED control with ambilight

Control inexpensive Bluetooth LED strips from your PC, with **one light per monitor**. An alternative to the Magic Lantern phone app for lights that show up as `MELK-…` or `ELK-BLEDOM` over Bluetooth.

> **Status: in design.** The native preview below is runnable today; it drives no Bluetooth hardware and captures no screen. A bounded read-only BLE scan example is also available. The full specification is in [PRD.md](PRD.md).

## Run the native preview

The first milestone is a local preview of the interface for two monitor lights and one unassigned light. It needs a Linux desktop with X11 or Wayland and working OpenGL (the preview uses eframe/glow) and the Rust toolchain from the workspace `rust-version`.

```sh
cargo run --release -p melk-led-sync-ui
```

For development, `cargo run -p melk-led-sync-ui` is enough.

- **Language:** the interface starts in Spanish for `es*` locales (`LC_ALL`, `LC_MESSAGES` or `LANG`) and English otherwise. Use the English/Español buttons or press `L`.
- **What it does:** independently controls per-light power, fixed color, built-in effects and Ambilight profile/saturation/smoothing, plus brightness, a live simulated preview swatch and “Apply to all”.
- **Keyboard:** `Tab`/`Shift+Tab` move focus with a visible amber ring and `Enter`/`Space` activate controls. Shortcuts: `1`–`3` select a light, `P` toggles power, `L` switches language, `A` applies to all eligible lights. The status bar shows the current selection or last action.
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
