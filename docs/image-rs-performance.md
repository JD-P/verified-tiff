# Performance against image-rs 0.25.10

Measured 2026-12-09 on one logical CPU of an AMD EPYC 9V74. Here,
“image-rs” means the Rust `image` crate 0.25.10 with only its TIFF feature
enabled; that release uses `tiff` 0.11.3. It is not a comparison with every
Rust image library.

The original closest-codec baseline said verified-tiff took **1.139×
image-rs time** by geometric mean over 12 mutually supported native-output
workloads. A final paired run placed the exact original and optimized library
snapshots in the same shuffled batches. It measured 1.143× before and
**0.869× after**. Deflate moved from 1.730× to 0.916×. JPEG moved from
2.412× to 1.554× and remains the only slower codec family in this set. An
independent final-only repeat measured 0.845× overall, 0.900× for Deflate and
1.568× for JPEG.

A subsequent exact-SIMD JPEG pass reduces that remaining JPEG family ratio to
**1.290×**. The same 12-workload paired run measures **0.865× image-rs time**
overall. The prior pushed library measured 1.567× for JPEG and 0.871× overall
in those same shuffled batches.

## Exact JPEG SIMD follow-up

Seven shuffled serial rounds of at least 250 ms on logical CPU 4 compared the
final library, the exact prior pushed library and image-rs. Every final output
is byte-identical to the prior library. Smooth JPEG also matches image-rs;
textured JPEG retains the same 82,054 one-unit channel differences.

| Fixture | prior ms | final ms | image-rs ms | final / image-rs | final / prior |
| --- | ---: | ---: | ---: | ---: | ---: |
| Smooth JPEG | 3.061 | 2.588 | 2.010 | 1.288× | 0.845× |
| Textured JPEG | 39.342 | 31.557 | 24.411 | 1.293× | 0.802× |
| **JPEG geometric mean** |  |  |  | **1.290×** | **0.823×** |

The non-DC inverse transform now uses four AVX2 binary64 lanes, with FMA when
available. This is not an approximate transform: admitted integer products
and partial sums remain below 2^52, so binary64 represents every operation
exactly, and the imported contract is the original verified matrix byte for
byte. All-zero upper coefficient rows/columns use the same matrix with zero
terms removed. CPUs without AVX2, and forced-scalar builds, retain the verified
scalar implementation.

Aligned RGB block packing uses an exact SSSE3 planar-to-packed operation with
a scalar fallback. Private JPEG output and scratch use the existing charged
zeroed allocator, avoiding a separate explicit memset over buffers that the
decoder overwrites. Stream endings, restart markers, coefficient bounds, work
budgets, allocation limits and failure-atomic caller publication are unchanged.

[Paired raw samples](evidence/image-rs-performance/jpeg-simd-direct.json) ·
[Validation and proof receipt](evidence/image-rs-performance/jpeg-simd-validation.json)

## Optimized result

The paired comparison used seven shuffled serial rounds of at least 250 ms on
logical CPU 4. It used the exact archived original library, rebuilt the final
library, reused the same pinned image-rs source and API, and checked every
decoded output before timing. The before and after outputs are byte-exact.
Eleven outputs also match image-rs byte for byte. The textured JPEG has the
same 82,054 one-unit channel differences as the baseline.

| Fixture | original ms | optimized ms | image-rs ms | optimized / image-rs |
| --- | ---: | ---: | ---: | ---: |
| Gray, none | 0.057 | 0.060 | 0.072 | 0.837× |
| RGB, none | 0.175 | 0.173 | 0.222 | 0.779× |
| Gray, PackBits | 0.676 | 0.672 | 0.852 | 0.788× |
| Gray, LZW | 1.391 | 1.424 | 2.423 | 0.588× |
| RGB, LZW | 4.581 | 4.808 | 8.507 | 0.565× |
| Gray, Deflate | 0.517 | 0.332 | 0.283 | 1.175× |
| RGB, Deflate | 1.252 | 0.845 | 0.700 | 1.207× |
| Smooth JPEG | 6.308 | 3.135 | 2.063 | 1.520× |
| Textured JPEG | 48.183 | 40.241 | 25.329 | 1.589× |
| Noise, LZW | 5.571 | 5.723 | 8.935 | 0.641× |
| Noise, Deflate | 0.479 | 0.166 | 0.216 | 0.769× |
| Gray16 Deflate Predictor 2 | 4.968 | 2.600 | 4.022 | 0.646× |
| **Geometric mean** |  |  |  | **0.869×** |

