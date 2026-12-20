#!/bin/sh
set -eu

BIN_DIR="/usr/local/bin"
BIN_NAME="gavkit"
target="$BIN_DIR/$BIN_NAME"

if [ -t 1 ]; then
    GREEN='\033[1;32m'
    RESET='\033[0m'
else
    GREEN=''
    RESET=''
fi

if [ -t 2 ]; then
    RED='\033[1;31m'
    RESET_ERR='\033[0m'
else
    RED=''
    RESET_ERR=''
fi

fail() {
    printf '\n%s✗ uninstallation failed: %s%s\n' "$RED" "$*" "$RESET_ERR" >&2
    exit 1
}

if [ ! -e "$target" ]; then
    printf '%s is not installed\n' "$target"
    exit 0
fi

if [ "$(id -u)" -eq 0 ] || [ -w "$BIN_DIR" ]; then
    rm -f "$target" || fail "failed to remove $target"
elif command -v sudo >/dev/null 2>&1; then
    sudo rm -f "$target" || fail "failed to remove $target"
else
    fail "$BIN_DIR is not writable and sudo is not available"
fi

printf '\n%s✓ uninstallation successful%s\n' "$GREEN" "$RESET"
printf '  removed: %s\n' "$target"
