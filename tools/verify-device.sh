#!/usr/bin/env bash
set -euo pipefail

PROJECT_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$PROJECT_ROOT"

SKIP_BUILD=0
REQUIRE_UNLOCKED=0
OUT_DIR="${PROJECT_ROOT}/build/device-smoke"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --skip-build)
            SKIP_BUILD=1
            shift
            ;;
        --require-unlocked)
            REQUIRE_UNLOCKED=1
            shift
            ;;
        --out-dir)
            if [[ $# -lt 2 || -z "${2:-}" ]]; then
                echo "ERROR: --out-dir requires a directory argument." >&2
                exit 1
            fi
            OUT_DIR="$2"
            shift 2
            ;;
        -h|--help)
            cat <<'EOF'
Usage: ./tools/verify-device.sh [--skip-build] [--require-unlocked] [--out-dir DIR]
Deploys TurboTransfer to a connected ADB phone/emulator, exercises MainActivity smoke
intents, captures UI layout + screenshots, and verifies Receive activation & logcat.
EOF
            exit 0
            ;;
        *)
            echo "Unknown option: $1" >&2
            exit 1
            ;;
    esac
done

if [[ -n "${ADB:-}" && -x "${ADB}" ]]; then
    ADB_BIN="$ADB"
elif command -v adb >/dev/null 2>&1; then
    ADB_BIN="$(command -v adb)"
elif [[ -x "$HOME/.local/bin/adb" ]]; then
    ADB_BIN="$HOME/.local/bin/adb"
elif [[ -x "$HOME/Android/Sdk/platform-tools/adb" ]]; then
    ADB_BIN="$HOME/Android/Sdk/platform-tools/adb"
else
    echo "ERROR: 'adb' executable not found on PATH or standard SDK locations." >&2
    exit 1
fi

adb_cmd() {
    if [[ -n "${ANDROID_SERIAL:-}" ]]; then
        "$ADB_BIN" -s "$ANDROID_SERIAL" "$@"
    else
        "$ADB_BIN" "$@"
    fi
}

STATE="$(adb_cmd get-state 2>/dev/null || true)"
if [[ "$STATE" != "device" ]]; then
    echo "ERROR: No online ADB device connected (state: '${STATE:-none}')." >&2
    exit 1
fi

SERIAL="$(adb_cmd get-serialno 2>/dev/null || true)"
mkdir -p "$OUT_DIR"

if [[ "$SKIP_BUILD" -eq 0 ]]; then
    ./tools/phone-builder.sh deploy
else
    echo "Installing already-assembled Debug APK..."
    (cd "$PROJECT_ROOT/android" && ./gradlew installDebug)
fi

# Wake screen and dismiss insecure keyguard if possible.
adb_cmd shell input keyevent KEYCODE_WAKEUP >/dev/null 2>&1 || true
adb_cmd shell wm dismiss-keyguard >/dev/null 2>&1 || true

adb_cmd logcat -c
adb_cmd shell am force-stop com.turbotransfer >/dev/null 2>&1 || true
sleep 1
adb_cmd shell am start -n com.turbotransfer/.MainActivity >/dev/null
sleep 3

capture_ui() {
    local tag="$1"
    local layout_ok=0
    local screen_ok=0

    if command -v android >/dev/null 2>&1; then
        if android layout --device "$SERIAL" --no-idle --pretty --output "${OUT_DIR}/${tag}_layout.json" >/dev/null 2>&1; then
            layout_ok=1
        fi
        if android screen capture --device "$SERIAL" --annotate --output "${OUT_DIR}/${tag}_screen.png" >/dev/null 2>&1; then
            screen_ok=1
        fi
    fi

    if [[ "$layout_ok" -eq 0 ]]; then
        adb_cmd shell uiautomator dump "/sdcard/${tag}_layout.xml" >/dev/null 2>&1 || true
        adb_cmd pull "/sdcard/${tag}_layout.xml" "${OUT_DIR}/${tag}_layout.xml" >/dev/null 2>&1 || true
        adb_cmd shell rm -f "/sdcard/${tag}_layout.xml" >/dev/null 2>&1 || true
    fi

    if [[ "$screen_ok" -eq 0 ]]; then
        adb_cmd exec-out screencap -p > "${OUT_DIR}/${tag}_screen.png"
    fi

    if [[ ! -s "${OUT_DIR}/${tag}_screen.png" ]]; then
        echo "ERROR: Failed to capture non-empty screenshot for '${tag}'." >&2
        return 1
    fi
}

