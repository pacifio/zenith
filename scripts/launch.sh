#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VENV="$ROOT/python/.venv"
PIDS=()

cleanup() {
    echo ""
    echo "Shutting down..."
    for pid in "${PIDS[@]}"; do
        kill "$pid" 2>/dev/null || true
    done
    wait 2>/dev/null
    echo "Done."
}
trap cleanup INT TERM

# Python venv
if [ ! -d "$VENV" ]; then
    echo "Creating Python venv..."
    python3 -m venv "$VENV"
fi

echo "Installing Python dependencies..."
"$VENV/bin/pip" install -q -r "$ROOT/python/requirements.txt"

# Build Rust in release mode
echo "Building Rust (release)..."
cargo build --release -p zn-app --manifest-path "$ROOT/Cargo.toml"

# Start Rust audio engine
echo "Starting audio engine..."
"$ROOT/target/release/zn-app" &
PIDS+=($!)

# Start Python vision
echo "Starting vision pipeline..."
"$VENV/bin/python" -m zenith_vision &
PIDS+=($!)

echo "Zenith running. Press Ctrl+C to stop."
wait
