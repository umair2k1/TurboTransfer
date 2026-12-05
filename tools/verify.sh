#!/usr/bin/env bash
set -euo pipefail

PROJECT_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$PROJECT_ROOT"

GIT_DIR="$(git rev-parse --git-dir 2>/dev/null || echo ".git")"
STAMP_FILE="${GIT_DIR}/turbotransfer-verify-stamp.json"
NEEDS_FILE="${GIT_DIR}/turbotransfer-needs-verify"

CODE_PATHS=(
    "core"
    "tui"
    "cli"
    "android/app/src"
    "android/app/build.gradle.kts"
    "android/build.gradle.kts"
    "android/gradle"
    "Cargo.toml"
    "Cargo.lock"
)

sha256_stdin() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum | awk '{print $1}'
    else
        shasum -a 256 | awk '{print $1}'
    fi
}

sha256_file() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1"
    else
        shasum -a 256 "$1"
    fi
}

compute_code_state_hash() {
    {
        git rev-parse HEAD 2>/dev/null || echo "NO_HEAD"
        git -c core.quotePath=false status --porcelain -- "${CODE_PATHS[@]}" 2>/dev/null || true
        git diff HEAD -- "${CODE_PATHS[@]}" 2>/dev/null || git diff -- "${CODE_PATHS[@]}" 2>/dev/null || true
        while IFS= read -r -d '' f; do
            if [[ -n "$f" && -f "$f" ]]; then
                sha256_file "$f"
            fi
        done < <(git -c core.quotePath=false ls-files -z --others --exclude-standard -- "${CODE_PATHS[@]}" 2>/dev/null || true)
    } | sha256_stdin
}

has_dirty_code() {
    [[ -n "$(git status --porcelain -- "${CODE_PATHS[@]}" 2>/dev/null || true)" ]]
}

read_stamp_field() {
    local field="$1"
    if command -v jq >/dev/null 2>&1; then
        jq -r ".${field} // \"\"" "$STAMP_FILE" 2>/dev/null || true
    elif command -v python3 >/dev/null 2>&1; then
        python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); print(d.get(sys.argv[2],""))' "$STAMP_FILE" "$field" 2>/dev/null || true
    else
        echo ""
    fi
}

check_stamp() {
    local current_hash stamped_hash stamped_status current_head recorded_head
    if ! has_dirty_code; then
        if [[ ! -f "$NEEDS_FILE" ]]; then
            echo "CLEAN"
            return 0
        fi
        current_head="$(git rev-parse HEAD 2>/dev/null || echo "")"
        recorded_head="$(cat "$NEEDS_FILE" 2>/dev/null || echo "")"
        # If edits were reverted cleanly back to the recorded HEAD, clear stale marker.
        if [[ -n "$current_head" && "$current_head" == "$recorded_head" ]]; then
            rm -f "$NEEDS_FILE"
            echo "CLEAN"
            return 0
        fi
    fi

    if [[ ! -f "$STAMP_FILE" ]]; then
        echo "MISSING"
        return 1
    fi
    current_hash="$(compute_code_state_hash)"
    stamped_hash="$(read_stamp_field stateHash)"
    stamped_status="$(read_stamp_field status)"
    if [[ "$stamped_status" == "pass" && "$stamped_hash" == "$current_hash" ]]; then
        echo "OK"
        return 0
    fi
    echo "STALE"
    return 1
}

MODE="quick"
REQUIRE_PHONE=0
SKIP_ANDROID=0

while [[ $# -gt 0 ]]; do
    case "$1" in
        --quick)
            MODE="quick"
            shift
            ;;
        --full)
            MODE="full"
            shift
            ;;
        --require-phone)
            REQUIRE_PHONE=1
            shift
            ;;
        --skip-android)
            SKIP_ANDROID=1
            shift
            ;;
        --check-stamp)
            check_stamp
            exit $?
            ;;
        --print-hash)
            compute_code_state_hash
            exit 0
            ;;
        -h|--help)
            cat <<'EOF'
Usage: ./tools/verify.sh [--quick|--full] [--require-phone] [--skip-android] [--check-stamp]
  --quick          Core Rust tests on phone (or local cargo check if offline), fresh UniFFI sync if core/ changed, Android unit tests & debug APK, plus TUI build if core/ or tui/ changed
  --full           Full verification: core+cli Rust tests on phone, Android unit tests & debug APK, and release TUI build
  --require-phone  Fail instead of skipping phone Rust tests when Snapdragon 8 Elite is offline
  --skip-android   Skip Android Gradle unit tests & debug APK build
  --check-stamp    Check if current code changes already passed verification (used by Stop hook)
