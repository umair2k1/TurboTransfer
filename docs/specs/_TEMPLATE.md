# Feature Spec: <Short Feature Name>

**Status:** Draft / Approved / Verified  
**Owner Intent (Plain English):**  
> Describe in 2-3 sentences what problem this solves or what you want to see/do in TurboTransfer.

---

## 1. User Journey (Step by Step)
1. User opens ...
2. User taps / runs ...
3. App / TUI / CLI responds by ...

## 2. Plain-English Acceptance Checklist (Given / When / Then)
- [ ] **Scenario 1 (Happy Path):** Given ..., when ..., then ...
- [ ] **Scenario 2 (Disconnect / Error / Edge Case):** Given ..., when ..., then ...
- [ ] **Scenario 3 (Cross-Device Parity):** Behavior matches between Android, TUI, and CLI where applicable.

## 3. Out of Scope (Do Not Change)
- List behaviors or screens that must remain untouched.

## 4. Affected Layers
- [ ] `core/` (Rust engine / protocol / UniFFI)
- [ ] `tui/` (Desktop terminal UI)
- [ ] `cli/` (Desktop CLI)
- [ ] `android/` (Kotlin / Jetpack Compose UI)

## 5. Proof Required Before Reporting Done
- [ ] `./tools/verify.sh` passes (state whether Snapdragon phone tests ran or were offline-skipped).
- [ ] `./tools/verify-device.sh --skip-build` passes after `./tools/verify.sh` with screenshot + clean `logcat` (if Android/core changed and phone is connected).
- [ ] Independent review completed (`code-reviewer` subagent / `code-review` skill or isolated adversarial subagent).
- [ ] New regression test added covering the key acceptance scenario or fixed bug.
