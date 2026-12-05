#!/usr/bin/env bash
set -euo pipefail

PROJECT_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PORT="${TURBO_PHONE_PORT:-8022}"
KEY_PATH="${TURBO_PHONE_KEY:-$HOME/.ssh/id_turbotransfer}"

if [[ -n "${ADB:-}" && -x "${ADB}" ]]; then
    ADB_BIN="$ADB"
elif command -v adb >/dev/null 2>&1; then
    ADB_BIN="$(command -v adb)"
elif [[ -x "$HOME/.local/bin/adb" ]]; then
    ADB_BIN="$HOME/.local/bin/adb"
elif [[ -x "$HOME/Android/Sdk/platform-tools/adb" ]]; then
    ADB_BIN="$HOME/Android/Sdk/platform-tools/adb"
else
    echo "Error: 'adb' not found on PATH or standard SDK locations." >&2
    exit 1
fi

adb_cmd() {
    if [[ -n "${ANDROID_SERIAL:-}" ]]; then
        "$ADB_BIN" -s "$ANDROID_SERIAL" "$@"
    else
        "$ADB_BIN" "$@"
    fi
}

ensure_device() {
    local state
    state="$(adb_cmd get-state 2>/dev/null || true)"
    if [[ "$state" != "device" ]]; then
        echo "Error: No authorized Android device connected via ADB (state: '${state:-none}')." >&2
        echo "Connect your Snapdragon 8 Elite phone over USB/ADB and accept USB debugging." >&2
        return 1
    fi
}

ensure_tunnel() {
    ensure_device
    adb_cmd forward "tcp:${PORT}" "tcp:8022" >/dev/null
}

# Build common SSH/SCP flags using Bash 3.2-safe positional assembly.
# Usage: run_ssh_tool <ssh|scp> [extra_flags...] -- <tool_args...>
run_ssh() {
    ensure_tunnel
    local opts=(-p "$PORT" -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o BatchMode=yes -o ConnectTimeout=2)
    if [[ -f "$KEY_PATH" ]]; then
        opts+=(-i "$KEY_PATH")
    fi
    ssh "${opts[@]}" "$@"
}

run_scp() {
    ensure_tunnel
    local opts=(-O -P "$PORT" -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o BatchMode=yes -o ConnectTimeout=2)
    if [[ -f "$KEY_PATH" ]]; then
        opts+=(-i "$KEY_PATH")
    fi
    scp "${opts[@]}" "$@"
}

ssh_cmd() {
    run_ssh localhost "$@"
}

sync_source() {
    echo "Syncing source files to Snapdragon 8 Elite..."
    tar -czf - \
        --exclude=target \
        --exclude=.git \
        --exclude=android/.gradle \
        --exclude=android/build \
        --exclude=android/app/build \
        --exclude=received_files \
        --exclude='*.apk' \
        --exclude='*.log' \
        -C "$PROJECT_ROOT" core tui cli Cargo.toml Cargo.lock | \
        run_ssh localhost "mkdir -p ~/turbotransfer && tar -xzf - -C ~/turbotransfer"

    ssh_cmd "rm -rf ~/turbotransfer/transport ~/turbotransfer/windows ~/turbotransfer/core/tests/multipath_tests.rs ~/turbotransfer/core/src/scheduler/multipath.rs ~/turbotransfer/core/src/scheduler/metrics.rs ~/turbotransfer/core/src/scheduler/buffer_pool.rs ~/turbotransfer/core/src/transfer/session.rs ~/turbotransfer/core/src/util/telemetry.rs ~/turbotransfer/core/src/transport/usb.rs ~/turbotransfer/tui/src/app.rs" 2>/dev/null || true
    echo "  -> Synced!"
}

COMMAND="${1:-build-core}"

case "$COMMAND" in
    status)
        echo "Checking Snapdragon 8 Elite Node Status..."
        ssh_cmd "uname -m && rustc --version && cargo --version"
        ;;
    shell)
        exec run_ssh localhost
        ;;
    clean)
        echo "Cleaning target build cache on phone..."
        ssh_cmd "cd ~/turbotransfer && cargo clean"
        ;;
    sync)
        sync_source
        ;;
    build-core)
        sync_source
        echo "Building 'turbotransfer-core' natively on 8 Snapdragon Oryon Cores..."
        ssh_cmd "cd ~/turbotransfer && cargo build --release -p turbotransfer-core && cargo run --release --bin uniffi-bindgen"

        DEST_DIR="$PROJECT_ROOT/android/app/src/main/jniLibs/arm64-v8a"
        mkdir -p "$DEST_DIR"
        echo "Pulling compiled shared library into jniLibs/arm64-v8a..."
        run_scp "localhost:turbotransfer/target/release/libturbotransfer_core.so" "$DEST_DIR/libturbotransfer_core.so"

        KT_DEST_DIR="$PROJECT_ROOT/android/app/src/main/java/uniffi/turbotransfer_core"
        mkdir -p "$KT_DEST_DIR"
        echo "Pulling generated turbotransfer_core.kt..."
        run_scp "localhost:turbotransfer_uniffi_out/uniffi/turbotransfer_core/turbotransfer_core.kt" "$KT_DEST_DIR/turbotransfer_core.kt"
        echo "Core build & sync complete!"
        ;;
    build)
        sync_source
        PACKAGE="${2:-turbotransfer-core}"
        RELEASE_FLAG=""
        if [[ "${3:-}" == "--release" ]]; then
            RELEASE_FLAG="--release"
        fi
        echo "Building '$PACKAGE' on Snapdragon 8 Elite..."
        ssh_cmd "cd ~/turbotransfer && cargo build ${RELEASE_FLAG} -p ${PACKAGE}"
        ;;
    deploy|install-app)
        "$0" build-core
        echo "Assembling & installing Android APK on phone..."
        (cd "$PROJECT_ROOT/android" && ./gradlew installDebug)
        echo "Launching TurboTransfer on phone..."
        adb_cmd shell am start -n com.turbotransfer/.MainActivity
        echo "TurboTransfer is live on phone!"
        ;;
    test)
        sync_source
        PACKAGE="${2:-turbotransfer-core}"
        FILTER="${3:-}"
        if [[ "$PACKAGE" == "workspace" ]]; then
            PKG_FLAG="-p turbotransfer-core -p turbotransfer-cli"
        else
            PKG_FLAG="-p $PACKAGE"
        fi
        if [[ -n "$FILTER" ]]; then
            FILTER_FLAG="-- $FILTER --nocapture"
        else
            FILTER_FLAG="-- --nocapture"
        fi
        echo "Executing Rust test suite natively on Snapdragon 8 Elite..."
        ssh_cmd "cd ~/turbotransfer && cargo test ${PKG_FLAG} ${FILTER_FLAG}"
        ;;
    bench)
        sync_source
        PACKAGE="${2:-turbotransfer-core}"
        echo "Running performance benchmarks on Snapdragon 8 Elite..."
        ssh_cmd "cd ~/turbotransfer && cargo bench -p ${PACKAGE}"
        ;;
    *)
        echo "Unknown command: $COMMAND" >&2
        echo "Usage: $0 {status|shell|clean|sync|build-core|build|deploy|test|bench}" >&2
        exit 1
        ;;
esac
