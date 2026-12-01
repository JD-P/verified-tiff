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
case "$($clang -dumpmachine)" in
    x86_64-*) fuzzer_arch=x86_64 ;;
    aarch64-*) fuzzer_arch=aarch64 ;;
    *) echo "Unsupported libFuzzer host: $($clang -dumpmachine)" >&2; exit 1 ;;
esac
fuzzer_runtime="$($clang --print-resource-dir)/lib/linux/libclang_rt.fuzzer-$fuzzer_arch.a"
[ -f "$fuzzer_runtime" ] || { echo "Clang libFuzzer runtime was not found" >&2; exit 1; }
sanitizers=(-fsanitize=address,undefined -fno-sanitize-recover=all \
            -fno-omit-frame-pointer -ffp-contract=off)

# Build the checksum-pinned codec dependencies already used by the compatibility
# suite.  The conformance oracle intentionally enables every codec shared with
# the verified reader; LZMA/JBIG remain disabled because the verified reader
# does not implement them.
python3 scripts/jpeg-dependency.py >/dev/null
python3 scripts/webp-dependency.py >/dev/null
python3 scripts/zstd-dependency.py >/dev/null
python3 scripts/lerc-dependency.py >/dev/null
jpeg_version="$(python3 -c 'import json;print(json.load(open("toolchain-lock.json"))["libjpeg_turbo"])')"
jpeg_fuzz_build="$out/deps/jpeg-build"
jpeg_fuzz_prefix="$out/deps/jpeg"
cmake="$(command -v cmake || true)"
if [ -z "$cmake" ]; then
    cmake="$TIFF_ROOT/.tools/cmake/cmake/data/bin/cmake"
fi
if [ ! -f "$jpeg_fuzz_prefix/lib/libjpeg.a" ]; then
    "$cmake" -S "$TIFF_ROOT/.tools/libjpeg-turbo-$jpeg_version" \
      -B "$jpeg_fuzz_build" \
      -DCMAKE_BUILD_TYPE=RelWithDebInfo \
      -DCMAKE_INSTALL_PREFIX="$jpeg_fuzz_prefix" \
      -DCMAKE_INSTALL_LIBDIR=lib \
      -DCMAKE_POSITION_INDEPENDENT_CODE=ON \
      -DENABLE_SHARED=OFF -DENABLE_STATIC=ON -DWITH_SIMD=OFF
    "$cmake" --build "$jpeg_fuzz_build" -j"${VTIFF_FUZZ_JOBS:-2}"
    "$cmake" --install "$jpeg_fuzz_build"
fi
jpeg_include="$jpeg_fuzz_prefix/include"
jpeg_lib="$jpeg_fuzz_prefix/lib"
webp_include="$TIFF_ROOT/.tools/webp/include"
webp_lib="$TIFF_ROOT/.tools/webp/lib"
zstd_include="$TIFF_ROOT/.tools/zstd-$(python3 -c 'import json;print(json.load(open("toolchain-lock.json"))["zstd"])')/lib"
zstd_lib="$TIFF_ROOT/target/zstd-reference/lib"
lerc_include="$TIFF_ROOT/.tools/lerc-$(python3 -c 'import json;print(json.load(open("toolchain-lock.json"))["lerc"])')/src/LercLib/include"
lerc_lib="$TIFF_ROOT/target/lerc-reference"
export LD_LIBRARY_PATH="$lerc_lib:$zstd_lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
oracle_stamp="$oracle_source/.vtiff-full-codecs-v5"
if [ ! -f "$oracle_stamp" ]; then
    (
        cd "$oracle_source"
        if [ -f Makefile ]; then
            make distclean >/dev/null 2>&1 || true
        fi
        CC="$clang" CFLAGS="-O1 -g ${sanitizers[*]}" LIBS="-lsharpyuv" \
        LDFLAGS="${sanitizers[*]} -shared-libsan -Wl,-rpath,$runtime \
          -L$webp_lib -Wl,-rpath,$lerc_lib -Wl,-rpath,$zstd_lib" \
        ./configure --enable-shared --disable-static --disable-tools \
          --disable-tests --disable-docs --disable-jbig --disable-lzma \
          --with-jpeg-include-dir="$jpeg_include" \
          --with-jpeg-lib-dir="$jpeg_lib" \
          --with-webp-include-dir="$webp_include" \
          --with-webp-lib-dir="$webp_lib" \
          --with-zstd-include-dir="$zstd_include" \
          --with-zstd-lib-dir="$zstd_lib" \
          --with-lerc-include-dir="$lerc_include" \
          --with-lerc-lib-dir="$lerc_lib"
        touch "$oracle_stamp"
    )