is_keyguard_locked() {
    if adb_cmd shell dumpsys window 2>/dev/null | grep -E -q "isKeyguardShowing=true|mDreamingLockscreen=true"; then
        return 0
    fi
    if [[ -f "${OUT_DIR}/02_hub_receive_layout.json" ]] && grep -q "keyguard_slider_layout" "${OUT_DIR}/02_hub_receive_layout.json"; then
        return 0
    fi
    return 1
}

echo "Capturing initial MainActivity UI..."
capture_ui "01_hub_initial"

echo "Triggering MainActivity ENTER_RECEIVE smoke intent..."
adb_cmd shell am start -n com.turbotransfer/.MainActivity --activity-single-top -a com.turbotransfer.ENTER_RECEIVE >/dev/null
sleep 2
capture_ui "02_hub_receive"

echo "Stopping Receive mode via STOP_RECEIVE intent..."
adb_cmd shell am start -n com.turbotransfer/.MainActivity --activity-single-top -a com.turbotransfer.STOP_RECEIVE >/dev/null
sleep 1

echo "Checking logcat and Receive UI activation..."
adb_cmd logcat -d > "${OUT_DIR}/logcat.txt"

if grep -E -q "FATAL EXCEPTION|ANR in com\.turbotransfer|UnsatisfiedLinkError|RUST_PANIC|panicked at" "${OUT_DIR}/logcat.txt"; then
    echo "ERROR: Runtime crash or panic detected in logcat!" >&2
    grep -n -C 5 -E "FATAL EXCEPTION|ANR in com\.turbotransfer|UnsatisfiedLinkError|RUST_PANIC|panicked at" "${OUT_DIR}/logcat.txt" | head -n 60 >&2
    exit 1
fi

if ! grep -q "Intent action received: ENTER_RECEIVE" "${OUT_DIR}/logcat.txt"; then
    echo "ERROR: MainActivity did not log ENTER_RECEIVE intent handling." >&2
    exit 1
fi

UI_STATUS="verified"
if is_keyguard_locked; then
    if [[ "$REQUIRE_UNLOCKED" -eq 1 ]]; then
        echo "ERROR: Device is lock-screen protected and --require-unlocked was set." >&2
        exit 1
    fi
    UI_STATUS="skipped_locked"
    echo "NOTE: Device is lock-screen protected (Keyguard active). Logcat + intent + process checks passed; unlock the screen to inspect live Compose UI screenshots."
else
    if [[ -f "${OUT_DIR}/02_hub_receive_layout.json" ]]; then
        if ! grep -qi "Listening" "${OUT_DIR}/02_hub_receive_layout.json"; then
            echo "ERROR: Receive layout dump did not show 'Listening' UI state." >&2
            exit 1
        fi
    elif [[ -f "${OUT_DIR}/02_hub_receive_layout.xml" ]]; then
        if ! grep -qi "Listening" "${OUT_DIR}/02_hub_receive_layout.xml"; then
            echo "ERROR: Receive UI XML dump did not show 'Listening' UI state." >&2
            exit 1
        fi
    fi
fi

if ! adb_cmd shell pidof com.turbotransfer >/dev/null 2>&1; then
    echo "ERROR: com.turbotransfer process is not running after smoke test." >&2
    exit 1
fi

echo "Device smoke verification PASSED (UI_STATUS=${UI_STATUS})."
echo "Artifacts saved in: $OUT_DIR"
ls -la "$OUT_DIR"
