#!/usr/bin/env bash
set -euo pipefail

REPO="${SESMOTION_REPO:-MeerAzmaanAli/SesMotion}"
VERSION="${SESMOTION_VERSION:-latest}"
INSTALL_DIR="${SESMOTION_INSTALL_DIR:-$HOME/.local/bin}"

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
  Linux)
    case "$ARCH" in
      x86_64|amd64) ASSET="sesmotion-linux-x86_64.tar.gz" ;;
      aarch64|arm64) ASSET="sesmotion-linux-aarch64.tar.gz" ;;
      *) echo "Unsupported Linux arch: $ARCH" >&2; exit 1 ;;
    esac
    ;;
  Darwin)
    case "$ARCH" in
      x86_64) ASSET="sesmotion-macos-x86_64.tar.gz" ;;
      arm64|aarch64) ASSET="sesmotion-macos-aarch64.tar.gz" ;;
      *) echo "Unsupported macOS arch: $ARCH" >&2; exit 1 ;;
    esac
    ;;
  *)
    echo "Unsupported OS: $OS (use scripts/install.ps1 on Windows)" >&2
    exit 1
    ;;
esac

if [ "$VERSION" = "latest" ]; then
  URL="https://github.com/$REPO/releases/latest/download/$ASSET"
else
  URL="https://github.com/$REPO/releases/download/$VERSION/$ASSET"
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "Downloading $URL..."
curl -fsSL "$URL" -o "$TMP_DIR/$ASSET"
tar -xzf "$TMP_DIR/$ASSET" -C "$TMP_DIR"

mkdir -p "$INSTALL_DIR"
install -m 755 "$TMP_DIR/sesmotion" "$INSTALL_DIR/sesmotion"
install -m 755 "$TMP_DIR/sesmotion-mcp" "$INSTALL_DIR/sesmotion-mcp"

echo "Installed sesmotion and sesmotion-mcp to $INSTALL_DIR"
