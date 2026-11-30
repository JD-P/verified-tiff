#!/usr/bin/env bash
set -euo pipefail
source scripts/env.sh
out="$PWD/target/lerc-fax-parity/portable"
tools_dir="$PWD/target/webp-fixes"
export CARGO_BUILD_JOBS=1
export CARGO_TARGET_DIR="$out/build"
export CARGO_TARGET_I586_UNKNOWN_LINUX_MUSL_RUNNER="$tools_dir/usr/bin/qemu-i386 -cpu pentium3"
VTIFF_EXPECT_FP_HARDWARE=0 cargo test --locked --release --target i586-unknown-linux-musl --test lerc_numeric --test lerc_packed --test lerc_checksum --test native_fax --test deflate_lookup -- --nocapture
cargo test --locked --release --target i586-unknown-linux-musl -p verified-tiff-simd --test lanes
export CARGO_TARGET_DIR="$out/sse2-build"
export CARGO_TARGET_I586_UNKNOWN_LINUX_MUSL_RUNNER="$tools_dir/usr/bin/qemu-i386 -cpu core2duo"
RUSTFLAGS='-C target-feature=+sse2,-avx,-avx2' VTIFF_EXPECT_FP_HARDWARE=1 cargo test --locked --release --target i586-unknown-linux-musl --test lerc_numeric --test lerc_packed --test lerc_checksum --test native_fax --test deflate_lookup -- --nocapture
RUSTFLAGS='-C target-feature=+sse2,-avx,-avx2' cargo test --locked --release --target i586-unknown-linux-musl -p verified-tiff-simd --test lanes
export CARGO_TARGET_DIR="$out/build"
portable_rust_sysroot="$(rustc --print sysroot)"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER="$portable_rust_sysroot/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld"
test -x "$CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_RUNNER="$tools_dir/usr/bin/qemu-aarch64 -cpu cortex-a53"
VTIFF_EXPECT_FP_HARDWARE=1 cargo test --locked --release --target aarch64-unknown-linux-musl --test lerc_numeric --test lerc_packed --test lerc_checksum --test native_fax --test deflate_lookup -- --nocapture
cargo test --locked --release --target aarch64-unknown-linux-musl -p verified-tiff-simd --test lanes
