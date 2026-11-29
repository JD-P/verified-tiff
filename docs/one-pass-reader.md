# Reusing validated TIFF data

These measurements describe the earlier whole-strip validation policy.
[Current partial-read behavior and measurements](incremental-reader.md)


Across 95 main decode workloads on an Intel Xeon Platinum 8370C, the verified reader took **1.96× the time of C libtiff 4.7.1**, down from 2.15× for the previous verified release rebuilt on the same machine. That is a 1.10× geometric-mean speedup. The verified reader matched or beat C on 11 of the 95. All 116 outputs matched the previous release byte for byte. [All workload medians](evidence/one-pass-x86/measurements.md) · [Raw samples](evidence/one-pass-x86/results.json.gz)

| Public C API workload | Previous verified ms | Current verified ms | C libtiff ms | Previous ÷ current |
| --- | ---: | ---: | ---: | ---: |
| Group 3 fax, native | 5.347 | 2.822 | 0.721 | 1.90× |
| Group 4 fax, native | 2.914 | 1.729 | 0.669 | 1.69× |
| Gray16 Deflate with Predictor 2, scanlines | 9.553 | 6.141 | 5.354 | 1.56× |
| Float16 Deflate with Predictor 3, scanlines | 11.804 | 8.376 | 7.282 | 1.41× |
| Float32 LERC, tiled | 13.293 | 9.706 | 3.076 | 1.37× |
| UInt16 LERC, tiled | 16.375 | 13.379 | 3.301 | 1.22× |
| Opaque lossy WebP, native | 34.899 | 32.586 | 4.468 | 1.07× |
| Textured lossless WebP, native | 40.220 | 39.442 | 21.761 | 1.02× |
| Large single-strip LZW, central crop | 86.231 | 60.271 | 13.124 | 1.43× |
| Large single-strip Deflate, central crop | 19.607 | 13.079 | 6.976 | 1.50× |
| Large single-strip Deflate, first row | 11.890 | 11.657 | 0.043 | 1.02× |

Each native, scanline, RGBA and crop workload gets equal weight in the main geometric mean. First-row reads, metadata and layout variants are also reported separately. The 116-workload suite uses seven shuffled batches of at least 100 ms per implementation on one CPU.

## What each read enforces

| Invariant | How the reader enforces it |
| --- | --- |
| Metadata and buffers agree | The core checks dimensions, row and strip sizes, source offsets, and destination extents with bounded arithmetic. A successful decode produces the specified pixels within the requested output, preserving the suffix. |
| A compressed segment has an allowed ending | The decoder checks its codec's expansion and termination rules. Deflate also checks its Adler-32 trailer. A row requested from a large compressed segment stays private until the first validation of that segment finishes. |
| Input controls a bounded amount of decoder work | The C API defaults to one billion abstract work units per read. The changed paths retain the previous conservative charges, including work saved by reusing validated state. The changed core loops prove termination, and the resource contracts bound decoder work in those units. |
| Allocation stays within the handle's configured limits | By default an output or scratch buffer and any individual allocation are capped at 256 MiB. The handle also caps live tracked allocations at 512 MiB. Staged rows, compressed windows, cached output and codec workspaces count toward those limits. |
| Failure preserves the C caller's output | The adapter publishes private staging only after the required checks and transforms succeed. Tests cover bad endings, short budgets and failed callbacks followed by a retry on the same handle. |

Verus discharges the proof obligations before release. Proofs, specifications and ghost state are erased from the executable. The checks that actually read bytes, calculate checksums, debit budgets or manage allocations have a runtime cost. The work bound covers an operation's core decoder work. Repeated calls can each consume a new budget. Callback time, allocator overhead and some structurally bounded adapter loops also sit outside the counter. As with the existing handle cache, a replayed stream relies on a stable underlying file or callback source. [C API limits](c-api.md) · [Verified core and adapter boundary](trusted-boundary.md)

For a fax strip the segment fee is `64 × compressed_bytes + 4 × stored_pixels + 64 × rows + 1`. The reader still charges it once for inspection and once for decode. A fresh streaming read reserves two quotas of `8 × compressed_bytes + 3 × expansion_cap + 64`. Retaining those debits lets callers keep the same budget settings as more of the actual computation is shared.

