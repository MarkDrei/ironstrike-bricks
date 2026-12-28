#!/usr/bin/env bash
# Local quality gate, run before every push (CI only repeats it and publishes):
# format, lints, unit tests, web build, then a play-through in headless Chromium.
#   scripts/check.sh          everything
#   scripts/check.sh build    only the web build (into target/web)
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH" CARGO_BUILD_JOBS=3
wasm=wasm32-unknown-unknown
if [ "${1:-}" != build ]; then
  cargo fmt --all --check
  nice cargo clippy -q -p bricks_world --all-targets -- -D warnings
  nice cargo clippy -q -p bricks_game --target $wasm -- -D warnings
  nice cargo test -q -p bricks_world
  # Code that only exists on Windows (sound).
  nice cargo check -q -p bricks_game --target x86_64-pc-windows-gnu
fi
nice cargo build -q -p bricks_game --target $wasm
nice wasm-bindgen --target web --no-typescript --out-dir target/web target/$wasm/debug/bricks_game.wasm
cp -r web/index.html assets/voice target/web/
[ "${1:-}" = build ] || nice node scripts/capture.cjs e2e target/web
