# PRD — melk-led-sync

Bluetooth LED lighting with fixed colors, built-in MELK effects and ambilight, using one light per monitor. Written in Rust: first for Linux, then for Windows.

- **Date:** 2026-12-20
- **Status:** Draft v4 (full specification, revised after five specialist reviews; first M1 protocol slice implemented)
- **Language:** Rust, one workspace for both systems
- **License:** MIT

| Phase | Version | Platform | Delivered as |
|---|---|---|---|
| 1 | v1.0 | Linux. Ambilight needs an X11 session; fixed colors and effects also work on Wayland. | `.deb`, `amd64` |
| 1b | v1.1 | Ambilight on Wayland (GNOME and KDE) | `.deb`, `amd64` |
| 2 | v2.0 | Windows 11, developed and tested on Windows | Installer, x64 |

**How to read this document.** Sections 5 to 11 apply to both systems unless they say otherwise. Linux details are in 12.4 and Windows details in section 13. Values marked *tune* are estimates to adjust on the real lights. Section 4 separates what was measured from what is assumed.

## 1. Summary

melk-led-sync controls the Bluetooth LED light assigned to each monitor. Every light can be in one of three modes:

1. **Fixed color** — one color chosen by the user.
2. **MELK effects** — the animations built into the light itself.
3. **Ambilight** — the color follows what that monitor is showing.

Every monitor/light pair runs independently: the left light can follow a film while the right one shows a fixed warm white or an effect. The app has a command line, a settings window and a tray icon.

## 2. Problem

- On Linux, the screen-sync option found (`ambient-melk-led-control`) captures through the ScreenCast portal, which the reference desktop (XFCE on X11) does not offer.
- The other screen-sync apps found for these lights target Windows or macOS.
- None of the tools reviewed was found to map several monitors to several lights.

## 3. Goals and non-goals

### Goals

- G1. Each monitor has its own light and its own mode, all running at the same time and independently.
- G2. Stable colors: vivid where the content is vivid, with no flicker (measured by the criteria in section 18).
- G3. Works unattended: reconnects after Bluetooth drops, suspend, or a monitor being unplugged.
- G4. Low cost while working or watching video (targets in section 14).
- G5. Simple setup: blink a light, then say which screen it is behind.
- G6. One app for daily use, so the vendor phone app is not needed for these three modes.
- G7. Everything runs locally. Screen content is never stored or transmitted.
- G8. The Linux version is built so that adding Windows means writing the system-specific parts, not changing the shared ones.

### Non-goals

| Not in v1.0 | Where it goes |
|---|---|
| Windows support | Phase 2 (section 13) |
| Ambilight on Wayland | v1.1 (12.4) |
| Ambilight on Wayland desktops without a ScreenCast portal (Cinnamon and XFCE at the time of writing) | Not planned |
| Per-zone color along a single strip | Research only; no known command does it (section 15) |
| Music mode, game profiles, remote control, macOS | Not planned |
| Lights outside the MELK / ELK-BLEDOM family | Not planned |

## 4. Verified facts and assumptions

### Verified on the reference machine (2026-12-20, Linux)

| Fact | Evidence |
|---|---|
| Two 2560x1440 high-refresh monitors, side by side, the left one primary | `xrandr` |
| XFCE on X11, 24-bit root window; MIT-SHM, RANDR, DAMAGE, XFIXES and Composite available | `xdpyinfo` |
| The desktop portal exposes Screenshot but not ScreenCast | D-Bus introspection |
| Two lights of the same model, `MELK-OF10` (called **A** and **B** here), reachable over BLE with public addresses | BlueZ scan and connection |
| Both lights report the same identifier on `fff3`, so it cannot tell them apart | GATT read |
| A generic USB Bluetooth adapter holds both connections at once | 10 s test with continuous reads from the second light while the first stayed connected |
| Service `fff0`; `fff3` (read, write-without-response); `fff4` (notify) | GATT enumeration |
| The color command works on both lights, each with its own color while both were connected | Confirmed by eye: red on one, blue on the other |
| Lights can change place: their positions were swapped between two tests on the same day. The app must never assume a fixed placement. | Confirmed by eye, setting one light to red |
| A light can disappear for a while and come back. Light B was missing from several scans and dropped one connection, with a good signal; the cause is unknown. | Repeated scans; it later stayed connected for 20 s answering every read |
| Brightness, power off, power on, effect 1 (`rainbow_up`) and effect 61 (`fire`) work on both lights | Confirmed by eye in a guided test |
| A color command takes over from a running effect | Same test: gradual colors followed the fire effect |
| The light exposes no data connection over USB in the tests made | No USB enumeration on the ports tried |
| Bluetooth can be unblocked by the user of the local session without root | ACL on `/dev/rfkill` |
| The XFCE panel accepts StatusNotifierItem tray icons | `org.kde.StatusNotifierWatcher` is present with a registered host |
| The two screen lockers installed on the reference machine do not contain the `LockedHint` signal name | Binary and source inspection; locking was not triggered |

### Not yet verified

| ID | Assumption | Resolved by |
|---|---|---|
| A1 | The adapter sustains color updates to both lights at once, for hours | M2 (1 hour), M3 (8 hours) |
| A2 | 10 color updates per second per light stay free of backlog over long runs. The tests used 6 s bursts. | M1 |
| A3 | The brightness command also works while an effect is running | M1 |
| A4 | The two init writes are needed. A third party reports that the second one turns this model off. | M1 |
| A5 | Each light accepts only one connection at a time | M1 |
| A6 | The other 218 effects match their names, and the speed command has a visible result. Two public lists disagree for this model (9.7). | M3 |
| A7 | Leaving or entering an effect causes no visible flash | M1 |
| A8 | The lock and blank signals in 6.6 arrive on the reference XFCE session | M3 |
| A9 | The controller's response follows a gamma of about 2.2 | M1 |
| A10 | Reads used as delivery checks (9.6) do not disturb color updates | M1 |
| A11 | A light keeps its last color after the app disconnects | M1 |

**Hardware prerequisite:** one light per monitor. The reference machine has two monitors and two lights of the same model, so the full setup can be tested on Linux. Phase 2 needs a physical Windows 11 PC with Bluetooth, two monitors and both lights.

## 5. Users and main scenarios

Primary user: someone with one or more monitors and an inexpensive BLE light behind each, without technical knowledge.

1. **First setup.** The app finds the lights, blinks one, and asks which screen it is behind.
2. **Daily use.** With *Start when I log in* enabled, the app starts in the tray and each light returns to its mode.
3. **Film on one screen.** That monitor uses ambilight with the *Cinema* profile while the other keeps a fixed warm white.
4. **Decoration.** Both lights play a MELK effect, each with its own speed, even while the computer is locked.
5. **Pause.** One click in the tray pauses ambilight.
6. **Monitor unplugged.** Its light applies the configured action. The other pair is not affected, and the assignment returns with the monitor.

## 6. Monitor and device model

### 6.1 Concepts

- **Monitor:** a physical screen, identified by a stable ID.
- **Device:** a BLE light, identified by its Bluetooth address.
- **Link:** the assignment of one device to one monitor, with its own settings.

### 6.2 Rules

- A monitor has at most one device, and a device belongs to at most one monitor. The app enforces both.
- There is no fixed limit on the number of links. v1 is tested with two.
- Only monitors whose light is in ambilight mode are captured.
- A light can be used without a monitor. It then offers *Fixed color* and *MELK effect*, but not *Ambilight*.
- Reassigning a device that is in use offers to swap or move it (6.8). The change is atomic: the same light is never driven by two monitors.

### 6.3 Stable identity

**Monitors** are matched in this order. If a step gives more than one candidate, the next one decides; if none does, the app asks instead of guessing.

1. EDID with a serial number.
2. EDID plus the connector name (Linux) or device path (Windows).
3. The connector or device path alone, if no other monitor claims it.

On Linux the EDID is read from `/sys/class/drm/*/edid` or RANDR. Connector names depend on the session: X11 may call `DisplayPort-0` what the kernel calls `DP-1`. They are therefore saved per capture backend.

**Lights** are matched by address and address type, never by name or by the text in `fff3`, because both reference lights return the same text. If a light with a random address changes it, the user identifies it again.

Configuration files are not meant to be moved between Linux and Windows. Light entries would work; monitor entries would need to be assigned again.

### 6.4 Hotplug and layout changes

- The app reacts to system notifications; it does not poll.
- A resolution, position, rotation, scaling or refresh change updates the capture region without restarting the app.
- Mirrored monitors share the captured content but keep separate links.

### 6.5 What a light shows

Several conditions can apply at once. The first matching row wins:

