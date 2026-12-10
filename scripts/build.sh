#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

cargo build --release -p knowledge-helper

binary="knowledge-helper"
case "$(uname -s)" in
MINGW* | MSYS* | CYGWIN*) binary="$binary.exe" ;;
esac

dest="plugins/knowledge/bin"
mkdir -p "$dest"
cp "target/release/$binary" "$dest/$binary"
echo "Built $dest/$binary"
