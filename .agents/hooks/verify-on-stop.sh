#!/usr/bin/env bash
set -euo pipefail

PAYLOAD="$(cat)"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO_ROOT"

if command -v jq >/dev/null 2>&1; then
    TERM_REASON="$(printf '%s' "$PAYLOAD" | jq -r '.terminationReason // ""' 2>/dev/null || true)"
    CONT_ACTIVE="$(printf '%s' "$PAYLOAD" | jq -r '.continuationActive // false' 2>/dev/null || true)"
else
    TERM_REASON="$(printf '%s' "$PAYLOAD" | python3 -c 'import json,sys; print(json.load(sys.stdin).get("terminationReason",""))' 2>/dev/null || true)"
    CONT_ACTIVE="$(printf '%s' "$PAYLOAD" | python3 -c 'import json,sys; print(str(json.load(sys.stdin).get("continuationActive",False)).lower())' 2>/dev/null || true)"
fi

# Never trap user-canceled, errored, or already-retried turns in a loop.
if [[ "$CONT_ACTIVE" == "true" ]]; then
    echo '{"decision":"allow"}'
    exit 0
fi

case "$TERM_REASON" in
    USER_CANCELED|ERROR|TERMINAL_CUSTOM_HOOK|MAX_INVOCATIONS|MAX_FORCED_INVOCATIONS|MAX_TOKEN_BUDGET_EXCEEDED)
        echo '{"decision":"allow"}'
        exit 0
        ;;
esac

if [[ ! -x "$REPO_ROOT/tools/verify.sh" ]]; then
    echo '{"decision":"allow"}'
    exit 0
fi

if "$REPO_ROOT/tools/verify.sh" --check-stamp >/dev/null 2>&1; then
    echo '{"decision":"allow"}'
    exit 0
fi

cat <<'EOF'
{"decision":"continue","reason":"Code files under core/, tui/, cli/, or android/ changed without a passing verification stamp on the current diff. Run ./tools/verify.sh (and ./tools/verify-device.sh --skip-build if an ADB phone is connected), fix any errors, and re-verify before finishing."}
EOF
