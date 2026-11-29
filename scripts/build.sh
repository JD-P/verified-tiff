#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/env.sh"
cd "$TIFF_ROOT"
# Keep compiler memory bounded on small native builders such as the PinePhone.
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}"
if [ ! -x "$CARGO_HOME/bin/rustup" ]; then
    echo 'Run python3 scripts/bootstrap.py to install the pinned Rust toolchain.' >&2
    exit 1
fi
python3 scripts/audit.py
cargo build --locked --release --bin verified-tiff
