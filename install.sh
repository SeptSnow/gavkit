#!/bin/sh
set -eu

REPO="SeptSnow/gavkit"
BIN_DIR="/usr/local/bin"
BIN_NAME="gavkit"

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
    printf '\n%s✗ installation failed: %s%s\n' "$RED" "$*" "$RESET_ERR" >&2
    exit 1
}

case "$(uname -s)" in
    Linux) ;;
    *) fail "unsupported operating system: $(uname -s)" ;;
esac

case "$(uname -m)" in
    x86_64 | amd64) target="linux-x86_64" ;;
    *) fail "unsupported architecture: $(uname -m)" ;;
esac

if ! command -v curl >/dev/null 2>&1 && ! command -v wget >/dev/null 2>&1; then
    fail "curl or wget is required"
fi

download() {
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL -o "$2" "$1"
    else
        wget -qO "$2" "$1"
    fi
}

resolve_latest() {
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL -o /dev/null -w '%{url_effective}' \
            "https://github.com/${REPO}/releases/latest" | sed 's#.*/tag/##'
    else
        wget -qO- "https://api.github.com/repos/${REPO}/releases/latest" |
            sed -n 's/.*"tag_name":[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1
    fi
}

tag="${1:-${VERSION:-latest}}"
if [ "$tag" = "latest" ]; then
    tag="$(resolve_latest)"
    [ -n "$tag" ] || fail "failed to resolve the latest release"
fi

asset="${BIN_NAME}-${tag}-${target}.tar.gz"
url="https://github.com/${REPO}/releases/download/${tag}/${asset}"

tmp_dir="$(mktemp -d)" || fail "failed to create temporary directory"
cleanup() {
    rm -rf "$tmp_dir"
}
trap cleanup EXIT INT TERM

download "$url" "$tmp_dir/$asset" || fail "failed to download $url"
tar -xzf "$tmp_dir/$asset" -C "$tmp_dir" || fail "failed to extract $asset"
[ -f "$tmp_dir/$BIN_NAME" ] || fail "archive does not contain $BIN_NAME"
chmod 0755 "$tmp_dir/$BIN_NAME" || fail "failed to set executable permissions"

if [ ! -d "$BIN_DIR" ]; then
    if [ "$(id -u)" -eq 0 ]; then
        mkdir -p "$BIN_DIR" || fail "failed to create $BIN_DIR"
    elif command -v sudo >/dev/null 2>&1; then
        sudo mkdir -p "$BIN_DIR" || fail "failed to create $BIN_DIR"
    else
        fail "$BIN_DIR does not exist and sudo is not available"
    fi
fi

if [ "$(id -u)" -eq 0 ] || [ -w "$BIN_DIR" ]; then
    install -m 0755 "$tmp_dir/$BIN_NAME" "$BIN_DIR/$BIN_NAME" ||
        fail "failed to install to $BIN_DIR/$BIN_NAME"
elif command -v sudo >/dev/null 2>&1; then
    sudo install -m 0755 "$tmp_dir/$BIN_NAME" "$BIN_DIR/$BIN_NAME" ||
        fail "failed to install to $BIN_DIR/$BIN_NAME"
else
    fail "$BIN_DIR is not writable and sudo is not available"
fi

installed_version="$("$BIN_DIR/$BIN_NAME" --version 2>/dev/null)" ||
    fail "installed binary could not be executed"

printf '\n%s✓ installation successful%s\n' "$GREEN" "$RESET"
printf '  package: %s\n' "$tag"
printf '  location: %s\n' "$BIN_DIR/$BIN_NAME"
printf '  version: %s\n' "$installed_version"
