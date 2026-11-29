# Native ARM Linux builds

The bootstrap supports aarch64 Linux with glibc or musl, including postmarketOS
on the PinePhone. It keeps Rust 1.98.1, Cargo.lock and the pinned Verus/vstd
versions. Host-specific rustup 1.29.1 installers have SHA-256 pins in
`toolchain-lock.json`, obtained from the upstream Rust distribution. Tools are
installed under `.tools`; the system Rust installation is not replaced.

Install Python 3.11 or newer, Bash and a native C build toolchain. On
postmarketOS/Alpine these packages are `python3 bash build-base`. The optional
C library additionally uses binutils (`nm` and `readelf`). The independent
test oracles need CMake, pkgconf and zlib development headers.
The JPEG reference explicitly installs into `lib` so its layout is independent
of a distribution's `lib64` default.

The primitive VP8 oracle links the pinned upstream scalar `src/dsp/dec.c`
with `WEBP_DSP_OMIT_C_CODE=0`. libwebp normally omits that C implementation on
aarch64 and selects NEON even with `VP8GetCPUInfo=NULL`. Its narrow SIMD
intermediates differ on the existing extreme-coefficient tests. Explicitly
retaining the C reference preserves those tests and their wide expected
values. The whole-image WebP oracles keep ordinary native libwebp dispatch.

Full C numerical comparisons use `-ffp-contract=off` for the independent
libtiff reference. GCC's default GNU mode on aarch64 fused the multiply/add
in `LogL10toY`, while the C11 adapter emitted separate operations. The frozen
baseline and optimized reader produced identical helper bytes; the first
reference difference appeared at input 15. The reference build now selects
the adapter's separate-rounding policy, retaining exact comparison. The LERC
reference also uses separate multiplication and addition, matching its explicit
native bit model. These are test-reference compiler settings; the existing
trusted primitive contracts and production numerical formulas are unchanged.

```sh
python3 scripts/bootstrap.py
bash scripts/build.sh
target/release/verified-tiff input.tif output.pnm
bash scripts/build-compat.sh
```

`scripts/build.sh` builds the release CLI and audits the core and trusted
boundaries. Both build scripts default to one Cargo job to bound compiler
memory use on the phone; `CARGO_BUILD_JOBS` overrides this. Existing scripts
select the isolated toolchain through `scripts/env.sh`. For direct Cargo use:

```sh
source scripts/env.sh
cargo build --locked --release
```

WebP selects the existing scalar implementation on ARM. No NEON decoder,
codec FFI dependency, additional trusted primitive or conditional core
implementation is introduced. The five existing trusted floating-point
operations still require the environment described in
[native-float.md](native-float.md): nearest/ties-to-even, gradual underflow,
masked traps and no fast-math or fused reassociation.

## Native Verus

The pinned release provides a Linux x86-64/glibc binary; Linux ARM uses a source
build. Install Git as well as the build prerequisites above. The Z3 source
fallback also requires CMake and Ninja. Then run:

```sh
python3 scripts/bootstrap.py --verus-from-source
# Or, after an ordinary bootstrap:
python3 scripts/build-verus.py
source scripts/env.sh
"$VERUS" --version --output-json
bash scripts/verify.sh
```

The build script checks the Verus commit and every original file against a
SHA-256-pinned source archive. It uses the upstream Cargo lock and checks the
standalone vstd dependency resolution against that same pinned set. Rust's
`rustc-dev`, `llvm-tools` and `rustfmt` components are installed into the local
toolchain. Both compiler and proof worker counts default to one on ARM.
An explicit `--num-threads` overrides the proof worker default without changing
contracts, solver resource limits or the implementation seen by verification.

On aarch64/musl, Z3 4.16.0 comes from the pinned Alpine 3.24 package. Its
SHA-256 and APK signature are checked before extracting the executable locally;
no system package is replaced. Other hosts build the pinned Z3 source, and
`python3 scripts/build-verus.py --z3-from-source` requests that route explicitly.
The native verifier and its libraries are installed under
`.tools/verus-aarch64-unknown-linux-musl` on the PinePhone. Source and build
artifacts stay under `.tools/verus-native-source`. On musl the upstream compiler
flags are retained with `-C target-feature=-crt-static` added so the verifier
can link Rust's shared compiler driver. No verifier source patches are applied.

The script builds **and verifies** vstd with upstream `cargo-verus`, checks a
valid upstream example, and requires the intentionally false contract to fail
for its postcondition. Only then does it publish the native tool receipt.
These tool checks are separate from the decoder's full proof and negative
gates, which remain in `scripts/verify.sh`. An ordinary Cargo build supplies no
proof receipt. The default x86-64 bootstrap continues to use the pinned binary
release; `--verus-from-source` also works there.

This port changes build tooling only. The decoder, its models, contracts,
profile, trusted primitive sources and C ABI implementation are unchanged.
ARM execution testing supplies additional platform evidence; the historical
x86-64 proof receipts remain historical receipts.

## PinePhone execution evidence

The 2026-10-20 run on postmarketOS aarch64/musl built the release CLI and
`target/compat/libtiff.so.6` with Rust 1.98.1. The C library exports all 198
public symbols, hides the private bridge and depends only on musl and libgcc.
The recorded [receipt and logs](evidence/arm-build/summary.json) include:

- 75 Rust tests, including the hardware/software IEEE comparisons, scalar
  dispatch, exhaustive lane checks and wide VP8 transforms.
- 87 existing CLI test methods, run against the release executable with
  unchanged expectations and live independent oracles.
- 12 methods from `compat/tests/test.py`, including native and RGBA matrices,
  varargs/ownership/TLS checks, a prelinked consumer and 2,000 C mutations.
- All 31 original corpus images: exact lossless pixels and the existing
  JPEG tolerance (maximum channel error at most three).
- 20,000 deterministic core mutations. This is mutation smoke testing.
- All 108 tests of the separately built libtiff reference itself.

The initial VP8 primitive failure and its scalar-reference correction are
retained in the evidence. Whole-image reference dispatch was unchanged. The
receipt matches all 126 core files and both pairs of trusted source files to
the historical full-crate proof receipt. That build/test receipt contains no
fresh Verus, full C sanitizer or C coverage run. The glibc ARM bootstrap path has host-selection
checks; actual execution in this receipt is aarch64/musl only.

## PinePhone native Verus evidence

The separate [native Verus receipt](evidence/arm-verus/summary.json) records
Verus `0.2026.10.04.426d8b0` built on this PinePhone for
`aarch64-unknown-linux-musl`, with Rust 1.98.1 and Z3 4.16.0. All three
executables are AArch64 ELF files. The upstream vstd build verified 2,060
obligations with zero errors. The unchanged upstream vector example verified
nine obligations, compiled to an AArch64 executable and produced the exact
expected output. The intentionally false contract failed for its postcondition.
The project launcher also selects the native tools and imports the existing
audited trusted boundaries.

The logs retain interrupted, resumed build attempts. The initial Z3 source
build was stopped when the matching signed Alpine package was found; Z3 itself
was extracted from that pinned package, not compiled locally. Compiler and
macro compilation used two Cargo jobs; proof checking used one worker. The
musl link flag is the only addition to the upstream compiler flags, and all
original Verus source files match the pinned archive.

These are fresh native verifier and vstd checks. The TIFF decoder's full-crate
proof and 128 negative gates were not rerun in this tool-build pass. Its core
and trusted primitive sources still match the historical decoder proof receipt.