| Family | Cases | original / image-rs | optimized / image-rs | optimized / original |
| --- | ---: | ---: | ---: | ---: |
| Uncompressed | 2 | 0.791× | 0.808× | 1.021× |
| PackBits | 1 | 0.793× | 0.788× | 0.994× |
| LZW | 3 | 0.578× | 0.597× | 1.033× |
| Deflate | 4 | 1.730× | 0.916× | 0.530× |
| JPEG | 2 | 2.412× | 1.554× | 0.644× |
| **All** | **12** | **1.143×** | **0.869×** | **0.760×** |

Complete exact-size Deflate segments up to 256 KiB now use their private
output prefix as match history. The decoder computes Adler-32 in bounded
batches and checks the stream ending before publishing any caller bytes. The
adapter still reserves the original conservative work charge and tracked
allocation headroom before reading input.

Aligned RGB JPEGs now capture each MCU into row-packed private scratch during
entropy decoding. Canonical long-code intervals and reused AC lookahead remove
the redundant Huffman work while preserving the bitwise physical-tail path.
The general JPEG layout remains the scalar fallback.

The final textured-JPEG profile places 82.7% of samples in the combined entropy
and IDCT cursor. Long Huffman codes account for only 1.1%, which explains why
the interval optimization alone has little effect on this image. The remaining
JPEG gap is therefore concentrated in the common entropy path and scalar IDCT,
especially image-rs's runtime-selected vector IDCT. Deflate is no longer the
highest-value parity target.

The complete final samples, resolved profiles, proof and runtime checks are in
the [optimized validation receipt](evidence/image-rs-performance/optimized-validation.json).

## Original primary native-buffer comparison

Both readers receive already-loaded input, construct a fresh decoder for each
operation, and decode the complete image into an exact-size output buffer owned
by the caller and reused between operations. The image-rs side calls
`TiffDecoder::new` and `ImageDecoder::read_image` directly. The verified and C
readers use the existing `native` operation. Output bytes are checked before
timing and hashed outside the timed region.

Eleven native outputs are byte-exact between verified-tiff and image-rs. On
textured JPEG, 82,054 of 3,145,728 channel bytes differ, all by exactly one;
the existing bounded JPEG comparison therefore applies.

Seven shuffled serial rounds of at least 200 ms were run on logical CPU 4.
Medians include decoder/handle construction and the complete decode. Each case
has equal weight in geometric means; this is not an application workload mix.

| Fixture | verified-tiff ms | image-rs ms | libtiff ms | verified / image-rs |
| --- | ---: | ---: | ---: | ---: |
| Gray, none | 0.055 | 0.065 | 0.029 | 0.853× |
| RGB, none | 0.154 | 0.191 | 0.077 | 0.805× |
| Gray, PackBits | 0.615 | 0.814 | 1.177 | 0.756× |
| Gray, LZW | 1.251 | 2.466 | 0.903 | 0.507× |
| RGB, LZW | 4.352 | 7.947 | 2.895 | 0.548× |
| Gray, Deflate | 0.492 | 0.276 | 0.421 | 1.780× |
| RGB, Deflate | 1.206 | 0.668 | 1.243 | 1.805× |
| Smooth JPEG | 6.094 | 1.985 | 3.137 | 3.070× |
| Textured JPEG | 47.101 | 24.530 | 23.914 | 1.920× |
| Noise, LZW | 5.448 | 8.974 | 2.340 | 0.607× |
| Noise, Deflate | 0.475 | 0.213 | 0.381 | 2.233× |
| Gray16 Deflate Predictor 2 | 5.153 | 3.979 | 4.463 | 1.295× |
| **Geometric mean** |  |  |  | **1.139×** |

The corresponding image-rs/libtiff ratio is 1.234× and the
verified-tiff/libtiff ratio is 1.406× on this restricted 12-case population.
The complete per-round samples are in the linked evidence receipt.

| Family | Cases | verified / image-rs |
| --- | ---: | ---: |
| Uncompressed | 2 | 0.828× |
| PackBits | 1 | 0.756× |
| LZW | 3 | 0.552× |
| Deflate | 4 | 1.746× |
| JPEG | 2 | 2.428× |

