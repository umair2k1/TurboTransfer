# <img src="docs/icons/bolt.svg" width="28" height="28" alt="" valign="middle" /> TurboTransfer

<div align="center">

### Stop waiting on MTP. Stop uploading gigabytes to the cloud.  
**Saturate the wire. Bond physical USB + 5 GHz Wi-Fi simultaneously.**

*The high-octane, multipath file transfer engine forged in Rust for Windows, Linux & Android.*

[![Rust](https://img.shields.io/badge/Rust-2021_Edition-orange?logo=rust)](https://www.rust-lang.org/)
[![Android](https://img.shields.io/badge/Android-API_26+-green?logo=android)](https://developer.android.com/)
[![Jetpack Compose](https://img.shields.io/badge/UI-Jetpack_Compose_Material3-4285F4?logo=jetpackcompose)](https://developer.android.com/jetpack/compose)
[![Windows](https://img.shields.io/badge/Windows-10%20%2F%2011-blue?logo=windows)](https://www.microsoft.com/windows)
[![Linux](https://img.shields.io/badge/Linux-x86__64%20%2F%20ARM64-FCC624?logo=linux&logoColor=black)](https://www.kernel.org/)
[![Ratatui](https://img.shields.io/badge/TUI-Ratatui_0.28-purple)](https://ratatui.rs/)
[![UniFFI](https://img.shields.io/badge/FFI-UniFFI_0.28-red)](https://mozilla.github.io/uniffi-rs/)
[![License](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Tests](https://img.shields.io/badge/Tests-116%20Passed-brightgreen)](https://github.com/)

</div>

---

> ### "Why choose between the cable and the air when you have both?"
> Moving files between Windows and Android has been miserable for two decades:
> - **MTP (Media Transfer Protocol)** is an unstable relic. It locks Windows Explorer, crawls on directories, and dies on a 40 GB 8K video with zero resume capability.
> - **Bluetooth** crawls at 1.5 MB/s and drops frames.
> - **Cloud Storage (Drive / OneDrive / Dropbox)** burns home bandwidth uploading private footage to Big Tech data centers only to download it back across your desk.
> - **Quick Share / Nearby Share** depends on fickle Google Play Services handshakes, flaky mDNS discovery, and random drops.
> - **AirDrop** is locked inside Apple's walled garden.
>
> **TurboTransfer ends the compromise.** Plug in the USB cable, spin up direct 5 GHz Wi-Fi, and watch both pipes dump bits concurrently at physical wire speed. Zero external router, zero internet, zero cloud, zero corporate telemetry. Built for humans moving massive payloads: 8K ProRes shoots, 100 GB game backups, RAW camera dumps, VM images, and LLM model weights.

---

## The Field: How TurboTransfer Compares

| Capability | MTP (Explorer) | Cloud (Drive / OneDrive) | Quick Share / Nearby | LocalSend | **TurboTransfer** |
|---|---|---|---|---|---|
| **Dual-Channel Bonding** | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> None | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> None | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> None | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> None | <img src="docs/icons/check.svg" width="13" height="13" alt="yes" /> **USB + Wi-Fi Multipath** |
| **Multi-Stream TCP** | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> No | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> Single socket | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> No | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> Single HTTP stream | <img src="docs/icons/check.svg" width="13" height="13" alt="yes" /> **3–4x Bonded Streams** |
| **Crash Recovery** | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> Restarts at 0% | <img src="docs/icons/alert.svg" width="13" height="13" alt="partial" /> Chunk retry | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> Fail & restart | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> Fail & restart | <img src="docs/icons/check.svg" width="13" height="13" alt="yes" /> **Instant Bitset Cold Resume** |
| **Air-Gapped / Offline**| <img src="docs/icons/check.svg" width="13" height="13" alt="yes" /> Yes | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> Needs internet | <img src="docs/icons/alert.svg" width="13" height="13" alt="partial" /> Needs Google Play | <img src="docs/icons/check.svg" width="13" height="13" alt="yes" /> Local LAN | <img src="docs/icons/check.svg" width="13" height="13" alt="yes" /> **100% Zero-Router SoftAP** |
| **In-Flight Integrity** | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> Blind stream | <img src="docs/icons/alert.svg" width="13" height="13" alt="partial" /> Server check | <img src="docs/icons/alert.svg" width="13" height="13" alt="partial" /> Opaque | <img src="docs/icons/alert.svg" width="13" height="13" alt="partial" /> Post-transfer SHA | <img src="docs/icons/check.svg" width="13" height="13" alt="yes" /> **xxHash64 + O(1) GF(2) CRC32c** |
| **Congestion Control** | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> OS freeze | <img src="docs/icons/alert.svg" width="13" height="13" alt="partial" /> TCP default | <img src="docs/icons/alert.svg" width="13" height="13" alt="partial" /> Basic | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> None | <img src="docs/icons/check.svg" width="13" height="13" alt="yes" /> **Dynamic AIMD Windowing** |
| **Terminal / CLI Power**| <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> GUI only | <img src="docs/icons/alert.svg" width="13" height="13" alt="partial" /> Sync client | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> App only | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> GUI only | <img src="docs/icons/check.svg" width="13" height="13" alt="yes" /> **4-Tab Hairline TUI + `turbo` CLI** |
| **Telemetry / Diagnosis**| <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> Error dialog | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> None | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> None | <img src="docs/icons/x.svg" width="13" height="13" alt="no" /> None | <img src="docs/icons/check.svg" width="13" height="13" alt="yes" /> **Microsecond Bottleneck Engine** |

---

## <img src="docs/icons/layers.svg" width="18" height="18" alt="" valign="middle" /> How It Works

TurboTransfer **bonds physical USB and high-speed 5 GHz Wi-Fi links into a unified multipath stream**. It pairs a stateful control plane with a stateless data plane of independently verifiable chunks, delivering maximum aggregate throughput, automated link calibration, instant cold-resume recovery, and zero external router or internet dependencies.
```mermaid
graph TD
    subgraph Desktop ["Windows / Linux Host"]
        TUI["Ratatui TUI (`tui.exe` / `tui`)"]
        CLI["CLI Tool (`turbo.exe` / `turbo`)"]
        API["Transfer API & Benchmark Engine"]
        SCHED["Multipath Scheduler & AIMD Window Controller"]
        USB_W["USB Transport (ADB Reverse Tunnel)"]
        WIFI_W["Multi-Stream Wi-Fi (3-4x Bonded TCP Sockets)"]
    end

    subgraph Android ["Android Companion App (Kotlin + Compose)"]
        SVC["Background TransferService (WakeLock/WiFiLock)"]
        USB_A["USB Localhost Listener (TCP :9876)"]
        WIFI_A["5 GHz Local Hotspot / Wi-Fi Direct"]
        UNIFFI["UniFFI Rust Core Bridge (JNA)"]
        ACTOR["MetaActor (`meta.json` bitset state)"]
        DISK["Asynchronous Disk Writer Pipeline"]
        APP["Jetpack Compose UI (MVI / Clean Architecture)"]
    end

    TUI --> API
    CLI --> API
    API --> SCHED
    SCHED --> USB_W
    SCHED --> WIFI_W

    USB_W <== "USB / USB-C Cable (`adb reverse tcp:9876 tcp:9876`)" ==> USB_A
    WIFI_W <== "5 GHz 802.11ac Link (3-4x Bonded TCP Sockets :9876)" ==> WIFI_A

    USB_A --> UNIFFI
    WIFI_A --> UNIFFI
    UNIFFI --> SVC
    SVC --> ACTOR
    ACTOR --> DISK
    UNIFFI --> APP
```

---

## <img src="docs/icons/cpu.svg" width="18" height="18" alt="" valign="middle" /> Key Architectural Highlights

* **Multipath Bandwidth Aggregation & Multi-Stream Bonding**: Concurrently streams chunks across USB ADB tunnels and 5 GHz Wi-Fi channels. Wi-Fi links bond **3–4 parallel TCP streams** by default to saturate 802.11ac bandwidth without per-connection head-of-line blocking.
* **Dynamic AIMD Concurrency Window & Congestion Control**: Channels are governed by an Additive Increase / Multiplicative Decrease (AIMD) window controller (`WindowController`). Adapts in-flight concurrency windows (USB: 12–48 chunks, Wi-Fi: 16–48 chunks) in response to socket write backpressure and RTT congestion signals.
* **Automated 10-Step Parameter Calibration Engine**: Autonomous tuning sweep testing stream counts (1–4), chunk sizes (512 KiB–4 MiB), and window presets (Aggressive, Balanced, Conservative). Automatically persists optimal link profiles to disk (`config_store`), applying them transparently to future transfers.
* **Stateless Chunk Data Plane**: Files are split into boundary-aligned chunks (default 1–64 MiB). Each chunk is prefixed with length framing, a 64-bit chunk index, and an **xxHash64** checksum for instantaneous per-chunk verification.
* **Zero-Overhead End-to-End Structured Telemetry**: Microsecond-resolution event telemetry tracking disk read/write latencies, checksum computation speeds, per-channel socket write times, and P95 ACK round-trip times (RTT) across all bonded streams with zero impact on streaming wire throughput.
* **Automated Root-Cause Bottleneck Classifier**: Mathematical diagnostic engine that analyzes pipeline ratios to classify bottlenecks (`RECEIVER_DISK_WRITE_BOTTLENECK`, `SENDER_DISK_READ_BOTTLENECK`, `NETWORK_LATENCY_JITTER`, `CPU_CHECKSUM_BOTTLENECK`, `NETWORK_BANDWIDTH_LIMIT`, `BALANCED_WIRE_SPEED`) with actionable recommendations.
* **Dual-Format Persistent Log Exporter**: Automatically generates structured JSON (`<id>.json`) and human-readable timeline text logs (`<id>.log`) stored in `%APPDATA%\turbotransfer\logs` (PC) and `Download/TurboTransfer/logs` (Android public storage).
* **Crash-Resilient Cold Resume**: Governed by an asynchronous `MetaActor` persisting contiguous chunk bitmaps in `meta.json` on disk every 250 ms or 4 completed chunks. Transfers survive cable disconnects, process restarts, or OS power events without re-transmitting completed chunks.
* **Whole-File Integrity Validation**: Hardware-accelerated Castagnoli **CRC32c / xxHash64** checksum verification with $O(1)$ in-flight GF(2) matrix combined CRC finalization (completing 1 GB+ verification in $<35\text{ ms}$).
* **Zero Router / Zero Internet Requirement**: Direct Android Local-Only Hotspot (5 GHz SoftAp) or Wi-Fi Direct P2P Group Owner mode enables wire-speed transfers anywhere off the grid.
* **Clean 4-Tab Material 3 Expressive Android App**: Unified `Hub · Activity · Tune · Settings` navigation backed by a foreground `TransferService` holding `FULL_LOW_LATENCY` / `FULL_HIGH_PERF` WifiLocks and partial WakeLocks, with persistent background listening across tabs and lock-screen/notification pause, resume, and cancel controls.
* **4-Tab Hairline Ratatui Terminal UI**: Non-blocking asynchronous cockpit (`[1] Hub`, `[2] Activity`, `[3] Tune`, `[4] Settings` + `FileBrowser`) with adaptive 4-row half-block speed numerals (falling back to compact layout below 28 rows), single continuous proportional `USB` / `5 GHz` split bar, persistent `[R]`/`-r` Listen mode, `[H]` 5 GHz hotspot auto-connect, inline bottleneck breakdown drawers, CLI positional paths, and bracketed-paste drag-and-drop queueing.
* **Clean Architecture & SOLID Domain Decomposition**: Modular Hexagonal / Ports & Adapters architecture eliminating monolithic God modules. Cleanly isolates Transfer State Registry, Endpoint Discovery, Receiver Daemon, Multi-Stream Sender, and unified $N \ge 1$ Streaming Pipeline with decoupled ADB process orchestration and zero-allocation static logger.
* **Automation-Friendly CLI (`turbo`)**: Fast, scriptable command-line interface with real-time rolling terminal progress bars, log inspection (`turbo log`, `turbo logs`), benchmark tests (`turbo benchmark`), and link calibration sweeps (`turbo calibrate`).
* **Snapdragon 8 Elite Native Build Offload**: Integrated developer tooling (`tools/phone-builder.ps1` on Windows, `tools/phone-builder.sh` on Linux) that offloads core Rust compilation and full test suites over ADB to Snapdragon 8 Elite Oryon cores in seconds.
---

## <img src="docs/icons/layers.svg" width="18" height="18" alt="" valign="middle" /> Project Architecture

```
TurboTransfer/
├── core/                               # Core Rust engine & wire protocol
│   ├── src/
│   │   ├── benchmark/                  # Throughput runner, 10-step calibration, config_store, ephemeral files
│   │   ├── checksum/                   # xxHash64 & CRC32c integrity engines, GF(2) combine
│   │   ├── chunk/                      # Chunk engine, boundary math, framing, chunk plan
│   │   ├── manifest/                   # File manifests, schema, MetaActor, meta.json persistence
│   │   ├── protocol/                   # Wire framing, Message enums, Error types
│   │   ├── scheduler/                  # Multipath scheduler, AIMD window controller, buffer pool, metrics
│   │   ├── transfer/                   # Registry, discovery, receiver, sender, unified streaming pipeline
│   │   │   ├── api.rs                  # Public API facade (zero-breaking-change re-exports)
│   │   │   ├── discovery.rs            # Device & network endpoint discovery (ADB / Wi-Fi probe)
│   │   │   ├── receiver.rs             # Receiver listener server & bounded disk writer actor
│   │   │   ├── registry.rs             # Active transfer state store, progress & speed tracking
│   │   │   ├── sender.rs               # Multi-stream sender orchestration & transport bonding
│   │   │   ├── tracker.rs              # ChunkTracker interface & InMemoryChunkTracker
│   │   │   └── session/                # Unified streaming transmission pipeline
│   │   │       ├── ack.rs              # ACK/NACK frame handler, sliding window & RTT tracking
│   │   │       ├── reader.rs           # Chunk reader task, BufferPool reuse & CRC combine
│   │   │       └── mod.rs              # Session handshake, driver loop & finalization
│   │   ├── transport/                  # USB (ADB), Wi-Fi Direct, multi-stream TCP, vectored I/O
│   │   │   ├── usb/                    # Decoupled USB transport & ADB host process manager
│   │   │   │   ├── adb.rs              # Isolated host CLI process controller (omitted on Android)
│   │   │   │   ├── transport.rs        # Pure Transport trait implementation over ADB TCP tunnel
│   │   │   │   └── mod.rs              # Module re-exports & tunnel helpers
│   │   │   ├── stream.rs               # Generic async byte stream transport adapter
│   │   │   ├── tcp.rs                  # High-performance TCP socket framing & buffer tuning
│   │   │   ├── vectored.rs             # Vectored write_all_vectored framing engine
│   │   │   └── wifi_direct.rs          # 5 GHz Local Hotspot & Wi-Fi Direct socket adapter
│   │   ├── util/                       # Microsecond telemetry, storage security, Tokio runtime
│   │   │   ├── storage.rs              # Path traversal security, preallocation, sequential read
│   │   │   ├── runtime.rs              # Async Tokio task launcher bridge
│   │   │   └── telemetry/              # Microsecond telemetry package
│   │   │       ├── classifier.rs       # Automated bottleneck classification heuristics
│   │   │       ├── exporter.rs         # JSON and human-readable .log timeline exporters
│   │   │       ├── logger.rs           # Global telemetry registry & zero-leak Logcat subscriber
│   │   │       ├── recorder.rs         # Atomic ring-buffer sampler & throughput tracker
│   │   │       ├── types.rs            # Telemetry events, stages, metrics, bottleneck models
│   │   │       └── mod.rs              # Telemetry re-exports & unit test matrix
│   │   ├── turbotransfer_core.udl      # UniFFI interface definition
│   │   └── uniffi_interface.rs         # Native UniFFI FFI exports & Tokio runtime bridge
│   └── tests/                          # 14 integration test suites (62 active + 7 ignored tests)
│       ├── actor_tests.rs              # MetaActor flush thresholds and crash recovery
│       ├── benchmark_tests.rs          # Calibration sweep, config store, ephemeral files
│       ├── chunk_benchmark_tests.rs    # Chunk memory allocation and multichannel benches
│       ├── chunk_tests.rs              # Chunk math, xxHash64, CRC32c reference vectors
│       ├── cold_resume_tests.rs        # Crash simulation and cold resume verification
│       ├── direct_cli_tcp_tests.rs     # Direct TCP CLI loopback transfers
│       ├── hotspot_autoconnect_live_test.rs # Live hotspot discovery & association tests
│       ├── protocol_tests.rs           # Wire framing, length prefix, message roundtrips
│       ├── scheduler_simulation_tests.rs # AIMD controller, latency spikes, channel balance
│       ├── speed_optimization_tests.rs # 4x bonding, O(1) GF(2) CRC finalize, prefetching
│       ├── stateless_data_path_tests.rs# Chunk corruption NACK/retry, end-to-end data flow
│       ├── tcp_transport_tests.rs      # Direct frame exchanges, wildcard bindings
│       ├── usb_live_test.rs            # Live USB hardware loopback tests
│       └── wifi_direct_live_test.rs    # Live Wi-Fi Direct hardware loopback tests
├── tui/                                # 4-tab hairline Ratatui Terminal User Interface
│   ├── src/
│   │   ├── app/                        # Decoupled TUI architecture (state vs async actions)
│   │   │   ├── actions.rs              # Transfer triggers, passive discovery, hotspot & receive ops
│   │   │   ├── state.rs                # Hub morph state, 4 workspaces, file browser queue
│   │   │   └── mod.rs                  # Module facade & state/reachability unit tests
│   │   ├── config.rs                   # TurboSettings JSON config & tilde/poll helpers
│   │   ├── events.rs                   # Tab dispatch, overlays, bracketed paste & inline editing
│   │   ├── main.rs                     # CLI args (-r/--receive, paths), raw-mode & cleanup hooks
│   │   ├── telemetry.rs                # Bottleneck translation & transfer log readers
│   │   └── ui/                         # Hairline Ratatui views + TestBackend unit tests
│   │       ├── hub.rs                  # Morphing Hub, block numerals, split bar, verdict drawer
│   │       ├── activity.rs             # All/Resumable/Completed table & breakdown/log drawer
│   │       ├── tune.rs                 # Calibration profile, 10-step sweep, speed test runner
│   │       ├── settings.rs             # Interactive settings table (inline edit & cycling)
│   │       ├── file_browser.rs         # Recursive folder/file selector with type-ahead filter
│   │       └── mod.rs                  # Chrome bar, adaptive block glyphs, proportional split bar
├── cli/                                # Standalone CLI tool (`turbo`)
│   └── src/main.rs                     # Clap subcommand parser (send, receive, benchmark, calibrate, log...)
├── transport/
│   ├── usb/                            # High-speed USB / ADB tunnel transport wrapper
│   └── wifi_direct/                    # Wi-Fi Direct P2P transport wrapper
├── windows/                            # Windows platform glue (ADB process & networking)
├── android/                            # Android companion application (Kotlin + Compose)
│   ├── app/src/main/
│   │   ├── java/com/turbotransfer/
│   │   │   ├── MainActivity.kt         # Edge-to-edge Compose activity & ADB intent dispatcher
│   │   │   ├── TurboTransferApplication.kt # Hilt application root
│   │   │   ├── WifiHotspotManager.kt   # 5 GHz SoftAp & loopback control server
│   │   │   ├── core/                   # Dispatchers, resources, TransferLockManager
│   │   │   ├── data/                   # Repositories, local/network data sources, RustCoreDataSource
│   │   │   ├── domain/                 # Models, BottleneckFormatter, use cases
│   │   │   ├── presentation/           # Expressive 4-tab Compose UI (Hub, Activity, Tune, Settings)
│   │   │   └── service/                # TransferService (Foreground service with WakeLocks/WiFiLocks)
│   │   ├── java/uniffi/                # Generated UniFFI Kotlin bindings
│   │   └── jniLibs/                    # Compiled arm64-v8a / multi-ABI Rust .so binaries
│   └── tools/                          # Android build scripts
├── tools/
│   ├── phone-builder.ps1               # Snapdragon 8 Elite ADB build & test orchestrator (Windows)
│   └── phone-builder.sh                # Snapdragon 8 Elite ADB build & test orchestrator (Linux)
└── docs/                               # Architecture blueprints, TRD, benchmark logs
```

---

## <img src="docs/icons/smartphone.svg" width="18" height="18" alt="" valign="middle" /> 1. Android Companion App

The Android companion application is built with **Clean Architecture + MVI/MVVM** principles using 100% **Jetpack Compose (Material 3)**, **Hilt Dependency Injection**, and **Kotlin Coroutines / StateFlow**.

```
┌─────────────────────────────────────────────────────────────┐
│                    Presentation Layer                       │
│        Hub (Morphing Canvas) │ Activity (History)           │
│           Tune (Benchmark/Calibrate) │ Settings             │
├─────────────────────────────────────────────────────────────┤
│                    Foreground Service                       │
│  TransferService ──► WakeLocks + Low-Latency WiFiLocks      │
├─────────────────────────────────────────────────────────────┤
│                       Domain Layer                          │
│   Models, BottleneckFormatter, UseCases & State Stores      │
├─────────────────────────────────────────────────────────────┤
│                        Data Layer                           │
│  Repository Implementations │ Local Storage │ Network Probe │
├─────────────────────────────────────────────────────────────┤
│                    Native Bridge Layer                      │
│     UniFFI JNA Bridge ──► libturbotransfer_core.so (Rust)   │
└─────────────────────────────────────────────────────────────┘
```

### Main Tabs & Features

1. **Hub (`HubScreen.kt`)**:
   * **Morphing Canvas**: Seamlessly transitions across *Idle Send* (Select files / Folder / Ready to receive), *Queued Batch*, *Receive Listening* (`:9876` + 5 GHz SoftAp + `QrCodeDialog`), *Active Transfer* (live speed, proportional USB vs 5 GHz bar, Pause/Resume/Cancel), and *Verified Verdict* (avg/peak throughput + `BottleneckFormatter` 4-stage pipeline sheet).
   * **Persistent Listening Pill & Mini-Bar**: Switching tabs (`Activity`, `Tune`, `Settings`) keeps `:9876` Receive armed and surfaces a live floating pill/progress mini-bar (`TurboBottomOverlay`); outgoing sends temporarily yield `:9876` and automatically re-arm afterward.
   * **Storage Access Framework & Batch Queue**: Multi-file selection (`OpenMultipleDocuments`) and entire folder trees (`OpenDocumentTree`), with live peer discovery (`USB + 5 GHz`) and transport selector sheet (*Automatic*, *Combined*, *USB Only*, *Wi-Fi Direct Only*).

2. **Activity (`HistoryScreen.kt`)**:
   * Sub-tabbed transfer ledger (*All*, *Resumable*, *Completed*) with direction, formatted size, duration, average throughput, one-tap resume for paused/failed sessions, and inline bottleneck/telemetry log sheets.

3. **Tune (`TuneScreen.kt`)**:
   * **Saved Peer Profile Card**: Displays saved calibrated parameters (Wi-Fi streams, chunk size, window preset, expected speed) with one-tap clearing.
   * **10-Step Calibration Sweep & Speed Test**: Runs synthetic benchmark runs or autonomous parameter calibration sweeps against a peer on `:9876`.

4. **Settings (`SettingsScreen.kt`)**:
   * **Device Identity**: Custom device name broadcasted in protocol `Hello` handshakes.
   * **Receive Destination & Auto-Stop**: Configurable save folder (default `/sdcard/Download`) and idle receive timeout.
   * **5 GHz Band Enforcement (`SoftApConfiguration`)**: Prefers 802.11ac 5 GHz band for Local-Only Hotspots on Android 11+ (API 30+).
   * **High-Performance Lock Management (`TransferLockManager`)**: Acquires `FULL_LOW_LATENCY` / `FULL_HIGH_PERF` WifiLocks and partial WakeLocks during active transfers.

5. **Foreground Background Service (`TransferService.kt`)**:
   * Runs active transfers in a persistent foreground service with high-priority Android notification channels, real-time progress bar/speed, and instant **Pause**, **Resume**, and **Cancel** notification controls.

---

## <img src="docs/icons/terminal.svg" width="18" height="18" alt="" valign="middle" /> 2. Desktop Terminal UI (TUI)

The Terminal User Interface is built with **Ratatui 0.28** and **Crossterm**, using a hairline whitespace design, non-blocking async discovery/transfer channels, adaptive 4-row half-block numerals (automatically collapsing below 28 terminal rows), and a configurable polling interval (`150 / 250 / 500 ms`, default `250 ms`).

```
  [1] Hub   [2] Activity   [3] Tune   [4] Settings      Linked to CPH2723 · USB + 5 GHz  Tuned
───────────────────────────────────────────────────────────────────────────────────────────────
  Moving 1 item · 12.80 GB                              200 / 200 chunks           ETA 00:00:36

   ▄█▄  █▄█      ▄█
   █▄█  ▄▄█  ▄  ▀▀█   MB/s                                      00:01:56 elapsed
   ▀▄▀  █▄█  █  █▄▀

  ███████████████████████████▓▓▓▓▓▓▓▓▓▓▓▓▓░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░   76.4%
  USB   38.6 MB/s                                         5 GHz   45.6 MB/s

  [P] Pause   [C] Cancel   [D] Engine details
───────────────────────────────────────────────────────────────────────────────────────────────
  [1-4] Tabs  [P] Pause  [C] Cancel  [D] Details  [Q] Quit
```

### 4-Tab Workspace Matrix & Key Bindings

| Tab / View | Description | Key Bindings |
|---|---|---|
| **`[1] Hub`** | Morphing primary workspace: Idle Ready, Send Queue, Armed Listen (`0.0.0.0:9876`), Live Transfer + `[D]` Engine Details, `✓ Verified` Verdict + `[B]` Pipeline Breakdown | `F` (Browse), `Enter`/`S` (Send), `R` (Toggle Listen), `H` (Hotspot), `P` (Peer), `T` (Transport), `X`/`C` (Remove/Clear), `Ctrl+V` / drag-drop paste |
| **`FileBrowser`** | Full-pane file & directory picker launched from Hub (`[F]`) with type-ahead filter | `Up`/`Down`, `Enter`/`Right` (Open / Queue file), `Space` (Toggle recursive dir/file), `Backspace`/`Left` (Parent / Filter), `Tab`/`S`/`Esc` (Return to Hub) |
| **`[2] Activity`** | Unified transfer history across *All · Resumable · Completed* sub-tabs + inline **Breakdown & Engine Logs Drawer** | `Up`/`Down` (Select row), `Left`/`Right`/`Tab` (Sub-tabs), `Enter` (Resume/Open), `B`/`D` (Inspector drawer) |
| **`[3] Tune`** | Peer calibration profile (`Tuned for <Peer>`), live 10-step calibration runner, and Combined speed test | `C` (Calibrate), `B` (Benchmark), `M` (Size `100–1000 MB`), `P` (Edit Peer IP), `X` (Cancel), `Del` (Clear profile) |
| **`[4] Settings`** | Persistent configuration stored in `settings.json` (`Device Name`, `Download Folder`, `Default Transport`, `Wi-Fi Direct Band`, `Poll Interval`) | `Up`/`Down`, `Enter`/`Space` (Edit/Cycle), `Esc` (Cancel edit) |

### CLI Arguments & Terminal Ergonomics

* **`turbotransfer-tui [PATHS...]`**: Pre-populates the Hub send queue from positional file or directory paths.
* **`-r`, `--receive`**: Launches Hub immediately armed in persistent Receive Mode (`0.0.0.0:9876`, kept active across tabs `1–4`).
* **Drag-and-Drop / Bracketed Paste**: Dropping or pasting quoted/newline-separated paths onto Hub appends valid files directly to the send queue.
* **Global Keys**: `1`–`4` (Switch tabs), `Q` / `Ctrl+C` (Clean exit restoring terminal raw mode, cursor, and ADB tunnels).

---

## <img src="docs/icons/terminal.svg" width="18" height="18" alt="" valign="middle" /> 3. Command-Line Interface (`turbo`)

The `turbo` CLI provides a lightweight, scriptable binary for automated pipelines, headless servers, terminal power users, and synthetic link tuning.

```powershell
# Send a file using automatic multipath aggregation (USB + Wi-Fi Direct)
turbo send "D:\Backups\large_archive.tar.gz"

# Send over USB only via ADB tunnel
turbo send "D:\Movies\movie.mkv" --transport usb

# Send to a specific peer endpoint
turbo send "D:\Photos\photos.zip" --address 192.168.43.1:9876

# Enter continuous receive mode saving to custom destination
turbo receive --dest "D:\ReceivedFiles" --address 0.0.0.0:9876

# Discover available USB ADB devices and Wi-Fi peers
turbo discover

# List active, resumable, and completed transfers
turbo transfers

# Run raw throughput benchmark to target peer (default: 250 MB payload)
turbo benchmark --address 192.168.43.1:9876 --size 500

# Run automated 10-step parameter calibration sweep to find optimal link settings
turbo calibrate --address 192.168.43.1:9876

# Inspect detailed bottleneck diagnostic report for a transfer
turbo log 4a7c1b52-9685-48b0-a54b-d7589d81d2f6

# Dump raw JSON telemetry report or event timeline
turbo log 4a7c1b52-9685-48b0-a54b-d7589d81d2f6 --json
turbo log 4a7c1b52-9685-48b0-a54b-d7589d81d2f6 --events

# List all archived transfer diagnostic log files
turbo logs

# Resume an interrupted transfer
turbo resume --transfer-id 4a7c1b52-9685-48b0-a54b-d7589d81d2f6

# Cancel an active transfer
turbo cancel 4a7c1b52-9685-48b0-a54b-d7589d81d2f6
```

### CLI Command Reference

| Subcommand | Options / Flags | Default | Description |
|---|---|---|---|
| `send <PATH>` | `--transport <auto\|combined\|usb\|wifi-direct>`<br>`--device <UUID>`<br>`--address <IP:PORT>` | `--transport auto`<br>`--address 127.0.0.1:9876` | Streams file to target peer with real-time rolling terminal speed, ETA, and progress bar |
| `receive` | `--dest <PATH>`<br>`--address <IP:PORT>` | `--dest .`<br>`--address 127.0.0.1:9876` | Starts continuous receive daemon accepting incoming connections |
| `discover` | — | — | Lists discovered USB ADB devices and active transport endpoints |
| `transfers` | — | — | Lists all current, resumable, and completed transfer sessions |
| `benchmark` | `--size <MiB>`<br>`--transport <auto\|combined\|usb\|wifi-direct>`<br>`--device <UUID>`<br>`--address <IP:PORT>` | `--size 250`<br>`--transport auto` | Runs synthetic throughput stress test against target peer and reports peak/avg speeds |
| `calibrate` | `--device <UUID>`<br>`--address <IP:PORT>` | — | Runs 10-step parameter calibration sweep (streams, chunks, windows) and saves optimal profile |
| `log <ID>` | `--json`<br>`--events` | — | Displays structured bottleneck diagnostic report and latency scorecard for a transfer |
| `logs` | — | — | Lists all archived transfer diagnostic log files on disk |
| `resume` | `[TRANSFER_ID]`<br>`--transport <auto\|combined\|usb\|wifi-direct>`<br>`--address <IP:PORT>` | `--transport auto` | Resumes an interrupted transfer from existing `.part` and `meta.json` |
| `cancel <ID>` | `<TRANSFER_ID>` | Required | Cancels an in-flight transfer session |

---

## <img src="docs/icons/cpu.svg" width="18" height="18" alt="" valign="middle" /> 4. The Speed Engine: AIMD Windowing & Autonomous Calibration

Transmission dynamics are governed by adaptive algorithms tuned to physical link physics.

### 10-Step Parameter Calibration Sweep

To eliminate manual trial-and-error, TurboTransfer includes an autonomous calibration engine (`core/src/benchmark/calibration.rs`):

1. **Sweep Progression**: Sequentially evaluates combinations across:
   * **Wi-Fi Parallel Streams**: 2, 3, and 4 bonded TCP sockets.
   * **Chunk Sizing**: 1 MiB, 2 MiB, and 4 MiB boundaries.
   * **TCP Congestion Window Presets**: `Balanced`, `Aggressive`, and `Max`.
2. **Deterministic Evaluation**: Each candidate configuration is evaluated against a 250 MB synthetic ephemeral stream transmitted to the peer with 2-run noise averaging.
3. **Persistent Profile Storage**: The winning configuration is serialized to `<data_dir>/calibration/<device_id>.json`. Subsequent transfers to that peer automatically load and apply the optimal parameters.
4. **Non-Destructive Ephemeral Testing**: Benchmark files are tagged with dedicated wire flags and cleaned up immediately after evaluation without touching user storage.

### AIMD Concurrency Window Controller

Transmission across asymmetric links (e.g. low-latency USB + high-BDP Wi-Fi) is stabilized via the AIMD Window Controller (`WindowController` in `core/src/scheduler/window.rs`):

* **Additive Increase**: When RTT remains stable and socket backpressure stays below threshold ($<50\text{ ms}$ for USB, $<500\text{ ms}$ for Wi-Fi), the allowable in-flight chunk window expands additively.
* **Multiplicative Decrease**: When socket write latency spikes or chunk NACKs indicate bufferbloat/loss, the window shrinks multiplicatively to drain intermediate queues.
* **Bounded Operational Envelopes**:
  * **USB**: Min 12 chunks, Max 48 chunks (Initial: 20 chunks).
  * **Wi-Fi Direct**: Min 16 chunks, Max 48 chunks (Initial: 24 chunks).

---

## <img src="docs/icons/activity.svg" width="18" height="18" alt="" valign="middle" /> 5. Zero-Overhead Telemetry: The Microsecond Stethoscope

TurboTransfer embeds an **in-memory, microsecond-resolution telemetry engine** that diagnoses bottlenecks without adding latency or locking streaming threads.

### Non-Blocking Telemetry Architecture
* **In-Memory Sampling**: Per-chunk disk reads, xxHash64/CRC calculations, socket writes, and receiver flash writes are recorded via atomic counters (`Relaxed`) and pre-allocated ring buffers ($\approx 50\text{--}100\text{ ns}$ recording time).
* **Zero Disk Contention**: Log files are **only serialized and flushed to disk after** a transfer completes, pauses, or fails. Active streaming is never blocked by disk log I/O.
* **Per-Channel & Bonded Stream Metrics**: Separately tracks throughput, average socket write microseconds, P95/Avg round-trip times (RTT), NACK retries, and disconnect events for USB (ADB Tunnel) and individual bonded Wi-Fi TCP streams (`WiFi-Stream-1..4`).
* **Receiver Flash Queue Depth**: Continuously monitors the receiver's disk writer backlog (0–128 chunks) to identify flash storage write saturation.

```mermaid
flowchart TD
    subgraph DataPlane [Streaming Data Plane]
        R[Disk Read] -->|µs| H[xxHash64 / CRC]
        H -->|µs| W[Socket Write]
        W -->|RTT ms| ACK[ACK Dispatch]
        ACK -->|Queue 0..128| FW[Flash Write]
        FW -->|30ms GF2| FIN[Finalize]
    end

    subgraph Telemetry [TransferTelemetry Engine]
        TB[Atomic Counters & Event Ring]
    end

    subgraph Classifier [Automated Bottleneck Classifier]
        B1["RECEIVER_DISK_WRITE_BOTTLENECK"]
        B2["SENDER_DISK_READ_BOTTLENECK"]
        B3["NETWORK_LATENCY_JITTER"]
        B4["CPU_CHECKSUM_BOTTLENECK"]
        B5["NETWORK_BANDWIDTH_LIMIT"]
        B6["BALANCED_WIRE_SPEED"]
    end

    subgraph Storage [Persistent Diagnostic Logs]
        PC["PC: %APPDATA%/turbotransfer/logs/<id>.json & .log"]
        AND["Android: Download/TurboTransfer/logs/<id>.json & .log"]
    end

    DataPlane -.->|Non-blocking sampling| Telemetry
    Telemetry --> Classifier
    Classifier --> Storage
```

### Automated Bottleneck Classifications

| Verdict Code | Detection Trigger | Root Cause & Actionable Recommendation |
|---|---|---|
| `RECEIVER_DISK_WRITE_BOTTLENECK` | Receiver flash write speed < 60% wire speed OR queue depth > 48 | The receiver's storage media (e.g. slow microSD) is throttling the pipeline. Recommend internal UFS/NVMe storage. |
| `SENDER_DISK_READ_BOTTLENECK` | Sender disk read speed < 60% wire speed AND read duration > 3x network send time | Source drive read latency is limiting throughput. Check disk fragmentation or active drive I/O. |
| `NETWORK_LATENCY_JITTER` | P95 RTT > 35ms OR NACK retry count > 5% total chunks | Network packet loss, Wi-Fi channel contention, or bufferbloat detected. Suggest 5 GHz line-of-sight or USB cable bonding. |
| `CPU_CHECKSUM_BOTTLENECK` | Checksum computation speed < 1.2x network throughput | CPU computation throttled the pipeline. Check CPU power governor or thermal throttling. |
| `NETWORK_BANDWIDTH_LIMIT` | Storage and CPU engines have $>2\times$ headroom above wire throughput | The transfer is operating at 100% of the physical link capacity (e.g. USB 2.0 480 Mbps ceiling or standard Wi-Fi airtime). |
| `BALANCED_WIRE_SPEED` | Pipeline throughput is well-balanced across CPU, storage, and network links | Optimal wire-speed performance achieved without pipeline stalls. |

### Diagnostic Log File Locations

Each completed, paused, or failed transfer automatically generates both structured JSON and human-readable `.log` files:

* **Windows PC**:
  * Directory: `%APPDATA%\turbotransfer\logs\` (`C:\Users\<user>\AppData\Roaming\turbotransfer\logs\`)
  * Files: `<transfer_id>.json` and `<transfer_id>.log`
* **Linux Host**:
  * Directory: `$TURBOTRANSFER_DATA_DIR/logs/` (defaults to `/tmp/turbotransfer/logs/`)
* **Android Device**:
  * **Public File Manager Path**: **`Internal Storage > Download > TurboTransfer > logs`**
  * Also accessible via internal app directory `<app_files>/turbotransfer/logs/`
* **Live Android Logcat**:
  ```powershell
  adb logcat -s TurboTransfer-Core
  ```

---

## <img src="docs/icons/wrench.svg" width="18" height="18" alt="" valign="middle" /> Build & Installation Guide

### 1. Prerequisites

* **Desktop Host (Windows / Linux)**:
  * [Rust 1.75+](https://rustup.rs/) (`x86_64-pc-windows-msvc` or `x86_64-unknown-linux-gnu`).
  * Android SDK Platform-Tools (`adb` / `adb.exe` in `PATH`).
* **Android Development**:
  * Android Studio Hedgehog+ or Gradle 8.13+ (JDK 17).
  * Android NDK `r26` or later (`26.3.11579264`).
  * Rust Android Targets:
    ```powershell
    rustup target add aarch64-linux-android x86_64-linux-android
    ```

---

### 2. Building Desktop Binaries (TUI & CLI)

To compile both the interactive Ratatui TUI and the CLI tool in release mode:

```bash
# Build interactive TUI release binary
cargo build --release -p turbotransfer-tui

# Or build entire desktop workspace (TUI + CLI)
cargo build --release --workspace

# Compiled output binaries:
# - target/release/tui     (or target/release/tui.exe on Windows)
# - target/release/turbo   (or target/release/turbo.exe on Windows)
```

To run the TUI immediately:
```bash
# Start Hub (optionally pre-queue files/folders, or add -r to start armed in Receive mode)
./target/release/tui
./target/release/tui -r
./target/release/tui ./path/to/file_or_dir
```

---

### 3. Building Android Companion App

#### Option A: Fast Native Build on Connected Phone (Recommended)
If developing with a connected Snapdragon / ARM64 Android device, offload native compilation directly to the phone cores using the ADB bridge script (`tools/phone-builder.sh` on Linux, `tools/phone-builder.ps1` on Windows):

```bash
# Linux: compile core natively on phone, sync jniLibs + Kotlin bindings
bash tools/phone-builder.sh build-core

# Linux: full build, APK assemble, install & launch
bash tools/phone-builder.sh deploy
```

```powershell
# Windows: build & deploy to connected phone
powershell -ExecutionPolicy Bypass -File .\tools\phone-builder.ps1 deploy
```

> **Pro-Tip (Parallel Builds)**: When modifying both desktop and Android code, run `phone-builder` `deploy` and `cargo build --release -p turbotransfer-tui` concurrently in parallel.

#### Option B: Host PC Cross-Compilation via Android NDK
```powershell
# Set NDK toolchain path
$NDK_BIN = "D:\Android\sdk\ndk\26.3.11579264\toolchains\llvm\prebuilt\windows-x86_64\bin"
$env:CC_aarch64_linux_android = "$NDK_BIN\aarch64-linux-android34-clang.cmd"
$env:AR_aarch64_linux_android = "$NDK_BIN\llvm-ar.exe"
$env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = "$NDK_BIN\aarch64-linux-android34-clang.cmd"

# Build Rust shared library for ARM64 (aarch64)
cargo build --release --target aarch64-linux-android -p turbotransfer-core

# Copy compiled .so to Android jniLibs
New-Item -ItemType Directory -Force -Path android\app\src\main\jniLibs\arm64-v8a
Copy-Item target\aarch64-linux-android\release\libturbotransfer_core.so android\app\src\main\jniLibs\arm64-v8a\libturbotransfer_core.so -Force

# Generate Kotlin bindings
cargo run --bin uniffi-bindgen

# Install APK
cd android
.\gradlew.bat installDebug
```

---

## <img src="docs/icons/cable.svg" width="18" height="18" alt="" valign="middle" /> Connection & Transfer Scenarios

### Scenario A: USB Only (ADB Tunnel)
*Best for ultra-stable wired transfers with zero wireless setup.*

1. Connect Android phone to PC via USB / USB-C cable with **USB Debugging** enabled.
2. **Android -> PC**: Press `[R]` (`Listen`, or launch `tui -r`) on the PC TUI Hub (or tap **Ready to receive** on Android when receiving from PC — TUI also auto-triggers Android Receive when connected over ADB).
3. Or send directly from CLI:
   ```bash
   turbo send "./footage.mkv" --transport usb
   ```

---

### Scenario B: 5 GHz Wi-Fi Direct / Local Hotspot
*Best for fast wireless transfers without routers, local Wi-Fi networks, or internet.*

1. When USB control (`:9875`) is connected, press **`[H] Connect Hotspot`** on the TUI Hub to pull Android's 5 GHz Local-Only Hotspot credentials and associate automatically.
2. Or open **TurboTransfer** on Android $\rightarrow$ **Hub** $\rightarrow$ **Ready to receive**, scan the hotspot QR / enter credentials on desktop, and send via TUI or CLI:
   ```bash
   turbo send "./footage.mkv" --address 192.168.43.1:9876 --transport wifi-direct
   ```

---

### Scenario C: Dual-Channel Multipath Bonding (USB + 5 GHz Wi-Fi)
*Maximizes throughput by bonding USB and 5 GHz Wi-Fi concurrently.*

1. Connect phone via USB cable and associate the PC with the phone's 5 GHz hotspot (`[H]` on TUI Hub) or shared 5 GHz LAN.
2. On the receiving side (Android **Ready to receive** or TUI **`[R]` Listen**), open the peer sender with **Automatic** (default) or **Combined** transport mode.
3. The scheduler dynamically balances chunks across both physical links simultaneously.

---

## <img src="docs/icons/settings.svg" width="18" height="18" alt="" valign="middle" /> Configuration (`settings.json`)

TUI and CLI configurations are stored in `%APPDATA%\turbotransfer\settings.json` (Windows) or `$TURBOTRANSFER_DATA_DIR/settings.json` (defaulting to `/tmp/turbotransfer/settings.json` on Linux):

```json
{
  "device_name": "workstation",
  "transport_pref": "Automatic",
  "download_dir": "./downloads",
  "p2p_band": "5 GHz (Primary)",
  "poll_interval_ms": 250
}
```

### Settings Schema

| Field | Type | Default | Description |
|---|---|---|---|
| `device_name` | String | System hostname | Advertised local peer name in protocol `Hello` handshakes |
| `transport_pref` | String | `"Automatic"` | Default transport mode (`Automatic`, `Combined`, `USB only`, `Wi-Fi Direct only`) |
| `download_dir` | String | `./downloads` | Default directory for saving incoming files (`~` expansion supported) |
| `p2p_band` | String | `"5 GHz (Primary)"` | Wireless band preference (`5 GHz (Primary)`, `2.4 GHz (Fallback)`) |
| `poll_interval_ms` | Integer | `250` | Progress polling interval (`150`, `250`, or `500 ms`) |

---

## <img src="docs/icons/flask.svg" width="18" height="18" alt="" valign="middle" /> Automated Testing Suite

TurboTransfer includes **116 active automated tests** across Rust core, TUI, and Android JVM unit suites (plus 8 ignored hardware/live tests):

```bash
# Lightweight TUI unit & Ratatui TestBackend tests
cargo test -p turbotransfer-tui

# Offload core unit & integration tests to connected Snapdragon 8 Elite phone
bash tools/phone-builder.sh test turbotransfer-core

# Android JVM unit tests
(cd android && ./gradlew testDebugUnitTest)
```

### Verified Test Matrix

* **`turbotransfer-core` lib unit tests (22 passed, 1 ignored)**: Checksums (`xxHash64`, `CRC32c` combine), registry, ADB device parser, USB loopback `Hello` probe stubs, storage sanitization/preallocation, Wi-Fi Direct framing/heartbeat, and microsecond telemetry bottleneck classification.
* **`actor_tests` (6 tests)**: Single-writer `MetaActor` range coalescing, batching flush thresholds, non-Tokio pause/cancel thread safety, and crash recovery.
* **`benchmark_tests` (11 passed, 2 ignored)**: End-to-end loopback benchmark runs, 10-step calibration sweep, config store save/get/clear, ephemeral file lifecycle, and backward wire compatibility.
* **`chunk_benchmark_tests` (1 test)**: Multi-channel configuration throughput modeling.
* **`chunk_tests` (9 tests)**: Chunk boundary math (exact multiple, single-byte, remainder, zero-byte), xxHash64 & CRC32c reference vectors, manifest generation.
* **`cold_resume_tests` (3 tests)**: Process crash simulation mid-transfer with byte-for-byte CRC32c verification and live `MetaActor` auto-persistence.
* **`direct_cli_tcp_tests` (2 tests)**: Sequential multi-file transfers and loopback CLI transfer socket validation.
* **`protocol_tests` (5 tests)**: Wire framing, length prefix validation, message serialization roundtrips, malformed frame protection, and legacy ACK compatibility.
* **`scheduler_simulation_tests` (9 tests)**: AIMD window controller dynamics, asymmetric throughput distribution, transient latency recovery, channel count scaling, and completion prediction.
* **`speed_optimization_tests` (8 tests)**: 4x channel bonding, $O(1)$ GF(2) receiver out-of-order checksum finalization, duplicate chunk CRC table retention, storage prefetching, and vectored I/O integrity.
* **`stateless_data_path_tests` (3 tests)**: Chunk corruption NACK and retry, idempotent duplicate chunks, and end-to-end data pipeline verification.
* **`tcp_transport_tests` (5 tests)**: Direct frame exchanges, endpoint normalization, bidirectional transfers, disconnect handling, and wildcard binding.
* **`turbotransfer-tui` unit & UI tests (20 tests)**: 4-tab navigation & overlays, CLI positional args & bracketed-paste path parsing, adaptive 4-row half-block numerals vs compact `< 28`-row fallback, proportional split-bar failover rendering, Activity cursor clamping, bottleneck parity, and settings roundtrip persistence.
* **`android` JVM unit tests (12 tests)**: `BottleneckFormatterTest` (3), `SendViewModelTest` (5), `ReceiveViewModelTest` (2), and `UniFfiTcpTest` (2).
* **Live hardware suites (`usb_live_test`, `wifi_direct_live_test`, `hotspot_autoconnect_live_test` + 3 live unit tests — 8 ignored)**: Ignored by default for on-device hardware verification.

---

## <img src="docs/icons/package.svg" width="18" height="18" alt="" valign="middle" /> Automated Releases (GitHub Actions)

TurboTransfer features a fully automated GitHub Actions CI/CD release pipeline ([`.github/workflows/release.yml`](.github/workflows/release.yml)) that builds, packages, signs, and publishes official releases for **TUI** and **Android APK**:

### Released Artifacts

| Target | Architecture | Archive / File |
|---|---|---|
| **Android Companion App** | Universal (`arm64-v8a`, `armeabi-v7a`, `x86_64`, `x86`) | `turbotransfer-android.apk` (Signed, ready to install) |
| **Windows TUI** | `x86_64` (MSVC) | `turbotransfer-tui-windows-x86_64.zip` |
| **Linux TUI** | `x86_64` (GNU) | `turbotransfer-tui-linux-x86_64.tar.gz` |
| **Linux TUI (ARM)** | `aarch64` (GNU) | `turbotransfer-tui-linux-aarch64.tar.gz` |

### Triggering a Release

* **Via Git Tag**:
  ```bash
  git tag v1.0.0
  git push origin v1.0.0
  ```
* **Via GitHub Actions UI**:
  Navigate to **Actions** $\rightarrow$ **Release TurboTransfer (TUI + Android APK)** $\rightarrow$ **Run workflow** $\rightarrow$ Specify tag and release parameters.

---

## License

This project is licensed under the [MIT License](LICENSE).
