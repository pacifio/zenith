#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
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
trap cleanup INT TERM EXIT

# ── Python venv setup ────────────────────────────────────────────
if [ ! -d "$VENV" ]; then
    echo "Creating Python venv..."
    python3 -m venv "$VENV"
    echo "Installing Python dependencies..."
    "$VENV/bin/pip" install -q -r "$ROOT/python/requirements.txt"
elif [ "$ROOT/python/requirements.txt" -nt "$VENV/.installed" ]; then
    echo "Updating Python dependencies..."
    "$VENV/bin/pip" install -q -r "$ROOT/python/requirements.txt"
fi
touch "$VENV/.installed"

# ── Build Rust ───────────────────────────────────────────────────
echo "Building Rust (release)..."
cargo build --release -p zn-app --manifest-path "$ROOT/Cargo.toml"

# ── Launch ───────────────────────────────────────────────────────
echo ""
echo "  ╔═══════════════════════════════════════╗"
echo "  ║       Zenith v0.1.0             ║"
echo "  ║  Ctrl+C to stop · 'q' closes webcam   ║"
echo "  ╚═══════════════════════════════════════╝"
echo ""

# Start Rust audio engine + UI
"$ROOT/target/release/zn-app" &
PIDS+=($!)

# Give the Rust side a moment to bind the UDP port
sleep 0.5

# Start Python vision pipeline
PYTHONPATH="$ROOT/python" "$VENV/bin/python" -m zenith_vision &
PIDS+=($!)

wait
