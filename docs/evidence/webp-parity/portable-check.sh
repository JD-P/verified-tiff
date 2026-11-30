#!/usr/bin/env bash
set -euo pipefail
source scripts/env.sh
out="$PWD/target/webp-parity/portable"
tools_dir="$PWD/target/webp-fixes"
export CARGO_TARGET_DIR="$out/build"
export CARGO_BUILD_JOBS=1
export CARGO_TARGET_I586_UNKNOWN_LINUX_MUSL_RUNNER="$tools_dir/usr/bin/qemu-i386 -cpu pentium3"
cargo test --locked --release --target i586-unknown-linux-musl --test vp8_primitives --test webp_simd
cargo test --locked --release --target i586-unknown-linux-musl -p verified-tiff-simd --test lanes
cargo build --locked --release --target i586-unknown-linux-musl --example vp8-native --example webp-native
deps="$CARGO_TARGET_DIR/i586-unknown-linux-musl/release/deps"
cargo build --locked --release --target i586-unknown-linux-musl -p verified-tiff-simd --message-format=json > "$out/artifacts.jsonl"
simd="$(python3 - "$out/artifacts.jsonl" <<'ARTIFACT'
import json,sys
paths=[p for line in open(sys.argv[1]) for r in [json.loads(line)] if r.get('reason')=='compiler-artifact' and r['target']['name']=='verified_tiff_simd' for p in r['filenames'] if p.endswith('.rlib')]
assert len(paths)==1,paths
print(paths[0])
ARTIFACT
)"
rustc --edition=2021 --target i586-unknown-linux-musl "$out/probe.rs" -L "dependency=$deps" -L "dependency=$CARGO_TARGET_DIR/release/deps" --extern "verified_tiff_simd=$simd" -o "$out/probe"
"$tools_dir/usr/bin/qemu-i386" -cpu pentium3 "$out/probe" 0
for example in vp8-native webp-native; do
    printf '#!/bin/sh\nexec "%s" -cpu pentium3 "%s" "$@"\n' "$tools_dir/usr/bin/qemu-i386" "$out/build/i586-unknown-linux-musl/release/examples/$example" > "$out/$example"
    chmod +x "$out/$example"
done
python3 - <<'PY'
import importlib,pathlib,sys,unittest
root=pathlib.Path.cwd()
sys.path.insert(0,str(root/'tests'))
for name in ('vp8_native','webp_native','webp_extended'):
    mod=importlib.import_module(name)
    mod.EXE=root/'target/webp-parity/portable'/('vp8-native' if name=='vp8_native' else 'webp-native')
    assert unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromModule(mod)).wasSuccessful()
PY
export CARGO_TARGET_I586_UNKNOWN_LINUX_MUSL_RUNNER="$tools_dir/usr/bin/qemu-i386 -cpu core2duo"
"$tools_dir/usr/bin/qemu-i386" -cpu core2duo "$out/probe" 1
cargo test --locked --release --target i586-unknown-linux-musl --test vp8_primitives --test webp_simd
cargo test --locked --release --target i586-unknown-linux-musl -p verified-tiff-simd --test lanes
for example in vp8-native webp-native; do
    printf '#!/bin/sh\nexec "%s" -cpu core2duo "%s" "$@"\n' "$tools_dir/usr/bin/qemu-i386" "$out/build/i586-unknown-linux-musl/release/examples/$example" > "$out/$example"
    chmod +x "$out/$example"
done
python3 - <<'PY'
import importlib,pathlib,sys,unittest
root=pathlib.Path.cwd()
sys.path.insert(0,str(root/'tests'))
for name in ('vp8_native','webp_native','webp_extended'):
    mod=importlib.import_module(name)
    mod.EXE=root/'target/webp-parity/portable'/('vp8-native' if name=='vp8_native' else 'webp-native')
    assert unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromModule(mod)).wasSuccessful()
PY
cargo build --locked --release --target aarch64-unknown-linux-musl -p verified-tiff-capi
mkdir -p "$out/arm-c"
printf '#!/bin/sh\nexec "%s" cc -target aarch64-linux-musl "$@"\n' "$tools_dir/zig/ziglang/zig" > "$out/zigcc"
chmod +x "$out/zigcc"
"$out/zigcc" -std=c11 -O2 -UNDEBUG -g -Icompat -Icompat/include -c compat/tiff_compat.c -o "$out/arm-c/tiff_compat.o"
python3 compat/generate_stubs.py "$out/arm-c" "$out/zigcc"
"$out/zigcc" -std=c11 -O2 -UNDEBUG -g -Icompat -Icompat/include -c "$out/arm-c/stubs.c" -o "$out/arm-c/stubs.o"
"$out/zigcc" -std=c11 -O3 -UNDEBUG -g -DVERIFIED_ADAPTER -Icompat/include -c benchmarks/reader.c -o "$out/arm-c/reader.o"
arm_libs="$(rustc --print target-libdir --target aarch64-unknown-linux-musl)"
"$tools_dir/zig/ziglang/zig" cc -target aarch64-linux-musl -static -o "$out/arm-reader" "$out/arm-c/reader.o" "$out/arm-c/tiff_compat.o" "$out/arm-c/stubs.o" "$out/build/aarch64-unknown-linux-musl/release/libverified_tiff_capi.a" "$arm_libs/self-contained/libunwind.a" -ldl -lpthread -lm
python3 - <<'PY'
import hashlib,json,pathlib,subprocess,tempfile
root=pathlib.Path.cwd()
out=root/'target/webp-parity/portable'
oracle=root/'target/reader-benchmark/reference'
qemu=root/'target/webp-fixes/usr/bin/qemu-aarch64'
cases=[]
with tempfile.TemporaryDirectory(dir=out) as td:
    pixels=pathlib.Path(td)/'pixels'
    for path in sorted((root/'target/reader-benchmark/inputs').glob('webp-*.tif')):
        for mode in ('native','rgba','crop'):
            args=[path,mode,'0','memory',pixels]
            subprocess.run([oracle,*args],check=True,stdout=subprocess.DEVNULL)
            expected=pixels.read_bytes()
            subprocess.run([qemu,'-cpu','cortex-a53',out/'arm-reader',*args],check=True,stdout=subprocess.DEVNULL)
            assert expected==pixels.read_bytes(),(path,mode)
            cases.append(dict(fixture=path.stem,mode=mode,sha256=hashlib.sha256(expected).hexdigest()))
assert len(cases)==24
(out/'aarch64.json').write_text(json.dumps(dict(cpu='QEMU Cortex-A53',reader_sha256=hashlib.sha256((out/'arm-reader').read_bytes()).hexdigest(),cases=cases),indent=2)+'\n')
print('AArch64 ordinary scalar dispatch matched the pinned C decoder on all 24 public TIFF reads.')
PY
