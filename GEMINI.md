# TurboTransfer Antigravity Instructions

@[AGENTS.md](AGENTS.md)

## Antigravity Workflow Conventions

- **Default Communication:** Use clear, concise, plain English focused on user-visible behavior, test results, and runtime evidence. Keep `caveman` strictly on-demand (only when the user invokes `/caveman`).
- **Before Big Changes:** Use `/grill-me` and `/plan` with plain-English *Given / When / Then* acceptance criteria (`docs/specs/_TEMPLATE.md`) before touching code.
- **Parallel & Isolated Subagents:** Use `invoke_subagent` / `run_workflow` / `/teamwork` when changes span `core/`, `tui/`, and `android/`, and run an independent reviewer (`code-reviewer` subagent / `code-review` skill once `coderabbit` CLI is installed, or a fresh adversarial subagent) before handing off non-trivial changes.
- **Visual Verification:** Use the **Android Compose Preview** (`compose-preview`) and **Android Device Hub** (`android-device-hub`) panes plus `./tools/verify-device.sh --skip-build` after `./tools/verify.sh` (`android layout`, `android screen capture`, `adb logcat`) to verify UI changes visually.
- **Hooks:** `.agents/hooks.json` guards destructive or heavy laptop Cargo commands and prevents finishing a code-editing turn until `./tools/verify.sh` passes on the current working tree state.