## Where passes were removed

- **CCITT Group 3 and Group 4.** The same decoder that validates a strip now saves its native run samples into private storage. The proof relates both the samples and their photometric interpretation to the existing pixel model. The C adapter packs those samples directly and pays both of the original work charges. The adapter represents each original strip or tile as one full-width strip for this path.
- **Large PackBits, LZW and Deflate reads.** The validation pass saves the requested rows and checks the rest of the segment in the same pass. RGBA crops group consecutive source rows when up to 1 MiB of staging fits the handle's live allocation budget. The first validation of each affected segment can satisfy a full read or a grouped crop in one pass. An independent forward read can open a replay cursor against the original reservation. Further forward reads resume it, and a backward read triggers fresh validation. A callback test confirms that both a first late-row read and a nine-row crop consume each compressed payload exactly once for all three codecs.
- **Sequential Deflate scanlines.** On the first row of a segment with up to 256 KiB of decoded samples, the reader can keep all the decoded rows when its working buffers fit the memory limits. Later rows then need neither a replay nor another predictor pass. A public C test reads forward and backward after disabling the source callback. The exact original work quota succeeds, and one unit less leaves the caller's buffer intact.
- **Lossless WebP and compressed alpha.** A prepared decode plan borrows the compressed input and the checked transform and group-map data. The adapter uses its group count to size the entropy tables and renders from the same plan. The borrow prevents mutation between preparation and use.
- **LERC and lossy WebP.** Dense LERC blocks with eight- or nine-bit indexes now use byte or adjacent-byte loads, including short final groups. The checksum handles four words per reduction, and the first band reuses its parsed header. The WebP renderer shares chroma interpolation across adjacent pixels. Each kernel is proved against its original scalar result. [LERC decoding](lerc-throughput.md) · [WebP rendering](webp-native.md) · [Fax decoding](fax.md)

## What the remaining gap costs

On the 4096 × 4096 single-strip Deflate image, stock C returned the first row in 0.035 ms. A matched C/zlib control that stopped after that row took 0.035 ms. The same control took 7.748 ms when it checked the full stream length, ending and checksum before publishing the row. The verified reader took 9.338 ms. The extra work in the C control accounts for about 83% of this particular stock-C-to-verified latency gap. Corrupting the last checksum byte preserved the prefix's pixels and made full validation fail. That release required reaching the trailer even for row zero. These times are specific to this fixture and zlib build. The controls use 13 shuffled batches of at least 180 ms. [Control measurements](evidence/one-pass-x86/validation-controls.json.gz)

For a fresh read of row 4,094, the operation must traverse most of the strip anyway. Callback byte counts below cover the compressed payload during the read itself. Timings include opening the handle. The comparison used 11 shuffled batches of at least 150 ms.

| Codec | Compressed bytes | Bytes fetched before | Bytes fetched now | Previous ms | Current ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| DEFLATE | 91,468 | 182,936 | 91,468 | 18.870 | 9.583 |
| LZW | 5,544,799 | 11,089,598 | 5,544,799 | 119.250 | 67.482 |

After the redundant passes were removed, sampled CPU time still concentrated in codec implementations. On opaque lossy WebP, 36% of verified samples landed in the deblocking filter and 13% in the RGBA renderer. The C profile includes SSE4.1 color conversion. On the Float32 LERC image, 54% of verified samples landed in tile decoding and 8% in the checksum. Group 4 fax spent 37% in row decoding, 28% in segment processing and 13% packing output bits. These are flat instruction samples on the named images. [Paired CPU profiles](evidence/one-pass-x86/profiles.json.gz)

## Validation

Verus verified 2,014 whole-crate obligations with zero errors at solver limit 100. All 179 negative proof checks passed. They include removing the second fax or VP8L budget charge, suppressing fax capture, and returning an incorrect LERC field or checksum. The existing audited floating-point and integer SIMD primitives remain the trusted numerical boundary. [Whole-crate verification](evidence/one-pass-x86/verification-summary.json) · [Proof and mutation log](evidence/one-pass-x86/proof-gate.log.gz)

