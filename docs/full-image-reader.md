# Full-image performance of the public reader

The ordinary x86-64 release removed **61.6% of the C-to-verified time gap** for one full textured WebP render, one full bilevel LZW render and one full textured JPEG native decode. Median total time per round fell from **291.0 ms to 171.0 ms**. The pinned C reference took **96.7 ms**. The middle half of 15 paired rounds recovered **59.4–64.6%**. Each engine used its normal public API. [Paired samples and output hashes](evidence/full-image-reader-x86/full-images.json.gz)

| Fresh-handle operation | Previous verified, ms | New verified, ms | C libtiff 4.7.1, ms |
| --- | ---: | ---: | ---: |
| `TIFFReadRGBAImageOriented`, 1024 × 1024 textured lossy WebP | 133.70 | 101.42 | 53.01 |
| `TIFFReadRGBAImageOriented`, 7795 × 3122 single-strip bilevel LZW | 82.84 | 13.08 | 14.28 |
| `TIFFReadEncodedStrip`, all strips of a 1024 × 1024 textured JPEG | 67.64 | 56.52 | 29.15 |
| `TIFFRGBAImageGet`, centered 128 × 128 crop of a 4096 × 4096 gray8 LZW strip | 60.15 | 37.66 | 12.76 |

The crop is a separate measurement. File-backed peak process memory for the full bilevel read fell from 187.5 MiB to 97.6 MiB, including the caller’s output. For the crop, peak memory rose from 2.4 MiB to 23.2 MiB as the faster decoder retained a 16 MiB plane and 5.29 MiB of compressed data during the call. Each memory median uses three separate processes. [Timing batches](evidence/full-image-reader-x86/full-images.json.gz) · [Peak memory observations](evidence/full-image-reader-x86/rss.json)

The table gives per-operation medians. To compute the headline result, sum the three full-image times for each engine inside each round, then take the median of `(previous − new) / (previous − C)`. Each batch ran for at least 200 ms on CPU 2 of an Intel Xeon Platinum 8370C. Runs on CPU 0 had much wider elapsed-time variation, including after the verification jobs paused. CPU 2 gave tighter paired timings. Both sets are retained. [CPU 2 samples](evidence/full-image-reader-x86/full-images.json.gz) · [CPU 0 repeat](evidence/full-image-reader-x86/full-images-cpu0.json.gz)

## What changed in the reader

**Single-strip grayscale LZW.** `TIFFReadRGBAImageOriented`, its `TIFFReadRGBAImage` wrapper, and `TIFFRGBAImageGet` can decode a complete strip into private packed samples, validate its ending, then expand the requested rows directly into the caller’s raster. The bilevel lookup emits eight ABGR words per full byte and handles up to seven final pixels. The gray8 path writes one word per sample. Both row kernels have verified per-pixel initialization and polarity contracts. The original bilevel image has a 2.90 MiB packed plane and a 92.83 MiB destination. Its decode no longer needs a second 92.83 MiB raster. [Public reader](../compat/src/gray.rs) · [Verified row kernels](../src/gray_rows.rs)

The path accepts one contiguous unsigned grayscale LZW strip, with one sample, Predictor 1 and FillOrder 1. It supports rows up to 65,536 requested pixels, both grayscale polarities, vertical reversal, byte-aligned bilevel crops and arbitrary gray8 columns. A decoded plane above 64 KiB qualifies if the encoded and packed buffers together fit 64 MiB and the handle’s live allocation limits. Checked output extents and the configured output byte limit apply independently. Padded requests, horizontal reversals, unaligned output and handles with retained native state use the existing renderer. Tight allocations select streaming before a payload read. A failed callback or invalid LZW ending returns an error before the first destination store. [Adapter](../compat/src/gray.rs) · [LZW acceptance and output contract](../src/native.rs)

The new path retains both segment work reservations. Each costs `8 × compressed bytes + 3 × packed bytes + 64`. It also reserves one unit per output pixel and 2,048 units when it builds a bilevel table. If only the presentation reservation would exceed the budget, the existing bounded renderer remains available under its original work and output limits. Scratch allocations use the handle ledger. Budgets apply to individual read operations. Caller buffer ownership, callback behavior and the FFI orchestration are part of the adapter’s trust boundary. [Resource accounting](../compat/src/storage.rs) · [Proof boundary](adapter-proofs.md)

**Textured WebP.** The VP8 probability-tree walk now inlines at the coefficient and mode call sites. Those callers supply fixed trees, which lets the ordinary release compiler specialize the walk there. The arithmetic reader enforces partition bounds and the walk retains its 32-decision limit and acceptance proof. The x86-64 measurement uses the ordinary release flags. [Tree walk](../src/vp8_tree.rs) · [Coefficient caller](../src/vp8_coeff.rs) · [Mode callers](../src/vp8_modes.rs)

