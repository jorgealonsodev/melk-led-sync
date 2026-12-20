#!/usr/bin/env bash
# Repeatable quick check: build, launch the native preview in a private,
# dynamically allocated Xvfb display, verify it stays alive, capture only the
# preview's own window by PID, and validate the PNG screenshot. Logs and
# artifacts live in a private mktemp directory that is printed on success.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
BIN="$ROOT/target/debug/melk-led-sync-ui"
SCRIPT_PATH="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/$(basename "${BASH_SOURCE[0]}")"

if [[ "${1:-}" == "--inner" ]]; then
    shift
    SHOT="$1"
    APP_LOG="$2"
    app_pid=""
    cleanup() {
        if [[ -n "$app_pid" ]]; then
            kill "$app_pid" 2>/dev/null || true
            wait "$app_pid" 2>/dev/null || true
        fi
    }
    trap cleanup EXIT

    if [[ -z "${DISPLAY:-}" ]]; then
        echo "No DISPLAY provided; run quick-check.sh directly" >&2
        exit 1
    fi
    if [[ ! -x "$BIN" ]]; then
        echo "Preview executable not found: $BIN" >&2
        exit 1
    fi

    env -u WAYLAND_DISPLAY XDG_SESSION_TYPE=x11 LIBGL_ALWAYS_SOFTWARE=1 \
        "$BIN" >"$APP_LOG" 2>&1 &
    app_pid=$!

    window_id=""
    width=""
    height=""
    for _ in $(seq 1 100); do
        if ! kill -0 "$app_pid" 2>/dev/null; then
            echo "Preview exited early; see $APP_LOG" >&2
            cat "$APP_LOG" >&2
            exit 1
        fi
        while IFS= read -r candidate; do
            [[ -n "$candidate" ]] || continue
            candidate_pid="$(xdotool getwindowpid "$candidate" 2>/dev/null || true)"
            [[ "$candidate_pid" == "$app_pid" ]] || continue
            geometry="$(xdotool getwindowgeometry --shell "$candidate" 2>/dev/null || true)"
            candidate_width="$(awk -F= '$1 == "WIDTH" { print $2; exit }' <<<"$geometry")"
            candidate_height="$(awk -F= '$1 == "HEIGHT" { print $2; exit }' <<<"$geometry")"
            map_state="$(xwininfo -id "$candidate" 2>/dev/null |
                awk -F: '/Map State/ { gsub(/^[ \t]+/, "", $2); print $2; exit }' || true)"
            if [[ "$map_state" == "IsViewable" ]] &&
                [[ "$candidate_width" =~ ^[0-9]+$ ]] && ((candidate_width >= 320)) &&
                [[ "$candidate_height" =~ ^[0-9]+$ ]] && ((candidate_height >= 240)); then
                window_id="$candidate"
                width="$candidate_width"
                height="$candidate_height"
                break
            fi
        done < <(xdotool search --onlyvisible --pid "$app_pid" 2>/dev/null || true)
        if [[ -n "$window_id" ]]; then
            break
        fi
        sleep 0.1
    done

    if [[ -z "$window_id" ]]; then
        echo "Preview window for PID $app_pid did not appear; see $APP_LOG" >&2
        cat "$APP_LOG" >&2
        exit 1
    fi

    # Let the first frames settle, then re-verify ownership and liveness.
    sleep 0.5
    if ! kill -0 "$app_pid" 2>/dev/null; then
        echo "Preview exited before screenshot; see $APP_LOG" >&2
        cat "$APP_LOG" >&2
        exit 1
    fi
    window_pid="$(xdotool getwindowpid "$window_id" 2>/dev/null || true)"
    if [[ "$window_pid" != "$app_pid" ]]; then
        echo "Window $window_id is not owned by preview PID $app_pid (got ${window_pid:-none})" >&2
        exit 1
    fi

    if ! import -window "$window_id" "$SHOT"; then
        echo "Failed to capture preview window $window_id" >&2
        exit 1
    fi
    if ! kill -0 "$app_pid" 2>/dev/null; then
        echo "Preview exited during screenshot; see $APP_LOG" >&2
        cat "$APP_LOG" >&2
        exit 1
    fi

    if [[ ! -s "$SHOT" ]]; then
        echo "Screenshot is missing or empty: $SHOT" >&2
        exit 1
    fi
    dims="$(identify -format '%w %h' "$SHOT" 2>/dev/null || true)"
    shot_width=""
    shot_height=""
    IFS=' ' read -r shot_width shot_height <<<"$dims" || true
    colors="$(identify -format '%k' "$SHOT" 2>/dev/null || true)"
    image_type="$(identify -format '%m' "$SHOT" 2>/dev/null || true)"
    if [[ "$image_type" != "PNG" ]] ||
        [[ ! "$shot_width" =~ ^[0-9]+$ ]] || ((shot_width < 320)) ||
        [[ ! "$shot_height" =~ ^[0-9]+$ ]] || ((shot_height < 240)) ||
        [[ ! "$colors" =~ ^[0-9]+$ ]] || ((colors < 16)); then
        echo "Screenshot failed validation (type=${image_type:-unknown}, size=${shot_width:-?}x${shot_height:-?}, colors=${colors:-?}): $SHOT" >&2
        exit 1
    fi
    if [[ "$shot_width" != "$width" || "$shot_height" != "$height" ]]; then
        echo "Screenshot size ${shot_width}x${shot_height} does not match preview window ${width}x${height}: $SHOT" >&2
        exit 1
    fi

    echo "Preview running (PID $app_pid, window $window_id ${width}x${height}); screenshot: $SHOT"
    exit 0
fi

WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/melk-led-sync-ui-quick-check.XXXXXX")"
SHOT="${MELK_PREVIEW_SCREENSHOT:-$WORK_DIR/preview.png}"
APP_LOG="$WORK_DIR/app.log"
XVFB_LOG="$WORK_DIR/xvfb.log"

if [[ "${MELK_PREVIEW_SKIP_BUILD:-0}" != "1" ]]; then
    if ! cargo build --offline --manifest-path "$ROOT/Cargo.toml" -p melk-led-sync-ui; then
        echo "Cargo build failed; set MELK_PREVIEW_SKIP_BUILD=1 to use existing $BIN" >&2
        exit 1
    fi
fi
if [[ ! -x "$BIN" ]]; then
    echo "Preview executable not found: $BIN" >&2
    exit 1
fi

set +e
xvfb-run -a -e "$XVFB_LOG" -s "-screen 0 1280x800x24" \
    bash "$SCRIPT_PATH" --inner "$SHOT" "$APP_LOG"
status=$?
set -e
if ((status != 0)); then
    echo "Quick check failed (exit $status); app log: $APP_LOG, Xvfb log: $XVFB_LOG" >&2
    if [[ -s "$APP_LOG" ]]; then
        cat "$APP_LOG" >&2
    fi
    exit "$status"
fi
echo "Logs: $WORK_DIR"