All 116 before/after outputs matched exactly. Against C, 114 were exact and the two existing JPEG outputs differed by at most 1 channel unit. The 87 Rust tests and 98 Python core tests passed. The ordinary and sanitized C integration runs each passed 73 Python tests and the native C checks. The reader also passed 31 corpus images, 20,000 deterministic fuzz iterations, forced-scalar execution and 12 Pillow comparisons. The pinned C reference passed its own 108 tests. [Runtime logs](evidence/one-pass-x86/runtime.log.gz) · [Summary](evidence/one-pass-x86/summary.json)

Five workloads measured more than 10% slower than the previous verified release in the seven-batch suite. All five were faster than the previous release in a follow-up of 15 shuffled batches of at least 180 ms each. [Repeat samples](evidence/one-pass-x86/slowdown-rechecks.json.gz)

| Fixture | Operation | Current ÷ previous, suite | Current ÷ previous, repeat |
| --- | --- | ---: | ---: |
| noise-lzw (main) | native | 1.27× | 0.87× |
| jpeg-texture (main) | native | 1.18× | 0.93× |
| cmyk-deflate (main) | rgba | 1.39× | 0.97× |
| many-strips (main) | open-lazy | 1.17× | 0.99× |
| webp-lossy-odd (main) | rgba | 1.14× | 0.94× |

The release uses its existing portable Cargo settings. In a separate 13-batch CPU-time comparison before the crop grouping change, ThinLTO with one codegen unit made native Group 3 fax 1.45× faster and increased native grayscale PackBits time by 18%. [Compiler comparison](evidence/one-pass-x86/compiler-comparison.json.gz)

A separate nine-batch public scanline comparison on the RGB8 Deflate fixture measured 4.801 ms on the previous release and 2.530 ms with bounded segment caching. The 116-workload suite uses this fixture for native strips, RGBA and crops. [Scanline samples](evidence/one-pass-x86/scanline-comparison.json.gz)

The largest increase in median process peak RSS was 0.47 MiB on float32-deflate-p3 (main, scan). Peak RSS includes caller storage and comes from three separate file-backed runs. [All memory samples](evidence/one-pass-x86/results.json.gz)

## Reproduction

The reference is libtiff 4.7.1 with the pinned test codecs, zlib, libdeflate disabled and JPEG SIMD disabled. The C client opens a fresh handle for each operation. Warm-cache timings use memory callbacks on one CPU and exclude input loading, caller output allocation and hashing. The decoder's own allocation, validation and rendering are timed. The client raises the verified limit to one trillion work units, 1 GiB per buffer and individual allocation, and 2 GiB of tracked live memory for the large fixtures. Separate tests exercise the defaults and tighter limits.

```sh
python3 scripts/bootstrap.py
baseline=target/one-pass/baseline
mkdir -p "$baseline"
git archive aeea735350f0e212c60e36e6baa3dcc8b10c3a57 -- Cargo.toml Cargo.lock rust-toolchain.toml toolchain-lock.json src compat fuzz trusted-float trusted-simd scripts | tar -x -C "$baseline"
cp docs/evidence/reader-performance-x86/verification-summary.json "$baseline/"
cp docs/evidence/one-pass-x86/baseline-proof.json "$baseline/proof-provenance.json"
python3 benchmarks/prepare-run-baseline.py --baseline-root "$baseline"
VTIFF_VERUS_THREADS=2 VTIFF_REJECT_JOBS=2 python3 scripts/verify-parallel.py --jobs 3 --proof-first
python3 scripts/upstream.py
python3 benchmarks/prepare-reader.py
bash scripts/build-compat.sh
bash benchmarks/build-reader.sh
python3 benchmarks/reader-bench.py --generate-only
python3 benchmarks/run-optimization.py --baseline-root "$baseline" --rounds 7 --milliseconds 100
python3 benchmarks/run-optimization-report.py
tar -xzf docs/evidence/one-pass-x86/control-sources.tar.gz -C target/one-pass
bash target/one-pass/build-controls.sh "$baseline"
python3 target/one-pass/recheck.py
python3 target/one-pass/late-row/measure.py
python3 target/one-pass/deflate-control/measure.py
```
