#!/usr/bin/env bash
# Rebuild docs/lyang.wasm. Needs: rustup target add wasm32-unknown-unknown
set -euo pipefail
cd "$(dirname "$0")"
RUSTFLAGS="-C link-arg=-zstack-size=8388608" cargo build --release --locked --target wasm32-unknown-unknown
cp "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/lyang_playground.wasm" ../docs/lyang.wasm