## Where the original direct gap went

Baseline flat 1 ms CPU sampling of the same binaries showed implementation and
code-generation differences, rather than a uniform cost from verification:

| Workload | image-rs self-sample concentrations | verified-tiff self-sample concentrations |
| --- | --- | --- |
| RGB LZW | `weezl` state advance 81.1%; burst derivation 11.6% | `lz_decode_once` 73.6%; unresolved libc 25.9% |
| RGB Deflate | unresolved libc 47.7%; SSE2 Adler-32 22.3%; miniz fast inflate 13.5% | verified inflater pull 62.3%; unresolved libc 31.3% |
| Textured JPEG | zune-jpeg MCU/entropy decode 81.4%; AVX2 IDCT 7.4% | combined entropy/IDCT cursor 84.2%; render 4.3% |
| Gray PackBits | PackBits reader 66.3%; unresolved libc 27.8% | verified-tiff is already faster; no new verified-side hotspot was needed |

The baseline identified two high-value changes:

1. JPEG entropy decoding and a runtime-dispatched vector IDCT with the current
   exact scalar fallback.
2. Larger Deflate match/copy and checksum batches, amortizing loop/call overhead
   around the current SSE2 `adler16`, while retaining exact stream ending,
   checksum, work, and output-frame contracts.

The final implementation addresses the Deflate item and the JPEG entropy and
output-layout portions of the first item. A runtime-dispatched vector IDCT and
further work in the common JPEG entropy path remain.

The work and allocation quotas do not appear as material flat-profile symbols.
Adler-32 itself is not verification-only overhead: image-rs also computes it,
and its SIMD implementation accounts for 22.3% of its own sampled RGB Deflate
time. Likewise, the JPEG gap is in entropy/IDCT implementation; it is not a
TIFF integrity or DoS check. The fact that the verified implementation wins all
three LZW cases and PackBits is direct evidence against a blanket “verification
tax” explanation.

## High-level public RGBA comparison

A second comparison asks both public APIs for a full RGBA8 image. Across
the 14 fixtures image-rs accepts, verified-tiff takes **0.231× image-rs time**
(about 4.33× the throughput). The verified/libtiff ratio is 1.048× and the
image-rs/libtiff ratio is 4.539×.

This is a useful API-level result, but not an isolated codec comparison. The
image-rs operation calls `load_from_memory_with_format`, allocates an owned
`DynamicImage`, and then calls `into_rgba8`; the verified C adapter writes into
a reused caller buffer. Profiles make the distinction concrete:

- On uncompressed grayscale, 67.4% of image-rs samples are in its generic color
  cast and 30.0% in `roundf`.
- On Group 4 fax, color cast and rounding consume 70.3%, bit expansion 14.1%,
  and fax decoding only about 12.7%.
- On the 24.3-megapixel single-strip LZW original, color cast, rounding, and bit
  expansion consume 83.9%; `weezl` LZW decoding is only 1.7%.

Twelve RGBA outputs are byte-exact. Textured JPEG and CMYK Deflate differ by at
most one channel value, matching the already documented bounded presentation
differences. An auxiliary high-level native `DynamicImage::into_bytes` run over
nine cases gives verified/image-rs = 0.525×, but it similarly includes owned
output allocation on the image-rs side.

## Support overlap

Of the 46 unique main fixtures surveyed, image-rs decodes 21 and rejects 25.
The rejected classes are three Zstandard cases, three float/complex Predictor 3
sample formats, two fax modes (RLE and Group 3), eight WebP cases, seven LERC
cases, CIELab, and the legacy LSB/late-change LZW original. Group 4 fax is
accepted. A deliberate rejection is not a conformance failure; it simply cannot
participate in a performance comparison. This narrower overlap is why no result
here is presented as an aggregate over verified-tiff's full feature survey.

The standalone harness and pinned lock file are in
[`benchmarks/image-rs`](../benchmarks/image-rs/README.md). Raw timing receipts,
resolved profiles, binary hashes, output checks, and the support inventory are
recorded in the [baseline evidence summary](evidence/image-rs-performance/summary.json).
The paired final run and final profiles are in the
[optimized evidence](evidence/image-rs-performance/optimized-direct.json).
