#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
mkdir -p "$ROOT/certs"
if ! command -v mkcert >/dev/null 2>&1; then
  echo "mkcert is required (brew install mkcert)" >&2
  exit 1
fi
mkcert -cert-file "$ROOT/certs/localhost.crt" -key-file "$ROOT/certs/localhost.key" localhost 127.0.0.1 ::1
echo "Generated $ROOT/certs/localhost.crt and localhost.key"
