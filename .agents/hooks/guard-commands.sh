#!/usr/bin/env bash
set -euo pipefail

PAYLOAD="$(cat)"
if command -v jq >/dev/null 2>&1; then
    CMD="$(printf '%s' "$PAYLOAD" | jq -r '.toolCall.args.CommandLine // ""' 2>/dev/null || true)"
else
    CMD="$(printf '%s' "$PAYLOAD" | python3 -c 'import json,sys; d=json.load(sys.stdin); print((d.get("toolCall") or {}).get("args",{}).get("CommandLine",""))' 2>/dev/null || true)"
fi

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

if [[ -z "$CMD" ]]; then
    echo '{"decision":"allow"}'
    exit 0
fi

# Block catastrophic rm -rf / -fr / --recursive --force targeting root or home.
if printf '%s' "$CMD" | grep -E -q '(^|[;&|[:space:]])rm[[:space:]]+((-[a-zA-Z]*[rR][a-zA-Z]*f|-[a-zA-Z]*f[a-zA-Z]*[rR]|-r[[:space:]]+-f|-f[[:space:]]+-r|--recursive[[:space:]]+--force|--force[[:space:]]+--recursive))[[:space:]]+(/|/\*|~|~/|\$HOME|\$\{HOME\})([[:space:]]|$)'; then
    echo '{"decision":"deny","reason":"Blocked destructive rm targeting root or home directory."}'
    exit 0
fi

if printf '%s' "$CMD" | grep -E -q '(^|[;&|[:space:]])git[[:space:]]+push[[:space:]]+.*(--force|-f)([[:space:]]|$)|git[[:space:]]+reset[[:space:]]+--hard'; then
    echo '{"decision":"ask","reason":"Force-push or hard git reset can discard history or unverified work. Please confirm."}'
    exit 0
fi

# Guard against running heavy Android cross-compiles or Rust test suites directly on the laptop
# using POSIX ERE boundaries (compatible with both GNU and BSD/macOS grep).
if printf '%s' "$CMD" | grep -E -q '(^|[^[:alnum:]_-])cargo[[:space:]]+(test|bench)([^[:alnum:]_-]|$)'; then
    if [[ -x "$REPO_ROOT/tools/phone-builder.sh" ]] && "$REPO_ROOT/tools/phone-builder.sh" status >/dev/null 2>&1; then
        echo '{"decision":"deny","reason":"Snapdragon 8 Elite phone builder is online. Run ./tools/phone-builder.sh test <package> (or ./tools/verify.sh) instead of compiling heavy Rust test suites on the host laptop."}'
        exit 0
    fi
    if printf '%s' "$CMD" | grep -E -q -- '--workspace|--all'; then
        echo '{"decision":"ask","reason":"Phone builder is offline and running full workspace cargo tests/benches locally will heat up the Ryzen 5 3550H laptop. Prefer ./tools/verify.sh or confirm if you really want to run it locally."}'
        exit 0
    fi
fi

if printf '%s' "$CMD" | grep -E -q 'cargo[[:space:]]+build([^[:alnum:]_-]|$).*--target([[:space:]]+|=)aarch64-linux-android'; then
    echo '{"decision":"deny","reason":"Do not cross-compile aarch64-linux-android on the laptop. Run ./tools/phone-builder.sh build-core instead."}'
    exit 0
fi

echo '{"decision":"allow"}'
