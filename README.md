# TurboTransfer

[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust)](https://www.rust-lang.org/)
[![Android](https://img.shields.io/badge/Android-API%2026%2B-green?logo=android)](https://developer.android.com/)
[![Platforms](https://img.shields.io/badge/Desktop-Windows%20%7C%20Linux-blue)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue)](#license)

TurboTransfer is a multipath file transfer tool written in Rust with an Android companion app (Kotlin / Jetpack Compose via UniFFI), a desktop terminal UI (`tui`), and a CLI (`turbo`). It transfers files between Windows or Linux hosts and Android devices over a USB ADB tunnel, a direct Wi-Fi hotspot or LAN link, or both channels concurrently.

## Demo

<div align="center">

<img src="docs/assets/live-transfer-demo.gif" alt="TurboTransfer 1.00 GB transfer from Android to desktop TUI over USB and 5 GHz Wi-Fi" width="100%" />

*1.00 GB transfer from Android (`CPH2723`) to desktop (`turbotransfer-tui`) over combined USB and 5 GHz Wi-Fi: 118.1 MB/s average (133.3 MB/s peak) in 8.7 s.*

</div>

## Architecture

TurboTransfer splits outgoing files into chunks, schedules them across available transports, and verifies both per-chunk and whole-file checksums on the receiver.

```mermaid
graph TD
    subgraph Desktop ["Desktop Host (Windows / Linux)"]
        TUI["Ratatui TUI (`tui`)"]
        CLI["CLI (`turbo`)"]
        CORE_D["turbotransfer-core (Scheduler / WindowController)"]
        USB_D["USB Transport (ADB forward / reverse)"]
        WIFI_D["Wi-Fi Transport (Multi-Stream TCP)"]
    end

    subgraph Android ["Android App (Kotlin + Jetpack Compose)"]
        UI["4-Tab Compose UI (Hub, Activity, Tune, Settings)"]
        SVC["TransferService (Foreground Service)"]
        AP["WifiHotspotManager (5 GHz Local-Only Hotspot)"]
        UNIFFI["UniFFI Bridge (libturbotransfer_core.so)"]
        CORE_A["turbotransfer-core (MetaActor / Receiver / Sender)"]
    end

    TUI --> CORE_D
    CLI --> CORE_D
    CORE_D --> USB_D
    CORE_D --> WIFI_D

    USB_D <-->|"USB ADB Tunnel (TCP :9876 data, :9875 control)"| UNIFFI
    WIFI_D <-->|"Wi-Fi / SoftAP (TCP :9876)"| AP

    UI --> SVC
    SVC --> UNIFFI
    AP --> UNIFFI
    UNIFFI --> CORE_A
```

### Core Behavior

- **Multipath & Multi-Stream Transport**: Supports `Automatic`, `Combined`, `USB only`, and `Wi-Fi Direct only` modes. Over USB, it sets up ADB port forwarding (`adb forward` when sending from desktop, `adb reverse` when receiving on desktop) on port `9876` and hotspot control queries on `9875`. Over Wi-Fi, it opens parallel TCP streams (`DEFAULT_WIFI_PARALLEL_STREAMS = 4` by default) to improve throughput on 5 GHz links.
- **Adaptive Chunking & AIMD Windowing**: Selects chunk sizes between `256 KiB` and `4 MiB` based on file size and link profile (`select_optimal_chunk_size`). `WindowController` adjusts per-channel in-flight chunk limits (`12–48` on USB, `16–48` on Wi-Fi by default) using socket write backpressure, RTT, and NACK feedback.
- **Integrity Verification**: Verifies each chunk payload with `xxHash64` and retries failed chunks via NACKs. Finalizes whole-file integrity with Castagnoli `CRC32c`, combining per-chunk CRCs via `GF(2)` matrix exponentiation (`crc32c_combine`) to avoid re-reading large files when all chunk CRCs are present.
- **Resumable Transfers**: `MetaActor` persists completed chunk ranges in `<transfer_id>.meta.json` (flushed every 1 s, after 50 completed chunks, or on pause/cancel/completion) alongside `.part` files so interrupted transfers can resume without re-sending completed chunks.
- **Zero-Router Local Hotspot**: On Android 11+ (API 30+), `WifiHotspotManager` starts a Local-Only Hotspot preferring the 5 GHz band (with 2.4 GHz fallback) and exposes connection credentials via QR code or over ADB port `9875`.
- **Benchmarking, Calibration & Diagnostics**: Includes synthetic throughput benchmarks (`benchmark`), a 10-step calibration sweep (`calibrate`) over stream counts (`2–4`), chunk sizes (`1–4 MiB`), and window presets (`Balanced`, `Aggressive`, `Max`), plus per-session `.json` and `.log` telemetry reports written when a transfer finishes, pauses, or fails.

## Clients

### 1. Android Companion App (`android/`)

Built with Kotlin, Jetpack Compose (Material 3), Hilt, and UniFFI (`minSdk = 26`, `targetSdk = 34`):

- **Hub**: File and folder picking via Storage Access Framework, peer discovery (`USB` / `5 GHz`), transport mode selector, receive mode with Local-Only Hotspot QR dialog, live transfer progress with pause/resume/cancel, and completion summary with pipeline breakdown.
- **Activity**: Transfer history filtered by *All*, *Resumable*, and *Completed*, with one-tap resume and per-session telemetry inspection.
- **Tune**: Saved peer calibration profiles, manual benchmark runs, and 10-step calibration sweeps.
- **Settings**: Device name, All Files Access toggle (for direct path streaming without copying), idle hotspot auto-stop (`Off`, `15m`, `30m`), 5 GHz hotspot preference, background WakeLock toggle, and theme mode (`System`, `Dark`, `Light`).
- **Background Execution**: `TransferService` keeps active transfers running in a foreground service with notification controls (Pause, Resume, Cancel) and acquires `WifiLock` / partial `WakeLock` while active.

### 2. Desktop TUI (`tui`)

Built with Ratatui and Crossterm. Supports pre-queueing paths on startup, persistent receive mode, and bracketed-paste / drag-and-drop file queueing:

```bash
# Start Hub
./target/release/tui

# Start immediately in Receive mode (listening on 0.0.0.0:9876)
./target/release/tui -r

# Pre-queue files or directories
./target/release/tui /path/to/file_or_dir
```

| View | Purpose | Key Bindings |
|---|---|---|
| `[1] Hub` | Send queue, Receive mode, peer/transport selection, live progress, completion summary | `F` (Browse), `S` / `Enter` (Send), `R` (Toggle Receive), `H` (Hotspot connect), `P` (Peer), `T` (Transport), `X` / `Del` (Remove item), `C` (Clear queue / Cancel active), `D` (Details), `B` (Breakdown) |
| `FileBrowser` | Local file and directory picker with type-ahead filtering | `Up` / `Down`, `Enter` / `Right` (Open dir / Queue file), `Space` (Toggle file or recursive dir), `Left` / `Backspace` (Parent / Clear filter), `Tab` / `Esc` (Return to Hub) |
| `[2] Activity` | Transfer history (*All*, *Resumable*, *Completed*) and log inspector | `Up` / `Down`, `Left` / `Right` / `Tab` (Sub-tabs), `Enter` (Resume / Open), `B` / `D` (Inspector), `L` (Toggle logs), `R` (Refresh) |
| `[3] Tune` | Saved peer profile, calibration sweep, and throughput benchmark | `C` (Calibrate), `B` / `Enter` (Benchmark), `M` (Size `100–1000 MB`), `P` (Edit peer IP), `X` (Cancel), `Del` (Clear profile) |
| `[4] Settings` | Persistent settings (`settings.json`) | `Up` / `Down`, `Enter` / `Space` (Edit or cycle), `Esc` (Cancel edit) |

`1`–`4` switch top-level tabs (when no modal or filter captures digits). `Q` exits from top-level tabs (`Hub` when not transferring or in an overlay, `Activity`, `Tune`, `Settings`), and `Ctrl+C` exits globally, restoring terminal state and cleaning up ADB tunnels on exit.

### 3. Command-Line Interface (`turbo`)

```bash
# Send using automatic transport selection
turbo send ./archive.tar.gz

# Send over USB ADB tunnel only
turbo send ./video.mkv --transport usb

# Send to an explicit Wi-Fi endpoint
turbo send ./photos.zip --address 192.168.43.1:9876 --transport wifi-direct

# Start receive daemon saving into ./received
turbo receive --dest ./received --address 0.0.0.0:9876

# Discover peers or inspect transfer state
turbo discover
turbo transfers

# Run a 500 MiB benchmark or a 10-step calibration sweep
turbo benchmark --address 192.168.43.1:9876 --size 500
turbo calibrate --address 192.168.43.1:9876

# Inspect diagnostic logs
turbo logs
turbo log <TRANSFER_UUID>
```

| Subcommand | Options / Arguments | Defaults | Description |
|---|---|---|---|
| `send <PATH>` | `--transport <auto\|combined\|usb\|wifi-direct>`, `--device <UUID>`, `--address <IP:PORT>` | `--transport auto` | Sends a file to a peer with terminal progress output |
| `receive` | `--dest <PATH>`, `--address <IP:PORT>` | `--dest .`, `--address 0.0.0.0:9876` | Listens for incoming transfers |
| `discover` | — | — | Lists discovered ADB devices and Wi-Fi endpoints |
| `transfers` | — | — | Lists active, resumable, and completed transfers |
| `resume` | `[TRANSFER_ID]`, `--transport <auto\|combined\|usb\|wifi-direct>`, `--address <IP:PORT>` | `--transport auto` | Resumes a paused or interrupted transfer |
| `cancel <ID>` | `<TRANSFER_ID>` | — | Cancels an active transfer |
| `benchmark` | `--size <MiB>`, `--transport <auto\|combined\|usb\|wifi-direct>`, `--device <UUID>`, `--address <IP:PORT>` | `--size 250`, `--transport auto` | Runs an ephemeral throughput test against a peer |
| `calibrate` | `--device <UUID>`, `--address <IP:PORT>` | — | Runs the 10-step calibration sweep and saves the winning profile |
| `log <ID>` | `--json`, `--events` | — | Prints the bottleneck report (and optionally raw JSON or event timeline) |
| `logs` | — | — | Lists saved transfer log files |

## Configuration & Diagnostic Logs

### Data & Log Directories

- **Windows**: `%APPDATA%\turbotransfer\` (`settings.json`, `*.meta.json`, `calibration\`, `logs\<id>.json` & `<id>.log`)
- **Linux**: `$TURBOTRANSFER_DATA_DIR/` (defaults to `/tmp/turbotransfer/`)
- **Android**: `Download/TurboTransfer/` on shared storage (with fallback to the app's internal `files` directory)

### TUI Settings (`settings.json`)

| Field | Default | Description |
|---|---|---|
| `device_name` | OS hostname (`TurboTransfer` fallback) | Name advertised in protocol `Hello` handshakes |
| `transport_pref` | `"Automatic"` | `Automatic`, `Combined`, `USB only`, or `Wi-Fi Direct only` |
| `download_dir` | `$USERPROFILE/Downloads` or `$HOME/Downloads` (`./downloads` fallback) | Destination directory for received files (`~` supported) |
| `p2p_band` | `"5 GHz (Primary)"` | `5 GHz (Primary)` or `2.4 GHz (Fallback)` |
| `poll_interval_ms` | `250` | TUI progress polling interval (`150`, `250`, or `500` ms) |

### Bottleneck Classifications

Each completed, paused, or failed transfer exports a `.json` and `.log` report containing per-channel metrics (`USB`, `WiFi-Stream-*`), stage latencies, and one of the following classifications from `core/src/util/telemetry/classifier.rs`:

- `RECEIVER_DISK_WRITE_BOTTLENECK`
- `SENDER_DISK_READ_BOTTLENECK`
- `NETWORK_PACKET_CORRUPTION_OR_DROP`
- `RECEIVER_FLOW_CONTROL_BACKPRESSURE`
- `NETWORK_LATENCY_JITTER`
- `CPU_CHECKSUM_BOTTLENECK`
- `NETWORK_BANDWIDTH_LIMIT`
- `BALANCED_WIRE_SPEED`

## Repository Layout

```text
TurboTransfer/
├── core/        # Rust transfer engine, protocol, scheduler, checksums, telemetry, UniFFI bridge
├── tui/         # Ratatui desktop terminal UI (`tui`)
├── cli/         # Standalone CLI (`turbo`)
├── android/     # Kotlin + Jetpack Compose companion app and Gradle build
├── tools/       # Build, verification, and optional ADB/SSH phone-offload scripts
└── docs/        # Specifications, architecture notes, icons, and demo assets
```

## Building from Source

### Prerequisites

- **Desktop**: Rust 1.75+ (2021 edition) and Android SDK Platform-Tools (`adb` on `PATH` for USB transfers).
- **Android**: JDK 17, Android SDK (API 34), Android NDK `r26` (`26.3.11579264` or `r26b`), and `cargo-ndk` (or `aarch64-linux-android` Rust target).

### Desktop (`tui` and `turbo`)

```bash
# Build TUI and CLI release binaries
cargo build --release --workspace

# Outputs:
#   target/release/tui    (target\release\tui.exe on Windows)
#   target/release/turbo  (target\release\turbo.exe on Windows)
```

### Android Companion App

Build the native Rust core library into `android/app/src/main/jniLibs`, regenerate Kotlin UniFFI bindings if `core/src/turbotransfer_core.udl` or `core/src/uniffi_interface.rs` changed, and assemble the APK:

```bash
# Cross-compile Rust core for Android ABIs using cargo-ndk
cargo ndk -P 26 -t arm64-v8a -t armeabi-v7a -t x86_64 -t x86 \
  -o android/app/src/main/jniLibs build --release -p turbotransfer-core

# Build and install debug APK
cd android
./gradlew installDebug
```

To regenerate Kotlin bindings from a host release build of `turbotransfer-core`:

```bash
cargo build --release -p turbotransfer-core
UNIFFI_OUT_DIR=android/app/src/main/java cargo run --release --bin uniffi-bindgen
```

#### Optional: Building Native Core on a Connected Android Device

If developing with an ARM64 Android phone configured with Termux + Rust + SSH over ADB (see `tools/setup-phone-termux.sh` / `tools/setup-phone.ps1`), `tools/phone-builder.sh` (Linux/macOS) and `tools/phone-builder.ps1` (Windows) can sync source over ADB/SSH, compile `turbotransfer-core`, pull back `libturbotransfer_core.so` and UniFFI Kotlin bindings, and deploy the debug APK:

```bash
bash tools/phone-builder.sh build-core
bash tools/phone-builder.sh deploy
```

## Testing

```bash
# Desktop TUI unit and Ratatui TestBackend UI tests
cargo test -p turbotransfer-tui

# Core Rust unit and integration tests (hardware live tests are marked #[ignore])
cargo test -p turbotransfer-core
# Or run on a connected build device:
bash tools/phone-builder.sh test turbotransfer-core

# Android JVM unit tests
(cd android && ./gradlew testDebugUnitTest)

# Combined workspace verification script
./tools/verify.sh
```

## Releases

The GitHub Actions workflow in [`.github/workflows/release.yml`](.github/workflows/release.yml) runs on `v*` tag pushes or manual `workflow_dispatch` triggers and publishes:

- `turbotransfer-android.apk` (multi-ABI: `arm64-v8a`, `armeabi-v7a`, `x86_64`, `x86`, signed using repository keystore secrets)
- `turbotransfer-tui-windows-x86_64.zip`
- `turbotransfer-tui-linux-x86_64.tar.gz`
- `turbotransfer-tui-linux-aarch64.tar.gz`
- `SHA256SUMS.txt`

## License

Licensed under the MIT License (see `Cargo.toml`).