| Order | Condition | Output |
|---|---|---|
| 1 | *Identify* is running on this light | Blink |
| 2 | Switched off by the user | Off |
| 3 | Session locked, screen blanked or computer about to sleep, and the light is included in that setting | Idle action |
| 4 | Ambilight selected and its monitor is disconnected | Monitor-lost action |
| 5 | Ambilight paused, or the screen cannot be read | Last color sent |
| 6 | Otherwise | Active mode |

When a condition ends, the light returns to the next matching row without user action. These outputs never change the saved mode.

**Lock setting.** By default only lights in ambilight mode are included in row 3. Fixed colors and effects continue, so decoration keeps working with the computer locked. The alternatives are *all lights* and *none*.

### 6.6 System events

| Event | Linux source | Reaction |
|---|---|---|
| Monitor added, removed or changed | RANDR notifications | Recalculate regions after 500 ms without further changes |
| Session locked or unlocked | Locked if **any** source says so: logind `LockedHint`, or `ActiveChanged` from `org.freedesktop.ScreenSaver`, `org.xfce.ScreenSaver`, `org.gnome.ScreenSaver` or `org.cinnamon.ScreenSaver`. The state is also read at start. | Row 3 above |
| Screen blanked | X11: MIT-SCREEN-SAVER notifications plus DPMS state. Wayland: `ActiveChanged` only, so a display that just turns off may go unnoticed. | Row 3 above |
| About to suspend | logind `PrepareForSleep(true)`, holding a delay inhibitor | Final write sequence (9.4), then release the inhibitor within 2 s |
| Resumed | logind `PrepareForSleep(false)` | Reconnect, then restore each light |
| Bluetooth turned off or adapter removed | BlueZ property and object signals | Mark lights unavailable; continue when it returns |
| Quit, `SIGTERM` or `SIGINT` | Process | Exit action, final write sequence, end within 3 s |

The Windows equivalents are in 13.3.

### 6.7 First run and special cases

First run, when there is no configuration:

1. The window explains in one sentence what it will do and offers *Find lights*. Nothing is sent before that.
2. Lights are listed by signal strength. The user presses *Blink* on the first one. Lights are never blinked without a click, because a neighbor's light may be in range.
3. The app asks "Which screen is this light behind?" and shows the real monitor layout. The answers are a screen, *No screen*, *Blink again* and *Not my light*.
4. The same for the next light.
5. The app asks whether to start at login.

| Case | Behavior |
|---|---|
| More lights than monitors | Extra lights stay unassigned and usable without ambilight. |
| A saved light is missing | Keep its link, keep trying, and show its state. |
| A saved monitor is missing | Keep its link and apply the idle action if it uses ambilight. |
| Same light assigned to another monitor | Swap or move, as described in 6.8. |
| Monitors swap cables | With EDID serials, each light stays with its physical monitor. Without them, the light stays with the connector. |
| Two monitors with the same EDID | The connector decides. If it does not match either, ask. |

### 6.8 Assigning each controller to its screen

The window has an *Assign controllers to screens* view, reachable from the overview and from the tray. It shows the monitors in their real layout, each with its number, and one row per controller:

| Controller | Screen | |
|---|---|---|
| Left (…EE:01) | [ 2 · Right ▾ ] | [Blink] |
| Right (…EE:02) | [ 1 · Left ▾ ] | [Blink] |

While the view is open, each monitor also shows its number on screen (F8). *Blink* tells the user which physical light a row refers to.

Lights get moved, or their cables swapped, and the app cannot detect it. The user corrects it in either of two ways:

- **Choose the screen.** Each light has a *Screen* selector with every connected monitor and *No screen*.
- **Swap.** If the chosen monitor already has a light, the app offers *Swap both* (default), *Move and leave the other without a screen*, or *Cancel*. With exactly two linked monitors, the overview also shows a *Swap lights* button.

Rules:

- The change applies at once, without reconnecting the lights or restarting the app, and is saved.
- The mode and its settings stay with the **monitor**: after a swap, each screen keeps showing what it showed before, now on the right light.
- The alias, calibration and gamma stay with the **light**, because they describe the hardware.
- A swap is a single change: both links are updated or neither is. It also works if a light is disconnected, and applies when it returns.
- Right after the change, *Blink* is offered to check the result.

## 7. Functional requirements

Priority: **M** = must for v1.0, **S** = should, **C** = could. Phase 2 must meet the same list on Windows.

### Monitors and devices

| ID | Pri | Requirement |
|---|---|---|
| F1 | M | List connected monitors with name, resolution, position and primary flag. |
| F2 | M | Scan for compatible lights by name prefix (`MELK`, `ELK-BLE`) and show name, address and signal. Models other than `MELK-OF10` are shown as *untested*. |
| F3 | M | *Identify*: blink one chosen light so the user can tell identical devices apart, then return to the previous app-known state. |
| F4 | M | Choose which monitor each light belongs to, at any time, from the window and the command line. Assign, reassign and remove links under the rules in 6.2. |
| F50 | M | Swap the lights of two monitors in one action (6.8). |
| F5 | M | Run all links concurrently. A failure in one never stops another. |
| F6 | M | Restore links automatically on start. |
| F7 | M | Handle monitor hotplug and layout changes (6.4). |
| F8 | M | Show a large number on each monitor while assigning. Where the system does not allow placing windows, the numbers appear on the layout drawing. |
| F9 | M | Show when the screen cannot be read, and why, without affecting the other lights. |

### Light modes

| ID | Pri | Requirement |
|---|---|---|
| F40 | M | Each link has exactly one active mode: *Fixed color*, *MELK effect* or *Ambilight*. Power on/off is separate, so turning a light off and on returns to its mode. |
| F41 | M | Choosing a mode applies it at once with its last settings. Each mode remembers its own. |
| F42 | M | *Fixed color*: color picker, hex value, quick presets and user-saved favorites. |
| F43 | M | *MELK effect*: choose a built-in effect, with speed and brightness. |
| F44 | M | Effects are grouped by family, searchable by name, and can be marked as favorites. |
| F45 | M | *Ambilight*: the color follows the linked monitor (F10 to F19). |
| F46 | M | Apply a mode to one light or to all of them in one action. |
| F49 | M | Warn before playing an effect that may flash (8.5). |
| F47 | C | Hide or rename effects that look wrong or do nothing. |
| F48 | C | Presets that store the mode and settings of all lights, such as "Film" or "Work". |

In *Fixed color* and *MELK effect* modes the screen is not captured. Effects run inside the light, so after the start command they need no further traffic.

Two lights playing the same effect are started together but may drift apart, because each one runs on its own clock. Synchronized effects are not promised.

### Ambilight

| ID | Pri | Requirement |
|---|---|---|
| F10 | M | Compute one color per linked monitor, using only that monitor's pixels. |
| F11 | M | Profiles per link: *Balanced*, *Vivid*, *Cinema*. |
| F12 | M | Per-link brightness, saturation and smoothing. |
| F13 | M | Ignore black bars (letterbox and pillarbox). |
| F14 | M | Dark-scene behavior per link: dim to a minimum level, or turn off. |
| F15 | S | Per-light color calibration (red, green and blue gain) so two lights match. |
| F18 | M | Detect when a light falls behind and lower its update rate (9.6). |
| F19 | M | On Linux, use X11 capture only in real X11 sessions, never through Xwayland. From v1.1, use the ScreenCast portal in Wayland sessions. |
| F16 | C | Sample only the edges of the screen. |
| F17 | C | Link groups, so several lights share one averaged color. |

### Manual control and lifecycle

| ID | Pri | Requirement |
|---|---|---|
| F20 | M | Turn each light on or off, individually or all at once. |
| F21 | M | Pause and resume ambilight on all lights. Paused lights keep their last color. |
| F22 | M | Configurable action when the screen locks or blanks, the monitor disconnects, or the app exits (6.5 and 11.1). |
| F23 | M | Reconnect automatically with backoff after a drop or after resume from suspend. |
| F24 | M | If Bluetooth is off, say so and offer to turn it on. Never turn it on silently unless the user enabled that option. |
| F25 | M | Start on login, offered during setup and off until accepted. |
| F26 | C | Global hotkey to pause and resume. |

### Interfaces

| ID | Pri | Requirement |
|---|---|---|
| F30 | M | Command line covering scan, identify, link, run, status and manual control. |
| F31 | M | Settings window (section 10). |
| F32 | M | Tray icon with state, mode selection and on/off per monitor, favorites, pause, open and quit. |
| F33 | M | Single instance: a second launch focuses the running one. |

## 8. Ambilight color pipeline

Each link in ambilight mode runs these steps. Colors stay in linear light until step 6.

