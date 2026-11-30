#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/env.sh"
cd "$TIFF_ROOT"

clang="${CC:-clang}"
if ! command -v "$clang" >/dev/null 2>&1 || ! "$clang" --version | head -1 | grep -qi clang; then
    echo "The C fuzz targets require Clang with libFuzzer support." >&2
    exit 1
fi

out="${VTIFF_C_FUZZ_OUTPUT:-$TIFF_ROOT/target/c-fuzz}"
verified="$out/verified"
oracle_source="$out/oracle-source"
mkdir -p "$out/bin" "$out/corpus/abi-state" "$out/corpus/conformance" \
         "$out/artifacts/abi-state" "$out/artifacts/conformance"

archive="$TIFF_ROOT/.tools/tiff-$(python3 -c 'import json;print(json.load(open("toolchain-lock.json"))["libtiff"])').tar.gz"
if [ ! -f "$archive" ]; then
    python3 scripts/fetch-libtiff.py >/dev/null
fi
if [ ! -x "$oracle_source/configure" ]; then
    mkdir -p "$oracle_source"
    tar -xzf "$archive" -C "$oracle_source" --strip-components=1
fi

runtime="$($clang --print-runtime-dir)"
sanitizers=(-fsanitize=address,undefined -fno-sanitize-recover=all \
            -fno-omit-frame-pointer -ffp-contract=off)
if [ ! -f "$oracle_source/config.status" ]; then
    (
        cd "$oracle_source"
        CC="$clang" CFLAGS="-O1 -g ${sanitizers[*]}" \
        LDFLAGS="${sanitizers[*]} -shared-libsan -Wl,-rpath,$runtime" \
        ./configure --enable-shared --disable-static --disable-tools \
          --disable-tests --disable-docs --disable-jpeg --disable-old-jpeg \
          --disable-jbig --disable-lerc --disable-lzma --disable-zstd \
          --disable-webp
    )
fi
make -C "$oracle_source/libtiff" -j"${VTIFF_FUZZ_JOBS:-2}"
oracle="$oracle_source/libtiff/.libs/libtiff.so"
[ -f "$oracle" ] || { echo "Pinned shared libtiff oracle was not built" >&2; exit 1; }

CC="$clang" CARGO_TARGET_DIR="$out/cargo" VTIFF_COMPAT_OUTPUT="$verified" \
VTIFF_SANITIZE=1 VTIFF_FUZZ_INSTRUMENT=1 VTIFF_RUST_SANITIZE=1 \
VTIFF_C_OPT=-O1 bash scripts/build-compat.sh

fuzzer_flags=(-std=c11 -O1 -g -Wall -Wextra -Werror \
              -fsanitize=fuzzer,address,undefined,float-cast-overflow \
              -fno-sanitize-recover=all -fno-omit-frame-pointer \
              -ffp-contract=off -shared-libsan "-Wl,-rpath,$runtime")
"$clang" "${fuzzer_flags[@]}" -Icompat/include -Icompat/fuzz \
  compat/fuzz/abi_state.c -L"$verified" "-Wl,-rpath,$verified" -ltiff \
  -o "$out/bin/abi-state"
"$clang" "${fuzzer_flags[@]}" -Icompat/include -Icompat/fuzz \
  -DVERIFIED_LIBRARY=\"$verified/libtiff.so.6\" \
  -DORACLE_LIBRARY=\"$oracle\" compat/fuzz/conformance.c -ldl \
  -o "$out/bin/conformance"

python3 compat/fuzz/seed_corpus.py "$out/corpus/abi-state" \
  "$out/corpus/conformance"
export ASAN_OPTIONS="${ASAN_OPTIONS:-detect_leaks=0:abort_on_error=1}"
export UBSAN_OPTIONS="${UBSAN_OPTIONS:-halt_on_error=1:print_stacktrace=1}"
"$out/bin/abi-state" -runs=1 -max_len=1048608 \
  -dict=compat/fuzz/tiff.dict "$out/corpus/abi-state"
"$out/bin/conformance" -runs=1 -max_len=1048608 \
  -dict=compat/fuzz/tiff.dict "$out/corpus/conformance"
echo "Sanitized C fuzz targets: $out/bin"
