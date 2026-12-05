# TurboTransfer AI Engineering, Build & Verification Policy

> **CRITICAL WORKSPACE RULES FOR ALL AI AGENTS**
>
> 1. **OFFLOAD HEAVY RUST COMPILATIONS & TESTS TO SNAPDRAGON 8 ELITE (WHEN CONNECTED)**:
>    - Do **NOT** run heavy workspace test suites (`cargo test --workspace`) or Android cross-compilations (`cargo build --target aarch64-linux-android`) directly on the host laptop (AMD Ryzen 5 3550H).
>    - On **Linux / macOS**, use `./tools/phone-builder.sh`.
>    - On **Windows**, use `powershell -ExecutionPolicy Bypass -File .\tools\phone-builder.ps1`.
> 2. **CROSS-LAYER CONSISTENCY (`core/` ↔ `tui/` ↔ `android/`)**:
>    - Whenever `core/src/uniffi_interface.rs` or shared protocol/transfer types change, inspect and update `core/`, `tui/`, `cli/`, and `android/` together.
> 3. **MANDATORY VERIFICATION GATE (`./tools/verify.sh`)**:
>    - Before finishing any turn that modified code (`core/`, `tui/`, `cli/`, `android/app/src/`, `Cargo.toml`, `Cargo.lock`), run `./tools/verify.sh` (or `bash tools/verify.sh` — automatically rebuilds `build-core` if `core/` changed, runs Rust + Android unit tests + Debug APK, and builds desktop TUI if `core/`/`tui/` changed) and fix all failures.
>    - When an ADB phone is connected and `core/` or `android/` changed, also install and verify runtime UI/logs via `./tools/verify-device.sh --skip-build` after `./tools/verify.sh` (so `jniLibs` are not overwritten after verification).
> 4. **DESKTOP TUI RELEASE BUILD**:
>    - `turbotransfer-tui` is desktop-only (not compiled inside Termux `target_os = "android"`). When `tui/` or shared `core/` behavior used by TUI changes, `./tools/verify.sh` (or `cargo build --release -p turbotransfer-tui`) builds `target/release/tui` on Linux (`target\release\tui.exe` on Windows).
> 5. **NON-CODER VERIFICATION & PLAIN-ENGLISH REPORTING**:
>    - The project owner verifies **outcomes, UI behavior, and test proof**, not raw code diffs.
>    - Before large features, align on plain-English *Given / When / Then* acceptance criteria (`docs/specs/_TEMPLATE.md`).
>    - Run an independent review (`code-reviewer` subagent / `code-review` skill once `coderabbit` CLI is installed, or a fresh isolated adversarial subagent) on non-trivial diffs.
>    - In final summaries, state clearly in plain English: what changed from a user's perspective, exact verification commands run, pass/fail/skipped status (never hide offline skips), and any screenshots/log checks observed.
>    - Note: `.agents/hooks.json` executes Bash hook scripts (on Windows, ensure Git Bash/WSL `sh` is available or run Gradle + `phone-builder.ps1` directly).
> 6. **MINIMAL CLEAN CHANGES (`ponytail` discipline)**:
>    - Reuse existing helpers and patterns; prefer the smallest clean diff over unrequested abstractions or new dependencies.

---

## Mandatory Command Reference

### Linux / macOS (Bash)
```bash
# Check Snapdragon 8 Elite SSH/ADB build node
./tools/phone-builder.sh status

# Build Rust core + regenerate UniFFI Kotlin bindings on phone
./tools/phone-builder.sh build-core

# Run Rust tests on phone (turbotransfer-core or workspace)
./tools/phone-builder.sh test turbotransfer-core
./tools/phone-builder.sh test workspace

# Build Android APK, install, and launch on connected phone
./tools/phone-builder.sh deploy

# Unified verification gate (Rust + Android Gradle unit tests + Debug APK)
./tools/verify.sh
./tools/verify.sh --full        # Also runs CLI phone tests + release TUI build

# Live phone smoke check (installs verified APK + MainActivity intents + layout/screenshot + logcat)
./tools/verify-device.sh --skip-build
```

### Windows (PowerShell)
```powershell
powershell -ExecutionPolicy Bypass -File .\tools\phone-builder.ps1 status
powershell -ExecutionPolicy Bypass -File .\tools\phone-builder.ps1 build-core
powershell -ExecutionPolicy Bypass -File .\tools\phone-builder.ps1 test -Package turbotransfer-core
powershell -ExecutionPolicy Bypass -File .\tools\phone-builder.ps1 test -Package workspace
powershell -ExecutionPolicy Bypass -File .\tools\phone-builder.ps1 deploy
```

### Parallel Android + Desktop TUI Build
Run these concurrently when updating shared transfer logic:
1. `./tools/phone-builder.sh deploy` (or `.\tools\phone-builder.ps1 deploy` on Windows)
2. `cargo build --release -p turbotransfer-tui`
