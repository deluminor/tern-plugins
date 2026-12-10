#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
plugin="plugins/knowledge"

echo "== cargo fmt --check"
cargo fmt --all -- --check

echo "== cargo clippy"
cargo clippy --workspace --all-targets -- -D warnings

echo "== cargo test (includes the Luau harness)"
cargo test --workspace

echo "== graph page tests"
node --test tests/web/*.test.js

echo "== no tern.override in plugin Luau"
if grep -rn --include='*.luau' 'tern\.override' "$plugin"; then
	echo "FAIL: plugin Luau must not register tern.override" >&2
	exit 1
fi

echo "== helper links no network crates"
network="$(cargo tree -p knowledge-helper -e normal --prefix none |
	awk '{print $1}' | grep -E -x '(tokio|mio|hyper|reqwest|ureq|socket2|rustls|native-tls|h2|quinn|axum|tungstenite)' || true)"
if [ -n "$network" ]; then
	echo "FAIL: helper depends on network crates: $network" >&2
	exit 1
fi

echo "== luau-lsp"
if command -v luau-lsp >/dev/null 2>&1 && command -v tern >/dev/null 2>&1; then
	types="$(mktemp -d)"
	trap 'rm -rf "$types"' EXIT
	tern plugin types "$types"
	luau-lsp analyze --definitions="$types/tern.d.luau" "$plugin/host.luau" "$plugin/window.luau" "$plugin/src"
else
	echo "SKIPPED: luau-lsp (or tern for its type definitions) not installed"
fi

echo "All checks passed"