1. **Capture** the monitor (12.4 for Linux, 13.2 for Windows) and skip the rest if the screen has not changed and the color has settled.
2. **Convert and reduce** to a 64x36 grid: sampled pixels are converted to linear light first, then averaged. Nothing later touches full-resolution pixels.
3. **Trim black bars.**
4. **Weigh and average** the remaining cells according to the profile.
5. **Adjust** saturation, white balance, peak level and brightness.
6. **Smooth** over time, in encoded values, because smoothing linear values makes fades to black drag.
7. **Dark level**: keep a faint glow, or turn off.
8. **Limit flashes** (8.5).
9. **Encode** for the light, with its gain and gamma.
10. **Send** if it differs enough from the last color and the rate limit allows it.

### 8.1 Parameters

| Step | Specification | Value |
|---|---|---|
| Sampling | Each cell averages up to 4x4 evenly spaced pixels | 64x36 cells, *tune* |
| Black row or column | At least 98% of its cells have every encoded channel at or below this level | 16 of 255, *tune* |
| Bar geometry | Bars start at the border and are equal on opposite sides, within one cell | At most 40% per side |
| Bar margin | One more cell is trimmed past each detected edge, because the edge can fall inside a cell | 1 cell |
| Bar timing | Applied when stable. Removed only if over 20% of the bar's cells stay non-black, so subtitles do not change the color. | 1 s; 1 s |
| Bar freeze | Detection is paused while the average luminance is very low | Below 0.01 |
| Scene cut | Change in any encoded channel between consecutive targets, before brightness | Over 0.25, *tune* |
| After a cut | Fast smoothing until within 5% of the target | At most 500 ms |
| Send threshold | Minimum change in any 8-bit channel | 3 of 255 |
| Settling | If the target is stable but the last change was too small to send, send the exact color once | After 500 ms |

### 8.2 Profiles

| | Balanced | Vivid | Cinema |
|---|---|---|---|
| Cell weight | 1 | 0.15 + S² · V | 1 |
| Default saturation | 110% | 140% | 100% |
| White balance (R, G, B) | 1, 1, 1 | 1, 1, 1 | 1, 0.85, 0.65 |
| Peak level | 100% | 100% | 70% |
| Smoothing time | 300 ms | 200 ms | 800 ms |
| Smoothing after a cut | 80 ms | 80 ms | 250 ms |

S and V are the HSV saturation and value of the encoded cell, from 0 to 1. All values are *tune*. Vivid is the default.

### 8.3 Formulas

**Decoding and encoding.** Standard screen content is decoded with `x = v^2.2` and encoded with `v = x^(1/2.2)`, so a uniform screen at full brightness gives back its own color. Luminance is `Y = 0.2126 R + 0.7152 G + 0.0722 B`, in linear light.

**Brightness.** The slider is perceptual: `b = (slider / 100)^2.2`. At 50%, every mode sends half the byte value.

**Ambilight**, with `c` as the weighted average:

1. Saturation: `c = Y + s · (c − Y)`, where `s` is the requested saturation, reduced if needed to the largest value that keeps every channel between 0 and 1, and never below 1 when the request is 100% or more. Clipping channels separately would change the hue.
2. Level: `c = c · white_balance · peak · b`
3. Smoothing: `e = c^(1/2.2)`, then `out = out + (e − out) · (1 − exp(−dt / T))`. `dt` is real elapsed time, at most 250 ms. The first sample is applied directly, and `T = 0` means no smoothing.
4. Dark level, *dim*: `floor = dark_level · slider` (both as fractions). If the largest channel of `out` is below `floor`, scale the color up to it. Below `Y = 0.002`, measured before brightness, blend smoothly into a neutral warm tone, because black has no hue to keep.
5. Dark level, *off*: fade out when `Y` stays below 0.008 for 1 s; return above 0.015.

**Fixed color:** `out = chosen_color · slider / 100`.

**All modes**, as the last step: `byte = round(255 · clamp(gain · out^2.2, 0, 1)^(1 / gamma))`. `gamma` belongs to the light and starts at 2.2. With neutral gain and that gamma, a fixed color at 100% is sent exactly as chosen.

**Reference results**, calculated with these formulas, *dim* and a brightness of 80%. They are the first unit tests (±2).

| Screen content | Balanced | Vivid | Cinema |
|---|---|---|---|
| Pure red | 204, 0, 0 | 204, 0, 0 | 173, 0, 0 |
| Gray 128 | 102, 102, 102 | 102, 102, 102 | 87, 81, 72 |
| Orange (255, 128, 0) | 204, 102, 0 | 204, 102, 0 | 173, 81, 0 |
| Gray 60 desktop with a window (230, 30, 40) covering 10% | 79, 45, 46 | 138, 16, 22 | 65, 37, 33 |
| Dark film (40, 30, 22), bars trimmed | 33, 24, 17 | 34, 23, 13 | 27, 19, 12 |
| Black | 10, 7, 4 | 10, 7, 4 | 10, 7, 4 |

### 8.4 Timing

- Each ambilight link runs at most 10 times per second. Faster rates are not offered, because between 10 and 20 the lights start to fall behind.
- A late step is skipped, never queued.
- Capture runs outside the Bluetooth tasks, so a slow capture cannot block a light.
- Night-light tools, HDR and wide-gamut screens: on X11, pixels are treated as standard sRGB. Whether night-light tools tint the captured image is checked in M3.

### 8.5 Flash safety

The limiter works on the light output expected from every color the app generates, including dragging a color picker.

- A **general flash** is a pair of opposing changes of at least 10% of maximum luminance, where the darker state is below 80%.
- A **red flash** is a pair of opposing changes where one state has R / (R + G + B) of at least 0.8 and both differ by more than 0.2 in CIE 1976 u′v′.
- At most three of each are allowed in any one-second window, **adding the flashes of all lights**.
- At the limit, the whole color holds until the window allows a new change. The latest color is then sent, so nothing chosen by the user is lost.