**Textured JPEG.** A Huffman table hit already reads eight bits of lookahead. Previously a second entropy read advanced by the actual code length. The new cursor computation reuses the checked lookahead. For a code contained in the current byte it adjusts that byte’s remaining bits. For a code crossing into the next byte it reuses the checked physical position, including JPEG’s stuffed zero after an entropy byte of 0xff. Verus proves that the resulting cursor is exactly the one obtained by reading the code length through the original bit model. Long codes and lookups near a marker retain their fallback. [Huffman lookup](../src/jpeg_huffman.rs) · [Cursor proof](../src/jpeg_bits.rs)

## Broader performance and validation

Across 95 main native, scanline, RGBA and crop workloads, the geometric mean of verified time divided by C time fell from **1.950× to 1.852×**, a 5.0% reduction in verified time. Twelve of the 95 new medians were at or below C. The full 116-workload sweep includes metadata, first-row, layout and strip-chopping comparisons. In seven independently shuffled rounds of at least 100 ms on CPU 2, the same three-image mix recovered 59.5% of its gap. All 116 complete outputs matched the previous verified release byte for byte. Against C, 114 matched exactly and the two textured JPEG outputs differed by at most one channel level. [All timings and SHA-256 comparisons](evidence/full-image-reader-x86/release-workloads.json.gz) · [Reference pixel differences](evidence/one-pass-x86/results.json.gz)

Two main workloads exceeded a 10% regression in the sweep. Every such case received 17 additional before/after pairs with at least 180 ms per engine. For fax4 RGBA the median paired change was 2.8% faster, with the middle half ranging from 5.2% faster to 2.4% slower. For tiled UInt16 LERC native decode it was 1.0% slower, with the middle half ranging from 0.8% faster to 2.9% slower. [Paired follow-up samples](evidence/full-image-reader-x86/rechecks.json.gz)

Verus checked the entire current decoder with **2,025 verified obligations and zero errors**. All 183 negative checks rejected their deliberate defects. The four new checks cover a reversed bilevel tail, inverted table polarity, omitted gray8 alpha and advancement past a short JPEG prefix. The runtime suites passed 87 Rust tests, 98 Python core tests, and 74 Python C integration tests in each of the ordinary and sanitized builds. The run also covered all 31 original corpus images, 20,000 deterministic fuzz iterations, forced-scalar WebP and 12 Pillow comparisons. The pinned upstream C reference passed its own 108 tests. GCC coverage exercised all 198 public symbols, 243 emitted C functions, 1,363 lines and 1,465 branches. [Whole-crate proof](evidence/full-image-reader-x86/verification-summary.json) · [Proof gate](evidence/full-image-reader-x86/proof-gate.log.gz) · [Runtime receipts](evidence/full-image-reader-x86/runtime.log.gz)

## Reproducing the comparison

The benchmark uses the same public C consumer for the old and new readers and the pinned libtiff 4.7.1 reference. Each invocation opens a fresh memory-backed handle, performs the selected API calls, and closes it. Input loading, initial caller output allocation and hashing are outside the timer. The release fixture inventory provides input hashes and independent per-library output hashes. JPEG output comparison against the previous verified release is exact. The reference’s libjpeg-turbo was built without SIMD and its libwebp uses SIMD. [Public C consumer](../benchmarks/reader.c) · [Reference configuration and fixtures](evidence/one-pass-x86/results.json.gz)

Prepare the release fixtures and reference clients with the [reader benchmark build instructions](one-pass-reader.md#reproduction). Build `scripts/build-compat.sh` in the current tree and in a separate checkout of `2a2dbc3730fe6b9baaf72869c33961f98553c34b`. Compile `benchmarks/reader.c` with `cc -std=c11 -O3 -g -DVERIFIED_ADAPTER -Icompat/include` for each, linking `-ltiff` with its own library directory and rpath. For the default-strip-chopping variants, use the same derived consumer as the release suite. With those clients in place, run the paired measurements from the repository root. [Benchmark driver](../benchmarks/full-image-gap.py) · [Release client builds](../benchmarks/run-optimization.py)

```sh
python3 benchmarks/full-image-gap.py \
  --before "$before" --after "$after" --reference "$reference" \
  --cpu 2 --rounds 15 --ms 200 --output target/full-images.json.gz
python3 benchmarks/full-image-gap.py --all \
  --before "$before" --after "$after" --reference "$reference" \
  --before-defaults "$before_defaults" --after-defaults "$after_defaults" \
  --reference-defaults "$reference_defaults" \
  --cpu 2 --rounds 7 --ms 100 --output target/release-workloads.json.gz
```
