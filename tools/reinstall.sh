#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DEB="$REPO_DIR/src-tauri/target/release/bundle/deb/FaultQuill_0.1.0_amd64.deb"

echo "==> Buildando FaultQuill..."
cd "$REPO_DIR"
pnpm tauri build

echo ""
echo "==> Desinstalando versão anterior (se existir)..."
sudo dpkg -r fault-quill 2>/dev/null || true

echo ""
echo "==> Instalando versão nova: $DEB"
sudo dpkg -i "$DEB"

echo ""
echo "✓ FaultQuill reinstalado com sucesso."