The definitions follow [WCAG 2.2](https://www.w3.org/WAI/WCAG22/Understanding/three-flashes-or-below-threshold.html). They are a reference made for web content, not a certification for lights.

**Built-in effects** run inside the light and cannot be limited. Every effect is marked *may flash* until someone has watched it on this model at full speed. The first time the user plays one, the app explains this and asks for confirmation; the user can choose not to be asked again. *Identify* blinks once per second.

## 9. Bluetooth

### 9.1 Protocol

Commands are written **without response** to characteristic `0000fff3-0000-1000-8000-00805f9b34fb`. The author of another app for this family reports that acknowledged writes can block the controller.

| Action | Bytes (hex) | Status on MELK-OF10 |
|---|---|---|
| Init 1 | `7e 07 83` | Sent in the successful test |
| Init 2 | `7e 04 04` | Sent in the successful test |
| Power on | `7e 00 04 f0 00 01 ff 00 ef` | Confirmed visually |
| Color | `7e 00 05 03 RR GG BB 00 ef` | Confirmed visually |
| Power off | `7e 00 04 00 00 00 ff 00 ef` | Confirmed visually |
| Brightness | `7e 00 01 PP 00 00 00 00 ef` | Confirmed visually |
| Start effect | `7e 05 03 NN 06 ff ff 00 ef` | Confirmed visually for 1 and 61 |
| Effect speed | `7e 04 02 PP ff ff ff 00 ef` | Sent; visible result not compared |

`NN` is the effect number (1 to 220 in the reference catalogue) and `PP` a percentage from 0 to 100.

Public projects use other byte variants for this family, including different power and brightness commands for the same model. The table keeps the bytes that worked on the two real lights. Command sets are stored per full model name (`MELK-OF10`), because `MELK-OF21`, for example, uses different ones.

**Brightness by mode.** Fixed color and ambilight apply brightness by scaling RGB, so they need one command per update. Effects need the brightness command (A3). If it does not work during effects, the control is disabled in that mode with an explanation.

Protocol references: [elkbledom](https://github.com/dave-code-ruiz/elkbledom) and [melk-ble](https://github.com/achevalet/melk-ble), both credited in the app.

### 9.2 Several devices on one adapter

- One task per light owns its connection and state. No other part of the app writes to that light.
- The task receives the wanted state (off, color or effect) and works out which commands are needed. A new color replaces the pending one.
- Scanning and connecting are done one light at a time. Color writes are not.
- Scanning runs only while something is missing, because it disturbs active connections.
- If the adapter refuses another connection, the app names the affected light and explains the limit. Working lights continue.
- On Linux the adapter can be chosen. If one adapter cannot serve both lights, the remedy is a better one; one adapter per light is left for later.

**Measured update rate (2026-12-20).** Both lights connected, gradual color changes, 6 s per rate. Backlog is estimated from how long a read takes right after the burst. The idle baseline was 180 ms for light A and 240 ms for light B.

| Updates per second, per light | Write errors | Read after burst, A | Read after burst, B |
|---|---|---|---|
| 5 | 0 | 181 ms | 239 ms |
| 10 | 0 | 100 ms | 239 ms |
| 20 | 0 | 820 ms | 599 ms |
| 30 | 0 | 4421 ms | 658 ms |

Writes never fail when a light falls behind; they queue silently, inside BlueZ, where the app cannot see them. This is why 9.6 is needed.

### 9.3 Conflicts

- A light connected to a phone cannot be found, which looks the same as having no power. The message covers both causes.
- On Linux, another app on the same computer shares the connection and can also write to the light. If the light was already connected when melk-led-sync started, the app says so.

### 9.4 Command sequences

Commands inside a sequence are 150 ms apart, except where stated. Ambilight colors use only the rate limit.

| Change | Sequence |
|---|---|
| Connected | If the model needs init (A4): init 1, init 2. Then always the **full sequence** for the wanted state. |
| Full sequence, color | Power on, color, brightness 100 |
| Full sequence, effect | Power on, brightness, start effect, wait 300 ms, speed |
| Full sequence, off | Power off |
| To a color, from an effect | Color, brightness 100 |
| Color to color | Color |
| To an effect, from a color or another effect | Brightness, start effect, wait 300 ms, speed |
| Speed or brightness during an effect | Only the command that changed |
| To off | Power off |
| Identify | Power on if needed; white at 50% and black, 500 ms each, three times; then the full sequence for the wanted state |
| Final write, before disconnecting | Stop colors, send the final state, wait for one delivery check (at most 1 s), disconnect. All lights in parallel. |

- The 300 ms wait is there because other users report that a speed command sent too soon cancels the effect.
- Each wanted state has a version number, checked before every write. If it changes during a sequence, the sequence stops and the next one is the full one, because the light is in an unknown state.
- The final write matters: BlueZ discards queued commands on disconnection, so a last *off* could be lost.
- Only one *Identify* runs at a time.
- The light cannot report its state. Changes made from another app or a remote control are not detected; the app offers *Send again*.

### 9.5 Connection states

| State | Meaning | Leaves when |
|---|---|---|
| Searching | Waiting for the light to be seen. A light the system already has connected skips this state. | Seen → Connecting. Scans for 15 s during the first minute, then 5 s of every 30 s. |
| Connecting | Connecting and locating `fff3` | Found → Preparing. After 20 s the attempt is cancelled and any late success is ignored → Retrying |
| Preparing | Sending init and the full sequence | First delivery check answered → Connected |
| Connected | Accepting commands | Connection lost, or a check unanswered for 5 s → Retrying |
| Retrying | Waiting 1, 2, 4, 8, 15, then 30 s, with ±20% variation. The count restarts after 60 s of stable connection. | Wait ends → Searching |
| Suspended | The computer is about to sleep. No attempts or timers. | Resume → Searching |
| Unavailable | Bluetooth is off, there is no adapter, or the light has no `fff3` | Cause is resolved, or the user retries |

Retries never stop while the light is enabled.

### 9.6 Delivery checks and rate control

A **delivery check** is an uncached read of `fff3`. On Linux, commands queued before it are sent before it, so an answer means they have left the computer. It does not prove that the LEDs changed.

- **During ambilight:** one check after every 5 color writes, never two at once. At most 8 writes may be unconfirmed; after that, colors wait and only the latest is kept.
- **Rate:** if that limit is reached twice in 10 s, the rate drops by 25%, to a minimum of 4 per second. After 60 s without reaching it, it rises by 1 per second, up to 10.
- **In every mode:** one check after 15 s without confirmed traffic. A user of this model reports that the light can stop responding while still shown as connected.

The current rate is visible in the light's details. All these numbers are *tune*, and M1 measures what the checks cost.

### 9.7 Effect catalogue

| Family | Numbers | Count | Name suggests flashing |
|---|---|---|---|
| `rainbow_up` | 1 | 1 | |
| `rainbow_down` | 2 | 1 | |
| `chase` | 3–10 | 8 | |
| `chase_pulse` | 11–22 | 12 | |
| `chase_flow` | 23–52 | 30 | |
| `pulse_flash` | 53–54 | 2 | Yes |
| `curtain` | 55–60 | 6 | |
| `fire` | 61–73 | 13 | |
| `fade` | 74–143, 212–219 | 78 | |
| `chase_action` | 144–167 | 24 | |
| `elevator` | 168–181 | 14 | |
| `bar_flash` | 182–193 | 12 | Yes |
| `flash_rgb` | 194–199 | 6 | Yes |
| `party_flash` | 200 | 1 | Yes |
| `fade_bottom` | 201 | 1 | |
| `pulse` | 202–211 | 10 | |
| `fade_bar` | 220 | 1 | |

The first effect of a family has the plain name and the rest add a number: `fire`, `fire_2` … `fire_13`. The window shows translated family names; the command line uses the names above.

**The names are not settled.** They come from a list assigned to a related model. Another public list, assigned to `MELK-OF10` itself, names some numbers differently:

| Number | This table | Other list |
|---|---|---|
| 1 | `rainbow_up` | Magic_Back |
| 16 | `chase_pulse_6` | Rainbow_Cycle |
| 48 | `chase_flow_26` | Breathing |
| 64 | `fire_4` | **Strobe** |
| 128 | `fade_55` | Jump_RGB |

In the guided test, 1 looked like a rainbow and 61 like fire, which favors this table without proving it. M3 checks 64 and 128 first, then one effect per family, then the rest. Names are corrected from what is seen, and each effect is stored as *verified* or *unverified*.

### 9.8 Hardware validation

Done with the user present, the phone app closed, and both lights starting on a dim fixed color. Every write, check time and disconnection is logged.

**Stop everything if** there are two unexpected disconnections, a check takes over 5 s, a light needs its power cut to recover, or anyone feels discomfort. Nobody with photosensitivity takes part in the effect test.

| ID | Test | Passes if |
|---|---|---|
| A4 | Cut the light's power, connect without init, then send on, red, effect 1 and off. Five times. Repeat with init, 150 ms and 1 s apart. | It works 5 of 5 without init, which is then removed. Otherwise, note whether init turns the light off. |
| A3 | During effect 1, brightness 100, 50, 10 and 100; then brightness before the effect | The change is visible each time and the effect continues |
| A7 | Film the change between effects 1 and 61 and a dim color, 10 times, with both command orders | No frame is brighter than the start and end states |
| A5 | With the computer connected, try the phone app; then the reverse | The second connection is refused and the first is not affected |
| A11 | Disconnect with a fixed color | The color stays for 10 minutes |
| A9 | In a dark room, measure white at 255 and at 128 with a light meter, subtracting ambient light | The ratio gives the gamma: about 0.22 means 2.2; about 0.50 means 1.0 |
| A2, A10 | One light at 8 and 10 updates per second, 10 minutes each, with and without checks | 95% of checks under 500 ms, with no upward trend |
| A1 | Both lights at the chosen rate: 10 minutes, 1 hour, 8 hours; also while scanning and with one light unpowered | No growth, and the healthy light's rate changes by 10% at most |
| A6 | Effects in the order given in 9.7, 5 s each; speed 0, 50 and 100 on effects 1 and 61 | Name, flashing and speed direction are recorded |

Order: A4, A3, A7, A5, A11, A9, A2 and A10, A1. A6 is done in M3.

## 10. User interface

### 10.1 Window

Default size 900x640, minimum 720x520. It follows the system light or dark theme.

```
┌───────────────────────────────────────────────────────────────┐
│ melk-led-sync                     [All off]  [Pause]  [⚙]     │
├───────────────────────────────────────────────────────────────┤
│   ┌───────────────────┐   ┌───────────────────┐               │
│   │ 1 · Left          │   │ 2 · Right         │               │
│   │ ■ Ambilight Vivid │   │ ▶ Effect: fire    │               │
│   │ Connected     [on]│   │ Connected     [on]│               │
│   └───────────────────┘   └───────────────────┘               │
├───────────────────────────────────────────────────────────────┤
│  This light shows:                                            │
│  ( ) Fixed color    ( ) Light effects    (•) Ambilight        │
│                                                               │
│   settings of the chosen mode                                 │
│                                                               │
│  Brightness ───────────●──── 80%          [Apply to all]      │
└───────────────────────────────────────────────────────────────┘
```

| Area | Contents |
|---|---|
| Overview | Monitors in their real layout, each with its light, connection state, on/off switch and active mode. Selecting one shows its settings below. Lights without a monitor appear to the right. With two linked monitors, *Swap lights* appears between them. |
| Fixed color | Color wheel with equivalent sliders, hex field, 12 named presets, favorites |
| Light effects | Families, search, favorites, speed, flash notice. Selecting an effect plays it at once, after the notice if it applies. |
| Ambilight | Profile, saturation, smoothing, dark scenes, live preview of the computed color |
| Light details | Alias, address, signal, current rate, *Screen* selector, *Blink*, *Send again*, *Remove*, calibration |
| General settings | Start on login, Bluetooth, lock, monitor-lost and exit actions, language, adapter |

Behavior:

- Choosing a mode applies it at once with its last settings. Choosing the previous mode goes back.
- Changes apply live and are saved after 500 ms without further changes. There is no *Save* button.
- While dragging a control, colors are sent at the normal rate limit and the final value is always sent.
- *Apply to all* copies the mode and its settings, but not the alias, the calibration or the assignment. Lights without a monitor are skipped for ambilight, and the window says so.
- Calibration shows white on the chosen light while its red, green and blue sliders are adjusted.
- Languages: Spanish and English, following the system by default.

Accessibility:

- State is always shown in text as well as color, and text contrast is at least 4.5:1.
- Everything works from the keyboard with visible focus, and at 200% scaling.
- Controls expose their name, role and value to screen readers (Orca, and Narrator in phase 2).

| English | Spanish |
|---|---|
| This light shows | Esta luz muestra |
| Fixed color | Color fijo |
| Light effects | Efectos de la luz |
| Ambilight | Ambilight |
| Which screen is this light behind? | ¿Detrás de qué pantalla está esta luz? |
| Reconnecting… | Reconectando… |
| No light assigned | Sin luz asignada |
| Assign controllers to screens | Asignar controladores a pantallas |
| Controller | Controlador |
| Screen | Pantalla |
| Swap lights | Intercambiar luces |
| The screen can't be read | No se puede leer la pantalla |

**Tray menu:**

```
1 · Left — Ambilight     ▸  On · Fixed color ▸ · Effect ▸ · Ambilight
2 · Right — fire         ▸  On · Fixed color ▸ · Effect ▸ · Ambilight
─────────────
Pause ambilight
Turn all off / Turn all on
Assign controllers to screens…
─────────────
Open melk-led-sync
Quit
```

The color and effect submenus list favorites. The icon has four states: active, paused, all off, and attention needed. The app checks at run time whether a tray exists. Without one, closing the window asks whether to keep running or quit; if a tray appears later, the icon is added.

**Notifications** appear only for problems that need the user, such as Bluetooth being off or a light missing for over a minute. Each problem notifies once until it is resolved.

### 10.2 Empty and error states

| Situation | What the user sees |
|---|---|
| No lights found | Check power, close the phone app, *Search again* |
| Bluetooth off | Explanation and *Turn on Bluetooth*. If a physical switch blocks it, the message says so. |
| More monitors than lights | The extra monitors appear as "No light assigned". This is not an error. |
| Light lost | "Reconnecting…" on that monitor only |
| Wayland session in v1.0 | *Ambilight* is disabled with an explanation; the other modes work |
| Screen-sharing permission denied or withdrawn (v1.1) | Explanation and *Ask again*; the light keeps its last color |
| Screen cannot be read | The reason, if known. Protected video usually appears black. |

### 10.3 Command line

| Command | Result |
|---|---|
| `melk-led-sync` | Open the window, or bring the open one to the front |
| `melk-led-sync run` | Start the background engine attached to the terminal, with logs; Ctrl+C stops it |
| `melk-led-sync quit` | Stop the app and apply the exit action |
| `melk-led-sync monitors` | List monitors with number, connector, size and assigned light |
| `melk-led-sync scan [--seconds 10]` | List compatible lights nearby |
| `melk-led-sync identify <light>` | Blink one light |
| `melk-led-sync link <monitor> <light> [--move]` | Assign a light; `--move` is required if it is already assigned |
| `melk-led-sync swap <monitor> <monitor>` | Swap the lights of two monitors |
| `melk-led-sync unlink <monitor>` | Remove the assignment |
| `melk-led-sync alias <light> <name>` | Name a light |
| `melk-led-sync color <target> <color>` | Fixed color mode: `#rrggbb` or a preset name |
| `melk-led-sync effect <target> <name or number> [--speed 0-100]` | MELK effect mode |
| `melk-led-sync effects [filter]` | List effects |
| `melk-led-sync ambilight <target> [--profile balanced, vivid or cinema]` | Ambilight mode |
| `melk-led-sync brightness <target> <0-100>` | Brightness of the active mode |
| `melk-led-sync on <target>` / `melk-led-sync off <target>` | Power, keeping the mode |
| `melk-led-sync pause` / `melk-led-sync resume` | Ambilight on all lights |
| `melk-led-sync status` | State of every light |

- `<monitor>`: the number shown by `melk-led-sync monitors`, or a connector name on Linux. Number 1 is the primary monitor; the rest go from left to right, then top to bottom.
- `<light>`: an address or alias.
- `<target>`: a monitor, a light, or `all`.
- If the engine is not running, commands that need it start it in the background. `effects` and `status` do not.
- `monitors`, `scan`, `effects` and `status` accept `--json`. Data goes to standard output, messages to standard error.
- Commands confirm that the change was accepted. If the light is not connected, they say that it will apply when it returns.
- An effect that may flash needs `--allow-flashing` until the notice has been accepted once.

| Exit code | Meaning |
|---|---|
| 0 | Done |
| 1 | Unexpected error |
| 2 | Wrong arguments |
| 3 | Monitor, light or effect not found |
| 4 | Bluetooth unavailable |
| 5 | Conflict, such as a light that is already assigned |
| 6 | Confirmation needed, as for an effect that may flash |

Example of `melk-led-sync status --json`. `connector` is present only on Linux.

```json
{
  "version": 1,
  "running": true,
  "paused": false,
  "lights": [
    {
      "address": "AA:BB:CC:DD:EE:01",
      "alias": "Left",
      "monitor": { "number": 1, "connector": "DisplayPort-0", "connected": true },
      "connection": "connected",
      "enabled": true,
      "mode": "ambilight",
      "showing": "active_mode",
      "color": "#c8501e",
      "updates_per_second": 10
    }
  ]
}
```

### 10.4 Local control interface

The window and the command line talk to the engine through the same local channel on both systems: JSON messages, one per line.

| | Linux | Windows (phase 2) |
|---|---|---|
| Channel | Socket `$XDG_RUNTIME_DIR/melk-led-sync/control.sock`, in a directory with mode 0700 | Named pipe limited to the user's session, rejecting remote clients |
| Single instance | Exclusive lock on a file in the same directory | Exclusive lock on a file in the local data folder |

| Kind | Members |
|---|---|
| Requests | `ListMonitors`, `Scan`, `Identify`, `Link`, `SwapLinks`, `Unlink`, `SetAlias`, `SetColor`, `SetEffect`, `SetAmbilight`, `SetBrightness`, `SetEnabled`, `SetPaused`, `Resend`, `GetState`, `GetSettings`, `SetSettings`, `ShowWindow`, `Quit` |
| Events | `StateChanged`, `MonitorsChanged`, `LightFound`, `PreviewColor` |
| Errors | `NotFound`, `InvalidArgument`, `Conflict`, `BluetoothUnavailable`, `ConfirmationRequired`, `VersionMismatch` |

- The first exchange checks the protocol version. After an update, an old engine is asked to restart.
- Messages are limited to 64 KB; anything larger or malformed closes that connection only.
- If no engine answers, the client starts one and retries for up to 5 s.

## 11. Configuration

Stored in `~/.config/melk-led-sync/config.toml` on Linux and `%LOCALAPPDATA%\melk-led-sync\config.toml` on Windows. This is an example, not the defaults:

```toml
version = 1

[general]
autostart = true
on_lock = "ambilight"
on_exit = "off"

[[device]]
address = "AA:BB:CC:DD:EE:01"
address_type = "public"
alias = "Left"

[[device]]
address = "AA:BB:CC:DD:EE:02"
address_type = "public"
alias = "Right"
gain = [1.0, 0.9, 0.95]

[[link]]
monitor = { edid = "<hash>", x11 = "DisplayPort-0" }
device = "AA:BB:CC:DD:EE:01"
mode = "ambilight"          # "fixed" | "effect" | "ambilight"

[link.fixed]
color = "#ff8800"
brightness = 100

[link.effect]
id = 1                      # rainbow_up
speed = 50
brightness = 80

[link.ambilight]
profile = "vivid"
brightness = 80

[[link]]
monitor = { edid = "<hash>", x11 = "DisplayPort-1" }
device = "AA:BB:CC:DD:EE:02"
mode = "effect"

[link.effect]
id = 2                      # rainbow_down
speed = 30
brightness = 60
```

### 11.1 Reference

| Key | Values | Default |
|---|---|---|
| `general.autostart` | true, false | false |
| `general.enable_bluetooth_on_start` | true, false | false |
| `general.language` | `auto`, `es`, `en` | `auto` |
| `general.adapter` | `auto` or an adapter address; Linux only | `auto` |
| `general.on_lock` | Lights included when the screen locks, blanks or sleeps: `ambilight`, `all`, `none` | `ambilight` |
| `general.lock_action` | `off`, `fixed` | `off` |
| `general.on_monitor_lost` | `off`, `fixed`, `keep` | `off` |
| `general.on_exit` | `off`, `fixed`, `keep` | `off` |
| `general.idle_color` | `#rrggbb`, used by `fixed` | `#ffb46b` |
| `general.flashing_accepted` | true, false | false |
| `favorites.colors` | List of `#rrggbb` | empty |
| `favorites.effects` | List of effect numbers | empty |
| `device.address` | Bluetooth address, unique | required |
| `device.address_type` | `public`, `random` | `public` |
| `device.alias` | 1 to 32 characters, unique | light name |
| `device.gain` | Three numbers from 0.2 to 1.0 | 1.0, 1.0, 1.0 |
| `device.gamma` | 1.0 to 3.0 | 2.2, *tune* |
| `link.monitor` | `edid` plus `x11`, `wayland` or `windows`; omitted for a light without a monitor | none |
| `link.device` | Address of a listed device, unique | required |
| `link.enabled` | true, false | true |
| `link.mode` | `fixed`, `effect`, `ambilight` | `fixed` |
| `link.fixed.color` | `#rrggbb` | `#ffb46b` |
| `link.fixed.brightness` | 0 to 100 | 100 |
| `link.effect.id` | 1 to 220 | 1 |
| `link.effect.speed` | 0 to 100 | 50 |
| `link.effect.brightness` | 0 to 100 | 100 |
| `link.ambilight.profile` | `balanced`, `vivid`, `cinema` | `vivid` |
| `link.ambilight.brightness` | 0 to 100 | 80 |
| `link.ambilight.saturation` | 0 to 200, or `auto` for the profile's value | `auto` |
| `link.ambilight.smoothing_ms` | 0 to 3000, or `auto` for the profile's value | `auto` |
| `link.ambilight.dark_scene` | `dim`, `off` | `dim` |
| `link.ambilight.dark_level` | 1 to 30 | 5 |

### 11.2 File rules

- Written to a temporary file in the same folder, then renamed over the old one. The last valid version is kept as `config.toml.bak`.
- An invalid file is reported with the key and line, and is never overwritten silently. The app starts with the backup, or without links, until the user fixes or resets it.
- Unknown keys, comments and order are kept.
- A newer `version` than supported is not opened for writing. Older versions are migrated after saving a copy.
- Changes made by hand apply when the engine restarts. If the file changed on disk since it was read, the app says so before writing.
- Pausing is not saved. It ends when the engine restarts.

## 12. Architecture

### 12.1 Processes and crates

Two programs, the same on both systems:

| Program | Role |
|---|---|
| `melk-led-sync` | Command line |
| `melk-led-sync-app` | `--background`: the **engine**, one per user, which owns Bluetooth, capture, tray and configuration. Without options: the **window**, a separate process that ends when closed. |

A failure in the window never affects the lights. Windows needs the separation anyway, because one program cannot behave well both as a console command and as a desktop app.

```
melk-led-sync (command line) ─┐
                              ├─ local channel ─ engine ─┬─ capture ─ pipeline ─┐
melk-led-sync-app (window) ───┘                           ├─ supervisor ─────────┼─ task, light A
                                                          └─ tray                └─ task, light B
```

| Crate | Responsibility | System-specific code |
|---|---|---|
| `melk-led-sync-core` | Pipeline, flash limiter, precedence, link rules, configuration, protocol encoding. No input or output. | No |
| `melk-led-sync-ipc` | Messages, client and server | Only the socket or pipe |
| `melk-led-sync-ble` | `Light` and `BluetoothControl` traits and their implementation | Yes |
| `melk-led-sync-capture` | `ScreenSource` trait; modules `x11`, later `portal` and `windows` | Yes |
| `melk-led-sync-platform` | System events, tray, autostart, paths, notifications | Yes |
| `melk-led-sync-engine` | Supervisor and light tasks; uses only the traits | No |
| `melk-led-sync-ui` | Window; uses only `melk-led-sync-ipc` and `melk-led-sync-core` | No |
| `melk-led-sync-app` | The two programs | Only at startup |

### 12.2 Runtime model

| Thread or task | Count | Responsibility |
|---|---|---|
| Main thread | 1 | Linux: waits for shutdown. Windows: message loop for tray and system events. |
| Tokio workers | 2 threads | One task per light, discovery, supervisor, local channel |
| Capture | Linux: 1 thread. Windows: 1 per captured monitor. | Capture and pipeline |
| Window | Separate process | Interface, with a background thread for the local channel |

- The supervisor and the pipeline publish to each light through separate channels that keep only the latest value. A light task uses the ambilight color only while ambilight is the wanted mode, so a late color cannot interrupt an effect.
- The flash limiter is shared by all lights.
- No blocking call runs on a Tokio worker.
- If capture fails, it restarts with the waits in 9.5. Losing access to the screen for a moment is normal and is not a failure.

| Trait | Operations |
|---|---|
| `ScreenSource` | List monitors, report changes, sample one as a 64x36 linear grid. Results: `Grid`, `Unchanged`, `Lost` (recreate) or `Unavailable` (with a reason). |
| `Light` | Open, write a command, delivery check, close after the final write, report events |
| `BluetoothControl` | State, turn on, list adapters where supported |
| `SystemEvents` | Lock, blank, suspend, resume, session end |

All of them have fake implementations, so behavior with several monitors and lights is tested without hardware.

### 12.3 Libraries

Versions published on 2026-12-20; `Cargo.lock` pins the exact ones.

| Need | Crate | Version | Used on |
|---|---|---|---|
| Bluetooth | `btleplug` | 0.13 | Both |
| Async runtime | `tokio` | 1.54 | Both |
| Window | `eframe` (egui), with the `glow` renderer and `accesskit` | 0.38 | Both |
| Tray | `tray-icon`, with the `ksni` feature and without GTK | 0.28 | Both |
| Local channel | `interprocess`, `serde_json` | 2.4, 1.0 | Both |
| Command line | `clap` | 4.6 | Both |
| Configuration | `serde`, `toml_edit` | 1.0, 0.25 | Both |
| Start on login, paths | `auto-launch`, `etcetera` | 0.6, 0.11 | Both |
| Errors and logs | `thiserror`, `tracing`, `tracing-appender` | 2.0, 0.1, 0.2 | Both |
| X11 capture | `x11rb` | 0.14 | Linux |
| System events, Bluetooth power | `zbus` | 6.8 | Linux |
| Wayland capture (v1.1) | `ashpd`, `pipewire` | 0.14, 0.10 | Linux |
| Capture (phase 2) | `windows-capture` | 2.0 | Windows |
| System interfaces (phase 2) | `windows` | 0.62, to match `btleplug` and `windows-capture` | Windows |

Reasons for the main choices:

- **`btleplug` instead of `bluer`:** it supports Linux and Windows, so there is one Bluetooth implementation to write and test. Its Windows side has open problems when reconnecting (13.4). The `Light` trait allows replacing it on one system only.
- **`eframe`:** one codebase, permissive license, no browser component. Tauri would add a web interface, and Slint has a more restrictive free license.
- **Own capture per system:** the general-purpose crate reviewed (`xcap`) returns whole images and opens a new X11 connection for each one.

Engineering rules:

- System-specific code is allowed only in the crates marked in 12.1, selected by target and not by Cargo features.
- From the first commit, the shared crates must also compile for Windows. This is a compile check only; nothing is tested there until phase 2.
- Minimum Rust version 1.95, set by `eframe`. Releases use a pinned version.
- `unsafe` is forbidden except in `melk-led-sync-capture` and `melk-led-sync-platform`, where each use explains why it is sound.
- Errors are classed as retryable, needing the user, or fatal. No `unwrap` outside tests.
- `cargo-deny` checks licenses and known vulnerabilities. Both packages include the licenses of third-party code.

### 12.4 Linux

**Capture on X11.** MIT-SHM reads of the root window, skipped when DAMAGE reports no change. Full reads of two 2560x1440 monitors at 10 per second move about 295 MB/s, and part of the cost appears in the Xorg process. M1 compares this with letting the X server scale the image first through XRender, and keeps the cheaper option that gives the same colors.

**Capture on Wayland (v1.1).** ScreenCast portal and PipeWire, with permission requested once and remembered. The saved permission token works only once, so the new one is stored after every start. Streams are matched to monitors by the position and size the portal reports.

| Desktop | Usual session | Ambilight |
|---|---|---|
| XFCE, Mint Cinnamon | X11 | v1.0 |
| Ubuntu 26.04 GNOME, Kubuntu 26.04, Debian 13 GNOME and KDE | Wayland | v1.1 |
| Cinnamon or XFCE on Wayland | Optional | Not available: no ScreenCast portal |

**Bluetooth.** No special group is needed on the reference machine. Turning it on first clears the software block and then sets the adapter's `Powered` property. In a remote session this can fail; the app shows the error and never asks for root.

**Tray.** Native on XFCE and KDE, through Mint's own service on Cinnamon, and through an extension that Ubuntu includes. Debian GNOME has none by default, so the no-tray behavior in 10.1 applies.

**Package:**

| Item | Location or rule |
|---|---|
| Programs | `/usr/bin/melk-led-sync`, `/usr/bin/melk-led-sync-app` |
| Menu entry, icons | `/usr/share/applications/<app-id>.desktop`, `/usr/share/icons/hicolor/` |
| Store metadata | `/usr/share/metainfo/<app-id>.metainfo.xml` |
| Help | Manual pages, and completions for bash, zsh and fish, generated from the command definitions |
| Licenses | `/usr/share/doc/melk-led-sync/` |
| Start on login | `~/.config/autostart/<app-id>.desktop`, with `TryExec` so that it does nothing after uninstalling |
| Log | `~/.local/state/melk-led-sync/`, 3 files of up to 2 MB |
| Installation scripts | None. No system service, group or device rule. |

- **Application ID:** one identifier for the menu entry, icon, metadata and portal, such as `io.github.<owner>.MelkLedSync`. It must be fixed before the first install, because changing it later breaks start-on-login and saved permissions.
- **Build:** `cargo-deb`, in a Debian 12 container (glibc 2.36), so one package covers every supported system.
- **Supported:** Debian 12 and 13, Ubuntu 24.04 and 26.04, Linux Mint 22 and 27; `amd64` only. If the v1.1 libraries do not build on Debian 12, the base moves to Ubuntu 24.04.
- **Dependencies:** linked libraries are detected automatically. The window also loads some at run time, which must be declared by hand:

```
Depends: $auto, bluez (>= 5.66), libegl1, libgl1, libxkbcommon0,
 libxkbcommon-x11-0, libx11-6, libx11-xcb1, libxcursor1, libxi6, libxrandr2,
 libwayland-client0, libwayland-egl1, libwayland-cursor0,
 default-dbus-session-bus | dbus-session-bus
```

- **Updates:** after an upgrade, the running engine notices and offers to restart. New versions are published as files with checksums. An APT repository is considered once releases are regular.
- **Removal** keeps the user's configuration.

Logs on both systems hold states, errors and timings, never screen content or colors over time. `MELK_LED_SYNC_LOG=debug` adds detail.

## 13. Windows (phase 2)

Phase 2 starts when v1.0 is in daily use on Linux. It is developed on Windows and must reach the same behavior. The decisions below come from documentation; nothing has been tried on Windows yet.

### 13.1 Scope

| Item | Decision |
|---|---|
| Supported | Windows 11 25H2 and 26H2, x64 |
| Best effort | Windows 10 22H2, until October 2027 |
| Not tested | ARM64 |
| New code | Capture, system events, autostart and paths, pipe security, Bluetooth power, installer |
| Unchanged | `melk-led-sync-core`, `melk-led-sync-engine`, `melk-led-sync-ui`, messages and commands |

### 13.2 Capture

DXGI Desktop Duplication, one per monitor in ambilight mode. Windows.Graphics.Capture is the fallback; Windows may then draw a colored border, and the app says so.

| Condition | Behavior |
|---|---|
| No new frame | Keep the previous grid |
| Access lost (resolution change, full-screen switch) | Recreate and hold the last color |
| Access denied (lock screen, permission prompt) | Hold the last color and retry afterwards |
| Too many programs capturing | Use the fallback and name the cause |
| Laptop with two graphics processors | Use the one that owns the monitor; otherwise the fallback |
| Rotated monitor | Rotate the grid before looking for black bars |
| HDR | Divide by the screen's SDR white level, set negatives to zero, then compress highlights |
| Protected video | Shown as black; the app reports protected content |

The program declares per-monitor scaling awareness and uses physical pixels everywhere. `windows-capture` already offers duplication with HDR formats; rotation and protected-content reporting were not found in its source and may need direct system calls.

### 13.3 System events

| Event | Source |
|---|---|
| Monitor change | `WM_DISPLAYCHANGE`, then list again after 500 ms |
| Lock and unlock | `WTSRegisterSessionNotification` |
| Display off | `GUID_SESSION_DISPLAY_STATUS` |
| Suspend and resume | `PBT_APMSUSPEND`, `PBT_APMRESUMEAUTOMATIC` |
| Bluetooth on or off | `Radio.StateChanged` |
| Sign-out or shutdown | Exit action during `WM_ENDSESSION` |

Windows gives about 2 s before suspending and does not let an app delay it, so the final write is not guaranteed. The lock action is therefore applied as soon as the display turns off.

Monitors are identified by EDID and device path. Names such as `\\.\DISPLAY1` are never stored, because they change.

### 13.4 Bluetooth

- Windows supports **one** Bluetooth radio, so the adapter setting is hidden. If it cannot serve both lights, the remedy is replacing it.
- Lights do not need pairing, but must be seen in a scan before the first connection.
- An app cannot force a disconnection; it releases the light and Windows closes the link shortly after.
- Delivery checks use uncached reads. The order between writes and reads is not documented, so 9.6 must be measured again, as must the 10 updates per second. The fallback is a fixed rate of 8 or less.
- `btleplug` has open reports about wrong states after failed or repeated connections. After any failure the app disconnects, searches again and confirms that `fff3` exists.
- **First task of phase 2:** 100 disconnections and reconnections with both lights. If it fails, Windows gets its own implementation of the `Light` trait.

### 13.5 Installation

| Item | Decision |
|---|---|
| Installer | Inno Setup, per user, without administrator rights |
| Configuration and logs | `%LOCALAPPDATA%\melk-led-sync\` |
| Start on login | The user's `Run` registry key; never recreated if the user disables it |
| Update | Asks the engine to quit, replaces the files, starts it again |
| Uninstall | Quits, removes start-on-login and keeps the configuration |
| Turn on Bluetooth | From a user click; if Windows does not allow it, opens its Bluetooth settings |
| Build | On a Windows runner, plus real tests on a physical PC |

**Signing.** Without a signature, Windows can warn about an unknown app or block it. This matters only if the app is given to other people. Signing costs money or needs an open-source program, and the certificate must belong to a person or company (section 19). Inno Setup asks commercial users to buy a license.

## 14. Non-functional requirements

Targets are checked on the reference machine with two linked monitors and two real lights. Phase 2 repeats them on Windows.

| Area | Target |
|---|---|
| Latency | With smoothing at 0: median up to 150 ms and 95% up to 250 ms from a screen change to the first different write. Time until its delivery check is also recorded. |
| CPU | Engine **plus the increase in Xorg or the compositor** under 3% of total CPU with two ambilight links; under 0.5% when no light uses ambilight |
| Memory | Engine under 120 MB; with the window open, under 300 MB in total, *tune* |
| Independence | Losing one light does not change the update rate of the other by more than 10% |
| Stability | 8 hours with two links: no crash, no upward trend in memory or check times |
| Recovery | Reconnected within 15 s of a light returning during the first minute, and within 45 s afterwards |
| Privacy | No screen content on disk, in logs or over the network. No telemetry or automatic update checks. |
| Privileges | Runs as the desktop user |

- **Latency:** a test window switches between two colors 100 times.
- **CPU and memory:** average over 10 minutes of full-screen video on both monitors, compared with the same video without the app.
- **Stability:** memory and check times are logged every minute.

## 15. Risks

| Risk | Impact | Mitigation |
|---|---|---|
| The adapter cannot keep up with two lights for hours | Slow or unstable colors | Delivery checks and lower rate (9.6); long tests in M2 and M3; a better adapter |
| Delivery checks take too much of the link | Fewer colors per second | Measured in M1; check less often |
| An effect flashes strongly | Discomfort or a photosensitive reaction | Notice on every unverified effect (8.5); 64 and 128 checked first |
| Effect names are wrong for this model | Wrong effect is played | Verified in M3 |
| X11 capture costs too much | High CPU use | Two methods compared in M1 |
| Desktops move to Wayland | No ambilight | v1.1 for GNOME and KDE |
| Lock detection differs per desktop | Lights stay on | Several signals combined (6.6); tested per desktop |
| `btleplug` is unreliable on Windows | Phase 2 takes longer | Tested first in phase 2; own implementation behind the trait |
| Windows needs change the shared code | Rework | Compile check from the first commit; traits already cover lost access and unchanged frames |
| Two lights show the same color differently | Uneven look | Per-light gain (F15) |
| Other models use different commands | Light does not react | Command set per model; shown as *untested* |

**Per-zone color.** The built-in moving effects suggest that the LEDs may be individually controlled inside the light. None of the projects reviewed has a command to do it from outside, and elkbledom states that only the whole strip can be controlled.

## 16. Testing

- **Unit:** the reference results in 8.3, black bars, saturation without hue change, smoothing at different intervals, dark level, flash limiter, precedence (6.5), link rules, monitor matching, command bytes, configuration migration.
- **Light task, simulated:** every sequence in 9.4, changes in the middle of one, late colors after an effect starts, unanswered checks, late connection success, and the final write.
- **Several monitors, simulated:** swapping and moving lights in every mode, also with one disconnected; different content gives different colors; one light failing; unplugging, swapping and identical EDIDs.
- **X11:** known images in a virtual X server (`Xvfb`).
- **Local channel and command line:** permissions, wrong version, malformed and oversized messages, exit codes, JSON, starting the engine on demand.
- **Every change:** format, `clippy` without warnings, tests without hardware, `cargo-deny`, and the Windows compile check for shared crates.

| Check | Mint 22 XFCE, X11 | Mint 27 Cinnamon, X11 | Debian 12, Ubuntu 24.04 | Ubuntu and Kubuntu 26.04, Wayland | Windows 11 |
|---|---|---|---|---|---|
| Phase | v1.0 | v1.0 | v1.0 | v1.0 without ambilight, v1.1 with it | v2.0 |
| Install, open, update, remove | Yes | Yes | Yes | Yes | Yes |
| Real lights, every mode change | Yes | – | – | Yes | Yes |
| Capture, tray, lock | Yes | Yes | – | Yes | Yes, also with HDR |
| Unplugged, rotated and scaled monitors | Yes | – | – | Yes | Yes |
| Suspend, Bluetooth off | Yes | – | – | Yes | Yes |
| Keyboard, screen reader, 200% | Yes | – | – | – | Yes |
| 8 hours | Yes | – | – | – | Yes |

Phase 2 also covers: entering and leaving a full-screen game 20 times, a permission prompt and the lock screen during ambilight, restarting Explorer, sign-out and shutdown, installing without administrator rights, and commands redirected to a file.

## 17. Milestones

| # | Milestone | Done when |
|---|---|---|
| M0 | Hardware check, Linux | **Done on 2026-12-20.** Rates measured with both lights; color, power, brightness and two effects confirmed by eye. |
| M1 | One monitor, one light, three modes | The engine and command line drive a real light in the three modes. The M1 tests in 9.8 are done, the capture method is chosen, and 100 scripted mode changes end in the right state. |
| M2 | Several monitors | Two links run independently on the real lights for 1 hour, in any mix of modes. Hotplug and failure tests pass. |
| M3 | Daily use | System events, reconnection, effects checked on the real light, 8-hour run passed. |
| M4 | Window and tray | Setup and all settings work without a terminal. |
| M5 | **v1.0 for Linux** | `.deb` tested on the supported systems, user guide in Spanish, section 18 met. |
| M6 | **v1.1 for Linux** | Ambilight on GNOME and KDE with Wayland. |
| W1 | Windows: feasibility | On a real PC: 100 reconnections with both lights, rate measured, two monitors captured. |
| W2 | Windows: engine | Every v1.0 command works, including system events. |
| W3 | Windows: window and tray | Same behavior as Linux. |
| W4 | **v2.0 for Windows** | Installer, tests of section 16 and section 18 met. |

M6 and phase 2 do not depend on each other, so their order can change.

### 17.1 Requirements by milestone

| Milestone | Requirements |
|---|---|
| M1 | F1, F2, F3, F4, F10, F11, F12, F13, F18, F19, F20, F33, F40, F41, F43, F45, F49; F30 in part |
| M2 | F5, F7, F46, F50 |
| M3 | F6, F9, F14, F15, F21, F22, F23, F24, F30 |
| M4 | F8, F25, F31, F32, F42, F44 |
| If time allows | F16, F17, F26, F47, F48 |

Every "must" requirement is needed for v1.0. A "should" requirement can be postponed only by an explicit decision.

## 18. Acceptance criteria

They apply to v1.0 on Linux and again to v2.0 on Windows.

1. With two monitors in ambilight (*Vivid*, 80%), full-screen red on one and blue on the other: within 1 s the last color sent to each light has the expected channel at 200 or more and the others at 10 or less. The first changes reach both lights at most 150 ms apart.
2. Swapping the content swaps the lights' colors.
3. Powering off one light does not interrupt the other. When it returns, it resumes without user action, within the times in section 14.
4. Unplugging and replugging a monitor keeps its assignment.
5. With *Start when I log in* enabled, both lights return to their monitors after restarting the computer.
6. Two identical lights can be told apart and assigned using only *Blink*.
7. A 2.39:1 film gives the same color with and without its bars, within 5 of 255 per channel after 2 s. Subtitles change it by 5 at most.
8. With one monitor and one light, setup takes at most three clicks once the light is found, not counting the start-on-login question.
9. Each light can change between the three modes from the window, the tray and the command line, without affecting the other.
10. One light can play an effect while the other runs ambilight.
11. Turning a light off and on, or restarting the app, restores its last mode and settings.
12. Clips alternating black/white, red/black and red/blue 10 times per second, on one light and on both, never exceed the limits in 8.5 in the log of colors sent.
13. In a 10 s fade from gray to black, the brightest channel sent never rises.
14. With the computer locked, ambilight lights apply the lock action within 2 s, and fixed colors and effects continue.
15. Quitting with the exit action *off* leaves both lights off, 20 times out of 20.
16. After swapping the two lights physically, one *Swap lights* action puts each screen's mode and colors back on the light behind it, within 1 s and without reconnecting.
17. The targets in section 14 are met.

## 19. Open decisions

None of these blocks M1, except the application ID, which is needed before the first installation.

| Decision | Proposal | Needed by |
|---|---|---|
| Personal use or distribution to others | Design for both; decide before paying for signing | M5 |
| Product name and application ID | Project name is `melk-led-sync`; check the application ID for conflicts | First install |
| "Ambilight" as a label | Keep it for personal use; check trademark use before publishing | M5 |
| Wayland (M6) before or after Windows | Before, if others will use the Linux version | M5 |
| License | MIT; add the license file before the first code | M1 |
| Windows test PC | Physical, with Bluetooth and two monitors | W1 |
| Windows signing, and in whose name | Only if distributed | W4 |

## 20. Later

- Edge sampling, link groups, presets, renaming effects, hotkey (if not done in v1.0).
- One adapter per light on Linux.
- Per-zone color, if a way is found.
- Music mode, schedules, and other light families.
- Several lights on one monitor, for example left and right sides.

## 21. Sources

Consulted by the reviews on 2026-12-20:

- **Protocol:** [elkbledom](https://github.com/dave-code-ruiz/elkbledom), including reports [#96](https://github.com/dave-code-ruiz/elkbledom/issues/96) (silent lights), [#127](https://github.com/dave-code-ruiz/elkbledom/issues/127) (effect names), [#157](https://github.com/dave-code-ruiz/elkbledom/issues/157) (speed after effect) and [#163](https://github.com/dave-code-ruiz/elkbledom/pull/163) (init turns the light off); [melk-ble](https://github.com/achevalet/melk-ble).
- **Libraries:** [btleplug](https://github.com/deviceplug/btleplug), with [#551](https://github.com/deviceplug/btleplug/issues/551) on Windows reconnection; [interprocess](https://docs.rs/interprocess/2.4.11); [windows-capture](https://docs.rs/windows-capture/2.0.1); [tray-icon](https://docs.rs/tray-icon/0.28.0); [cargo-deb](https://github.com/kornelski/cargo-deb).
- **Linux:** [ScreenCast portal](https://github.com/flatpak/xdg-desktop-portal/blob/main/data/org.freedesktop.portal.ScreenCast.xml), [Ubuntu 26.04 notes](https://documentation.ubuntu.com/release-notes/26.04/summary-for-lts-users/), [Mint portal](https://github.com/linuxmint/xdg-desktop-portal-xapp/blob/master/data/xapp.portal).
- **Windows:** [Desktop Duplication](https://learn.microsoft.com/en-us/windows/win32/direct3ddxgi/desktop-dup-api), [Bluetooth limits](https://learn.microsoft.com/en-us/windows-hardware/drivers/bluetooth/bluetooth-faq), [GATT client](https://learn.microsoft.com/en-us/windows/apps/develop/devices-sensors/gatt-client), [suspend event](https://learn.microsoft.com/en-us/windows/win32/power/pbt-apmsuspend), [SmartScreen](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation), [Inno Setup](https://jrsoftware.org/isinfo.php).
- **Safety:** [WCAG 2.2, three flashes](https://www.w3.org/WAI/WCAG22/Understanding/three-flashes-or-below-threshold.html).
