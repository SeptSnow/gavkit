#!/bin/sh
set -eu

BIN_DIR="/usr/local/bin"
BIN_NAME="gavkit"
target="$BIN_DIR/$BIN_NAME"

if [ ! -e "$target" ]; then
    printf '%s is not installed\n' "$target"
    exit 0
fi

if [ "$(id -u)" -eq 0 ] || [ -w "$BIN_DIR" ]; then
    rm -f "$target"
elif command -v sudo >/dev/null 2>&1; then
    sudo rm -f "$target"
else
    printf 'error: %s is not writable and sudo is not available\n' "$BIN_DIR" >&2
    exit 1
fi

printf 'removed %s\n' "$target"
