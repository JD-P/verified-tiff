# Verified reader performance on x86-64

The next performance comparison used the final revision from this report as its baseline. [One-pass reader measurements](one-pass-reader.md)

On an Intel Xeon Platinum 8370C, the verified reader took **2.16× the time of C libtiff 4.7.1** across the project's 95 main decode workloads. The starting revision took 2.54× C time on the same workloads. The geometric mean speedup over that revision was 1.18×. The verified reader matched or beat C on 11 of 95 workloads. [Measurements for all 116 workloads](evidence/reader-performance-x86/measurements.md)

| Workload set | Count | Baseline time ÷ C time | Final time ÷ C time | Matched or beat C |
| --- | ---: | ---: | ---: | ---: |
| Main decode operations | 95 | 2.54× | 2.16× | 11 |
| All decode operations | 106 | 2.60× | 2.17× | 11 |
| All workloads | 116 | 2.29× | 1.93× | 17 |

| Workload | Baseline ms | Final ms | C ms | Speedup over baseline |
| --- | ---: | ---: | ---: | ---: |
| Gray8 PackBits, native | 2.025 | 1.137 | 3.085 | 1.78× |
| RGB8 LZW, native | 7.733 | 5.787 | 3.907 | 1.34× |
| RGB8 Deflate, native | 3.843 | 2.561 | 1.741 | 1.50× |
| Gray16 Deflate with Predictor 2, scanlines | 10.419 | 9.695 | 5.400 | 1.07× |
| RGB8 Zstandard, native | 1.947 | 0.464 | 0.321 | 4.19× |
| Uncompressed RGB to RGBA | 2.381 | 1.547 | 1.033 | 1.54× |
| Smooth JPEG, native | 14.491 | 11.334 | 3.915 | 1.28× |
| Lossy WebP, native | 46.952 | 46.050 | 8.330 | 1.02× |
| Tiled Float32 LERC, native | 13.999 | 13.690 | 3.189 | 1.02× |

The main decode aggregate includes native strips and tiles, scanlines, RGBA reads and crops. Each workload has equal weight in the geometric means. The full report also includes directory and first-row operations, strip-height variations and default strip chopping. A first-row request on the 16-megapixel single-strip Deflate image took 9.77 ms with the verified reader and 0.040 ms with C. The verified reader validates the entire compressed segment, including its checksum, before committing the first row. C can return after decoding the requested prefix. Changing only the last checksum byte can turn a valid first-row read into a failure for the verified reader.

The only slowdown over 10% in the suite was the textured lossless WebP crop, from 3.91 to 4.92 ms. A separate run of 15 shuffled batches of at least 250 ms measured 2.57 ms before and 2.53 ms after. All median peak RSS increases were below 0.5 MiB. [Repeat samples](evidence/reader-performance-x86/webp-crop-repeat.json.gz)

## Implementation

- Native PackBits validates and expands packets in one pass. Native LZW stores one output position per dictionary entry and derives each phrase length from adjacent positions. The frozen legacy table keeps its final endpoint.
- Deflate and VP8L share a stable counting sort for the canonical symbol order. An eight-bit lookahead serves short codes. Deflate folds Adler-32 four bytes at a time and reduces at the original boundary.
- Zstandard reads bounded bit fields from a word. A match copies the available history and doubles the copied prefix as needed. Distance-one matches use a fill.
- JPEG DC-only blocks use the constant result of the existing integer IDCT. VP8L dispatches common predictors once per row span. Opaque grayscale and RGB rows convert groups of sixteen pixels, and native-order RGBA8 can copy its bytes directly.
- The C adapter borrows validated strile bytes for final output, reuses private buffers for uncompressed scans, and transfers ownership of decoded RGBA WebP storage. Complete uncompressed RGBA reads may group rows into a private buffer up to 256 KiB when the allocation limits permit. Grouped reads charge the original per-row work.

## Measurement and validation

The same C client opened a fresh handle for each operation on one pinned CPU. Each implementation ran in shuffled order for seven batches of at least 100 ms per workload. Timing used memory-backed callbacks. Input loading, caller output allocation and hashing occurred outside the timed interval. Three separate file-backed runs measured peak RSS. The C reference used zlib with libdeflate disabled and the project's pinned JPEG build with SIMD disabled.

All 116 outputs matched the starting revision byte for byte. 114 matched C exactly. The maximum channel difference on the two JPEG outputs was 1. Verus checked 1,976 obligations for the whole crate at solver limit 100. All 173 negative proof checks passed. The ordinary and sanitized C suites exercised callback failure after a partial read and retry on the same handle. The decoder passed the 31-image corpus and 20,000 deterministic fuzz iterations. Pillow 13.0.0 loaded the compatibility library and matched its reference pixels on all 12 strip and tile cases. The pinned C reference passed its own 108 tests. [Verification receipt](evidence/reader-performance-x86/verification-summary.json) · [Runtime results](evidence/reader-performance-x86/summary.json) · [Raw benchmark samples](evidence/reader-performance-x86/results.json.gz)

The LZW tail test deliberately changes the decoder to reject a valid sub-byte ending. Verus rejects that change at the acceptance postcondition. This gate requests one diagnostic because searching for additional errors in the same deliberately broken loop exhausted its solver budget. [Initial mutation log](evidence/reader-performance-x86/initial-tail-mutation.log.gz) · [Final mutation log](evidence/reader-performance-x86/tail-mutation.log.gz)

## Reproduction

From the repository root, bootstrap the pinned toolchain and export the measured base into a fresh directory. The historical proof is checked against that revision’s source hashes.

```sh
python3 scripts/bootstrap.py
baseline=target/reader-performance-baseline
mkdir -p "$baseline"
git archive e39d580ec0001354d5cabbbce854d09f65995d74 -- Cargo.toml Cargo.lock rust-toolchain.toml toolchain-lock.json src compat fuzz trusted-float trusted-simd scripts | tar -x -C "$baseline"
cp docs/evidence/run-optimization/verification-summary.json "$baseline/"
cp docs/evidence/reader-performance-x86/baseline-proof.json "$baseline/proof-provenance.json"
python3 benchmarks/prepare-run-baseline.py --baseline-root "$baseline"
python3 scripts/verify-parallel.py --jobs 3
python3 scripts/upstream.py
python3 benchmarks/prepare-reader.py
bash scripts/build-compat.sh
bash benchmarks/build-reader.sh
python3 benchmarks/reader-bench.py --generate-only
python3 benchmarks/run-optimization.py --baseline-root "$baseline" --rounds 7 --milliseconds 100
python3 benchmarks/run-optimization-report.py
```
