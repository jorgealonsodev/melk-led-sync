# melk-led-sync — MELK / ELK-BLEDOM LED control with ambilight

Control inexpensive Bluetooth LED strips from your PC, with **one light per monitor**. An alternative to the Magic Lantern phone app for lights that show up as `MELK-…` or `ELK-BLEDOM` over Bluetooth.

> **Status: in design.** There is nothing to install yet. The full specification is in [PRD.md](PRD.md).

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