fi
make -C "$oracle_source/libtiff" -j"${VTIFF_FUZZ_JOBS:-2}"
oracle="$oracle_source/libtiff/.libs/libtiff.so"
[ -f "$oracle" ] || { echo "Pinned shared libtiff oracle was not built" >&2; exit 1; }
for feature in JPEG_SUPPORT OJPEG_SUPPORT; do
    grep -q "#define $feature 1" "$oracle_source/libtiff/tiffconf.h" || {
        echo "Pinned oracle is missing $feature" >&2; exit 1;
    }
done
for feature in LERC_SUPPORT WEBP_SUPPORT ZSTD_SUPPORT; do
    grep -q "#define $feature 1" "$oracle_source/libtiff/tif_config.h" || {
        echo "Pinned oracle is missing $feature" >&2; exit 1;
    }
done

CC="$clang" CARGO_TARGET_DIR="$out/cargo" VTIFF_COMPAT_OUTPUT="$verified" \
VTIFF_SANITIZE=1 VTIFF_FUZZ_INSTRUMENT=1 VTIFF_RUST_SANITIZE=1 \
VTIFF_C_OPT=-O1 bash scripts/build-compat.sh

fuzzer_flags=(-std=c11 -O1 -g -Wall -Wextra -Werror \
              -fsanitize=fuzzer-no-link,address,undefined,float-cast-overflow \
              -fno-sanitize-recover=all -fno-omit-frame-pointer \
              -ffp-contract=off -shared-libsan "-Wl,-rpath,$runtime")
# Link libFuzzer explicitly after the shared ASan runtime.  Clang otherwise puts
# libstdc++ first in DT_NEEDED, which makes ASan reject the process at startup.
"$clang" "${fuzzer_flags[@]}" -Icompat/include -Icompat/fuzz \
  compat/fuzz/abi_state.c -L"$verified" "-Wl,-rpath,$verified" -ltiff \
  -Wl,--whole-archive "$fuzzer_runtime" -Wl,--no-whole-archive -lstdc++ -lm \
  -o "$out/bin/abi-state"
"$clang" "${fuzzer_flags[@]}" -Icompat/include -Icompat/fuzz \
  -DVERIFIED_LIBRARY=\"$verified/libtiff.so.6\" \
  -DORACLE_LIBRARY=\"$oracle\" compat/fuzz/conformance.c \
  compat/fuzz/tiff_model.c \
  -Wl,--whole-archive "$fuzzer_runtime" -Wl,--no-whole-archive -lstdc++ \
  -ldl -lm -o "$out/bin/conformance"

python3 compat/fuzz/seed_corpus.py --abi "$out/corpus/abi-state" \
  --conformance "$out/corpus/conformance"
export ASAN_OPTIONS="${ASAN_OPTIONS:-detect_leaks=0:abort_on_error=1}"
export UBSAN_OPTIONS="${UBSAN_OPTIONS:-halt_on_error=1:print_stacktrace=1}"
"$out/bin/abi-state" -runs=1 -max_len=1048608 \
  -dict=compat/fuzz/tiff.dict "$out/corpus/abi-state"
"$out/bin/conformance" -runs=1 -max_len=1048608 \
  -dict=compat/fuzz/tiff.dict "$out/corpus/conformance"
echo "Sanitized C fuzz targets: $out/bin"
