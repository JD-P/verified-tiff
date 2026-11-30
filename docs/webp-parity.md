# WebP reader parity

This pass targets eighteen public reads: native RGB/RGBA, full RGBA, and cropped
RGBA for the six non-textured WebP fixtures. The comparison includes a fresh
handle and the complete operation. The baseline is `88b059341bf6fc0f2460952d4711da96c89cc0e7`,
rebuilt on the same host with the pinned toolchain. The C reference remains
libtiff 4.7.1 with libwebp 1.6.0.

An independent check with twelve balanced adjacent C/verified pairs per case
puts **all eighteen at parity or faster**: **0.755× C time** geometrically,
with the slowest median pair at **0.997×**.
[Adjacent-pair receipt](evidence/webp-parity/adjacent-18.json)

Across those eighteen operations, the geometric mean falls from **2.983× C
time to 0.764×**, a **3.90× speedup** over the rebuilt baseline. Seventeen paths
are faster than C. The slowest, opaque lossy native output, takes 4.602 ms
versus C's 4.503 ms: **1.022×**, within 2.2% of parity.
[All eighteen measurements](evidence/webp-parity/targeted.md) ·
[Nine-round receipt](evidence/webp-parity/paired-18.json)

Across all 95 main decode workloads, the geometric-mean ratio falls from
**1.705× to 1.249× C time**. The 24 WebP operations together take **0.872× C
time**. The other 71 main operations use 6.3% less time geometrically. The complete
suite retains every measurement; independent longer rechecks investigate its
apparent regressions rather than replacing them.
[All regression rechecks](evidence/webp-parity/regressions-recheck.json)

The shorter full-suite batches have more timing variability: their largest
target ratio is 1.078× C, compared with 1.022× in the nine-round run and 0.997×
in the adjacent-pair check. Every original sample is retained. Rechecking all
five apparent main-workload regressions above 10% with 500 ms adjacent batches
finds none above 10%; the largest is 7.5%.

The [measurement receipt](evidence/webp-parity/performance.json) and
[complete workload table](evidence/webp-parity/workloads.csv) distinguish this
population from all 95 main decode operations. Timings are shuffled, serial
batches pinned to one CPU. Every before/after output must match byte for byte,
including JPEG. All 24 generated WebP public reads must also match C exactly.
The benchmark retains its existing raised limits: 16 GiB input, 1 GiB output,
and one trillion abstract work units per read, admitting the complete corpus.
The library's default limits are unchanged.

The [remaining performance report](remaining-performance.md) ranks the current
gaps across all 95 main operations and records fresh profiles of LERC, fax,
JPEG, textured WebP, LZW, Predictor 3 and Zstd.

## Removing repeated work

VP8 updates its arithmetic reader and coefficient output in place. Its cache
retains the seven-byte refill overlap and exact unpadded ending. Boolean
nonzero flags and specialized coefficient blocks expose already proved table
bounds to the compiler. Quantization scales are cached once per macroblock;
DC-only reconstruction reuses equal prediction rows. These changes refine the
original bit, tree, coefficient, and pixel models.

The filter computes sixteen positions together. Eight U positions and eight V
positions share one numerical batch; the proof keeps the two planes separate.
Contiguous horizontal rows stay contiguous, avoiding two square gathers and a
join. The scalar reference still determines edge order, including intersecting
horizontal and vertical edges. CPUs without SSE2 select the original scalar
filter.

Paired output rows share their seventeen-sample chroma windows. An optional
AVX2 kernel converts 32 pixels at a time; SSE2 and scalar fallbacks retain the
same integer rounding. Opaque three-channel VP8 segments render directly to
RGB. The final partial vector replicates the image edge in fixed scratch and
publishes only valid pixels. This removes a complete RGBA-to-RGB image pass.
ALPH-bearing and lossless segments retain their existing validation paths.

The release profile uses Thin LTO with one code generation unit. Thin LTO was
faster than Fat LTO on the integer-predictor and PackBits controls. Lazy zeroed
allocation is confined to WebP workspaces; other codecs
retain their existing buffer initialization.

