#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/env.sh"
cd "$TIFF_ROOT"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}"
python3 compat/generate_fields.py --check
compiler="${CC:-cc}"
output="${VTIFF_COMPAT_OUTPUT:-$TIFF_ROOT/target/compat}"
mkdir -p "$output"
cargo_target="${CARGO_TARGET_DIR:-$TIFF_ROOT/target}"
case "$cargo_target" in /*) ;; *) cargo_target="$TIFF_ROOT/$cargo_target" ;; esac
cargo_args=(build --locked --release -p verified-tiff-capi)
archive_dir="$cargo_target/release"
if [ "${VTIFF_RUST_SANITIZE:-0}" = 1 ]; then
    rust_target="$(rustc -vV | sed -n 's/^host: //p')"
    [ -n "$rust_target" ] || { echo "Unable to determine Rust host target" >&2; exit 1; }
    export RUSTC_BOOTSTRAP=1
    export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-Zsanitizer=address -Cforce-frame-pointers=yes"
    cargo_args+=(--target "$rust_target")
    archive_dir="$cargo_target/$rust_target/release"
fi
CARGO_TARGET_DIR="$cargo_target" cargo "${cargo_args[@]}"
extra=()
link_extra=()
optimization="${VTIFF_C_OPT:--O2}"
if [ "${VTIFF_FUZZ_INSTRUMENT:-0}" = 1 ]; then
    extra=(-fsanitize=fuzzer-no-link,address,undefined,float-cast-overflow -fno-sanitize-recover=all -fno-omit-frame-pointer -ffp-contract=off)
elif [ "${VTIFF_SANITIZE:-0}" = 1 ]; then
    extra=(-fsanitize=address,undefined,float-cast-overflow -fno-sanitize-recover=all -fno-omit-frame-pointer -ffp-contract=off)
fi
if [ "${VTIFF_SANITIZE:-0}" = 1 ] && "$compiler" --version | head -1 | grep -qi clang; then
    extra+=(-shared-libsan)
    link_extra+=("-Wl,-rpath,$("$compiler" --print-runtime-dir)")
fi
"$compiler" -std=c11 "$optimization" -g -fPIC -Wall -Wextra -Werror "${extra[@]}" -Icompat -Icompat/include -c compat/tiff_compat.c -o "$output/tiff_compat.o"
python3 compat/generate_stubs.py "$output" "$compiler"
"$compiler" -std=c11 "$optimization" -g -fPIC -Wall -Wextra -Werror "${extra[@]}" -Icompat -Icompat/include -c "$output/stubs.c" -o "$output/stubs.o"
"$compiler" -shared "${extra[@]}" "${link_extra[@]}" -Wl,-z,defs,-z,relro,-z,now -Wl,-soname,libtiff.so.6 -Wl,--version-script="$output/exports.map" \
 "$output/tiff_compat.o" "$output/stubs.o" "$archive_dir/libverified_tiff_capi.a" -ldl -lpthread -lm -o "$output/libtiff.so.6"
ln -sfn libtiff.so.6 "$output/libtiff.so"
python3 compat/check_exports.py "$output"
echo "Compatibility library: $output/libtiff.so.6"
