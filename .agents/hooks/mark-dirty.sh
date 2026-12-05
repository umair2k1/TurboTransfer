#!/usr/bin/env bash
set -euo pipefail

PAYLOAD="$(cat)"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

if command -v jq >/dev/null 2>&1; then
    FILE_PATH="$(printf '%s' "$PAYLOAD" | jq -r '.toolCall.args.Path // .toolCall.args.TargetFile // .toolCall.args.AbsolutePath // .toolCall.args.file_path // .toolCall.args.path // ""' 2>/dev/null || true)"
    TOOL_ERR="$(printf '%s' "$PAYLOAD" | jq -r '.error // ""' 2>/dev/null || true)"
else
    FILE_PATH="$(printf '%s' "$PAYLOAD" | python3 -c 'import json,sys; d=json.load(sys.stdin); a=(d.get("toolCall") or {}).get("args") or {}; print(a.get("Path") or a.get("TargetFile") or a.get("AbsolutePath") or a.get("file_path") or a.get("path") or "")' 2>/dev/null || true)"
    TOOL_ERR="$(printf '%s' "$PAYLOAD" | python3 -c 'import json,sys; print(json.load(sys.stdin).get("error",""))' 2>/dev/null || true)"
fi

if [[ -n "$TOOL_ERR" || -z "$FILE_PATH" ]]; then
    echo '{}'
    exit 0
fi

REL_PATH="${FILE_PATH#"$REPO_ROOT"/}"
REL_PATH="${REL_PATH#./}"

case "$REL_PATH" in
    core/*|tui/*|cli/*|android/app/src/*|android/app/build.gradle.kts|android/build.gradle.kts|android/gradle/*|Cargo.toml|Cargo.lock)
        GIT_DIR="$(git rev-parse --git-dir 2>/dev/null || echo ".git")"
        git rev-parse HEAD 2>/dev/null > "${GIT_DIR}/turbotransfer-needs-verify" || touch "${GIT_DIR}/turbotransfer-needs-verify"
        ;;
esac

echo '{}'
