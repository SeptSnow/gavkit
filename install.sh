#!/bin/sh
set -eu

REPO="SeptSnow/gavkit"
BIN_DIR="/usr/local/bin"
BIN_NAME="gavkit"

fail() {
    printf 'error: %s\n' "$*" >&2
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

tmp_dir="$(mktemp -d)"
cleanup() {
    rm -rf "$tmp_dir"
}
trap cleanup EXIT INT TERM

download "$url" "$tmp_dir/$asset" || fail "failed to download $url"
tar -xzf "$tmp_dir/$asset" -C "$tmp_dir"
[ -f "$tmp_dir/$BIN_NAME" ] || fail "archive does not contain $BIN_NAME"
chmod 0755 "$tmp_dir/$BIN_NAME"

if [ ! -d "$BIN_DIR" ]; then
    if [ "$(id -u)" -eq 0 ]; then
        mkdir -p "$BIN_DIR"
    elif command -v sudo >/dev/null 2>&1; then
        sudo mkdir -p "$BIN_DIR"
    else
        fail "$BIN_DIR does not exist and sudo is not available"
    fi
fi

if [ "$(id -u)" -eq 0 ] || [ -w "$BIN_DIR" ]; then
    install -m 0755 "$tmp_dir/$BIN_NAME" "$BIN_DIR/$BIN_NAME"
elif command -v sudo >/dev/null 2>&1; then
    sudo install -m 0755 "$tmp_dir/$BIN_NAME" "$BIN_DIR/$BIN_NAME"
else
    fail "$BIN_DIR is not writable and sudo is not available"
fi

printf 'installed %s to %s\n' "$tag" "$BIN_DIR/$BIN_NAME"
"$BIN_DIR/$BIN_NAME" --version