EOF
            exit 0
            ;;
        *)
            echo "Unknown option: $1" >&2
            exit 1
            ;;
    esac
done

RUST_RESULT="not_run"
ANDROID_RESULT="not_run"
TUI_RESULT="not_run"
PHONE_ONLINE=0

if ./tools/phone-builder.sh status >/dev/null 2>&1; then
    PHONE_ONLINE=1
fi

CORE_CHANGED=0
if [[ -n "$(git status --porcelain -- core 2>/dev/null || true)" ]]; then
    CORE_CHANGED=1
fi

TUI_CHANGED=0
if [[ -n "$(git status --porcelain -- tui 2>/dev/null || true)" ]]; then
    TUI_CHANGED=1
fi

echo "=== TurboTransfer Verification Gate (${MODE}) ==="

echo "[1/3] Checking Rust crates..."
if [[ "$PHONE_ONLINE" -eq 1 ]]; then
    if [[ "$CORE_CHANGED" -eq 1 ]]; then
        echo "  -> core/ changed; rebuilding UniFFI shared library & Kotlin bindings before Android checks..."
        ./tools/phone-builder.sh build-core
    fi
    if [[ "$MODE" == "full" ]]; then
        ./tools/phone-builder.sh test workspace
        RUST_RESULT="pass_phone_core_and_cli"
    else
        ./tools/phone-builder.sh test turbotransfer-core
        RUST_RESULT="pass_phone_core"
    fi
else
    if [[ "$REQUIRE_PHONE" -eq 1 ]]; then
        echo "ERROR: Phone builder is offline and --require-phone was set." >&2
        exit 1
    fi
    echo "NOTE: Snapdragon 8 Elite phone builder is offline; running lightweight local 'cargo check --workspace' instead of heavy laptop test suite."
    cargo check --workspace
    RUST_RESULT="pass_local_check_phone_offline"
fi

if [[ "$SKIP_ANDROID" -eq 0 ]]; then
    echo "[2/3] Running Android Kotlin unit tests & assembling debug APK..."
    (cd "$PROJECT_ROOT/android" && ./gradlew testDebugUnitTest assembleDebug)
    ANDROID_RESULT="pass"
else
    ANDROID_RESULT="skipped"
fi

if [[ "$MODE" == "full" || "$CORE_CHANGED" -eq 1 || "$TUI_CHANGED" -eq 1 ]]; then
    echo "[3/3] Building desktop TUI release binary..."
    cargo build --release -p turbotransfer-tui
    TUI_RESULT="pass"
else
    echo "[3/3] Skipping release TUI build (core/ & tui/ unchanged in --quick mode)."
    TUI_RESULT="skipped_unchanged"
fi

STATE_HASH="$(compute_code_state_hash)"
TIMESTAMP="$(date -u +"%Y-%m-%dT%H:%M:%SZ")"

if command -v jq >/dev/null 2>&1; then
    jq -n \
        --arg status "pass" \
        --arg mode "$MODE" \
        --arg stateHash "$STATE_HASH" \
        --arg timestamp "$TIMESTAMP" \
        --arg rust "$RUST_RESULT" \
        --arg android "$ANDROID_RESULT" \
        --arg tui "$TUI_RESULT" \
        '{status: $status, mode: $mode, stateHash: $stateHash, timestamp: $timestamp, rust: $rust, android: $android, tui: $tui}' \
        > "$STAMP_FILE"
elif command -v python3 >/dev/null 2>&1; then
    python3 - "$STAMP_FILE" "pass" "$MODE" "$STATE_HASH" "$TIMESTAMP" "$RUST_RESULT" "$ANDROID_RESULT" "$TUI_RESULT" <<'PY'
import json, sys
out, status, mode, h, ts, rust, android, tui = sys.argv[1:]
with open(out, "w", encoding="utf-8") as f:
    json.dump({"status": status, "mode": mode, "stateHash": h, "timestamp": ts, "rust": rust, "android": android, "tui": tui}, f, indent=2)
    f.write("\n")
PY
else
    echo "ERROR: Either 'jq' or 'python3' is required to write verification stamps." >&2
    exit 1
fi

rm -f "$NEEDS_FILE"

echo "=== Verification PASSED ==="
cat "$STAMP_FILE"