VP8L copies bounded match spans, fills distance-one runs, coalesces identical
cache updates without changing their order, and batches predictor and green
transforms. Direct ALPH decoding handles packed palettes and horizontal byte
prefixes while retaining the full-color fallback for cross-channel dependencies.

## Contracts and trust

Core success still means the same accepted stream and exact modeled pixels.
Work reservations, strict endings, initialized output, and source/output suffix
frames remain checked. SIMD batching does not omit compressed-input decisions.
The public C reader continues to stage output privately before publishing a
successful operation.

The adapter accounts for allocations before requesting zeroed memory. Its
zero-filled YUV scratch uses the new `decode_yuv_zeroed` entry point, whose
explicit precondition requires a zero-initialized prefix. That entry point
proves the same acceptance, pixels, work charge, and suffix guarantees as
`decode_yuv`. The original entry point still initializes arbitrary scratch.
The adapter establishes the new precondition through its zeroed allocator;
that allocator and the composition across C/FFI remain outside the whole-core
proof. RGB scratch now uses three bytes per pixel where applicable.

The SIMD boundary now has 29 numerical operations and an availability query,
up from eleven numerical operations. Intrinsic bodies are **trusted, not
proved**. Operands and results are fixed arrays passed by value. Parsing,
entropy decisions, image geometry, pointers, lengths, allocation, and work
accounting remain outside that boundary. Optional SSSE3 packing and AVX2 color
conversion have runtime feature guards; there are no global native-CPU flags.
The byte-filter projection and wide scalar arithmetic are proved in the core.
The bilinear average identities follow libwebp's BSD-licensed derivation;
[its notice](../third-party/libwebp/COPYING) is retained.

These remain per-operation abstract work bounds and tracked-allocation limits,
not a process-wide wall-clock deadline or an end-to-end proof of the C adapter.
The [boundary ledger](webp-simd.md) names the assumed numerical operations.

## Validation

The [validation record](evidence/webp-parity/validation.json) pins current source,
toolchain, imported proof metadata, binaries, commands, and test logs. It records
the full-crate proof at resource limit 100 and every negative gate; a compiler
error or solver limit does not count as a rejected semantic mutation.

Runtime checks cover all YUV byte triplets, wide numerical lanes, every RGB row
tail length, buffer suffixes and insufficient budgets, independent libwebp
images, both C suites, C sanitizers, the pinned C oracle's upstream tests, and deterministic mutation
fuzzing. Ordinary i586 builds execute under Pentium III and Core 2 emulation;
the latter also exercises SSE2 without AVX2. The ordinary AArch64 public reader
is compared with C on all 24 WebP reads. Forced-scalar x86 testing is recorded
separately from those execution checks.

The C shim sources are unchanged. The [C-only coverage reuse record](evidence/webp-parity/c-coverage-reuse.json)
compares the production C file, header, local includes and generators with the
revision that measured coverage. ARM C objects are rebuilt from current source.
Previous Rust proof receipts are not relabelled as current evidence.

## Reproduction

Prepare the fixture inventory and pinned C reference with the
[reader benchmark instructions](one-pass-reader.md#reproduction). Rebuild
`scripts/build-compat.sh` in this tree and a separate checkout of the baseline
commit above, each with its own release profile. Compile `benchmarks/reader.c`
once with `cc -std=c11 -O3 -g -DVERIFIED_ADAPTER -Icompat/include`, linking
`-ltiff`; the targeted driver selects either shared library for that same
executable. Stop concurrent compilation and verification during timing.

```sh
python3 benchmarks/webp-parity.py \
  --reader "$reader" --reference "$reference" \
  --before-lib "$before_lib" --after-lib "$after_lib" \
  --cpu 2 --rounds 9 --ms 200 --output target/paired-18.json
python3 benchmarks/full-image-gap.py --all \
  --before "$before" --after "$after" --reference "$reference" \
  --before-defaults "$before_defaults" --after-defaults "$after_defaults" \
  --reference-defaults "$reference_defaults" \
  --cpu 2 --rounds 7 --ms 100 --output target/release-workloads.json.gz
python3 benchmarks/webp-parity-report.py target/release-workloads.json.gz \
  --output target/performance.json --csv target/workloads.csv
```
