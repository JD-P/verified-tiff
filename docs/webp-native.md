# Native static WebP for TIFF

VP8 transforms and color conversion use the existing SSE2 dispatch and eleven
trusted integer operations. VP8 deblocking checks eight positions along one
edge together on the accelerated path. It computes the edge geometry and
threshold once and skips a batch when both center pairs agree at every
position. For an active edge it loads eight contiguous bytes from each of
eight rows. It transposes vertical edges so each tap occupies eight lanes,
then calculates the VP8 masks, adjustments, shifts and clamps across those
lanes. The x86-64 release emits packed SSE2 instructions for that arithmetic.
The dispatcher selects the original per-position filter on CPUs without SSE2.
Both implementations prove the same ordered result, including where horizontal
and vertical edges intersect. [Batched filter](../src/vp8_filter_lanes.rs) ·
[SSE2 dispatch](webp-simd.md)

The ordinary i586 release also ran under an emulated Pentium III. CPUID and
the production dispatcher both reported SSE2 absent. All 140 VP8 images and
242 VP8L cases matched libwebp. The Linux LP64 public C reader ran on an
emulated AArch64 Cortex-A53 and matched pinned libtiff on all 24 native,
RGBA and cropped comparisons. [Pentium III run](evidence/webp-filter-alpha/pentium3.log)
 · [AArch64 public reads](evidence/webp-filter-alpha/aarch64.json)

Compression 50001 in the C reader supports both lossless VP8L and lossy VP8,
with opaque or alpha-bearing RGB/RGBA output. This replaces the C reader's
single-entropy-group limitation. The original whole-image Rust/CLI profile in
[webp.md](webp.md) retains its existing acceptance theorem and narrower scope.

For VP8L, `native_webp::prepare_lossless` returns the entropy group count and
retains shared borrows of the compressed source and the checked transform and
group-map storage. The C adapter can allocate the exact tables and then call
`LosslessPlan::decode`. The two calls charge the same fees as
`required_groups` followed by standalone `decode`. In VP8 rendering, four
adjacent luma samples share vertical chroma sums. Each output channel still
rounds once at its original position. [Reader performance](one-pass-reader.md)

## Deblocking and transparency performance

The 1024 × 1024 RGBA TIFF used in the original profile has 16 lossy strips,
each 64 rows high. Seven strips encode their transparency with a palette and
nine with VP8L predictor 12. All 16 use the new one-byte path. The filter change
alone brought the full native read from 40.30 to 30.24 ms. Adding the alpha
changes brought it to 24.62 ms. The matched C read took 8.34 ms. The two
changes removed about half the original time difference on this file.

| Full native read | Previous (ms) | Filter only (ms) | Both changes (ms) | C libtiff (ms) |
| --- | ---: | ---: | ---: | ---: |
| Lossy with compressed alpha | 40.30 | 30.24 | 24.62 | 8.34 |
| Opaque | 31.75 | 22.11 | 20.48 | 4.72 |
| Textured | 114.77 | 104.17 | 101.35 | 55.10 |
| Odd dimensions | 3.60 | 2.47 | 2.13 | 0.69 |

These are medians of nine interleaved 400 ms batches on a pinned Xeon Platinum
8370C core. Each operation opened a fresh in-memory TIFF handle and read every
strip through `TIFFReadEncodedStrip`, or every tile through
`TIFFReadEncodedTile` for the textured fixture. The baseline was `4414f67`. The filter-only control used the
same baseline with the new plane, lane, scatter and frame filter sources and
the lane module declaration. All four builds of the Rust reader, including
forced scalar, matched every output byte from libtiff 4.7.1 with libwebp 1.6.0 on
the eight WebP fixtures in native, RGBA and cropped modes. Both post-change
builds use the same deblocking source on the opaque image. Its 1.6 ms
difference shows the variation between those builds on this run. [Samples and
output hashes](evidence/webp-filter-alpha/release.json.gz) ·
[Benchmark harness](../benchmarks/webp-filter-alpha.py)

To reproduce the fixture set, generate the two standard images with
`python3 benchmarks/reader-bench.py --generate-only` and place the six opaque,
textured and odd-sized images from the existing WebP benchmark in the same
input directory. Pass its location with `--inputs`. [Standard fixture
generator](../benchmarks/reader-bench.py) · [Additional WebP fixture
generator](../benchmarks/webp-simd.py)

Separate CPU profiles of the alpha fixture attributed 33.0% of baseline
samples to the VP8 plane filter and 13.5% of current samples to the batched
frame filter. Multiplying those shares by the full-read medians estimates
13.3 ms before and 3.3 ms after. The same calculation gives about 1.0 ms
across libwebp's horizontal and vertical filters. RGBA rendering and chroma
conversion now account for more samples than the filter. [Profiles](evidence/webp-filter-alpha/profiles.json.gz) ·
[Release filter assembly](evidence/webp-filter-alpha/filter-assembly.txt.gz)

## Supported bitstreams

The VP8L engine implements all 14 predictors, signed cross-color prediction,
subtract-green and color-index transforms, all palette packing widths, inverse
transform ordering, entropy meta-images and up to 65,536 Huffman groups. It
retains color caches, canonical Huffman parsing, zero-bit singleton leaves,
previous-nonzero length repeats, plane distances and overlapping copies.

The VP8 engine implements keyframe header and segment parsing, coefficient
probability updates, one/two/four/eight token partitions, 4x4 and 16x16 intra
prediction, segment quantizers, coefficient reconstruction, integer IDCT and
Walsh transforms, and simple/normal loop filters. YUV420 is reconstructed
before centered bilinear chroma upsampling and fixed-point BT.601 RGB
conversion. Integer rounding matches pinned libwebp's default rendering on
the independent generated-image matrix. No optional dithering or color profile
management is applied.

Static RIFF containers accept VP8L, VP8 and VP8X with ancillary metadata.
Raw and VP8L-compressed ALPH, all four alpha filters and preprocessed alpha
levels are supported. Animation/interframes are outside TIFF's independent
image-segment model. RIFF sizes, chunk ranges, duplicate image/alpha chunks,
reserved flags, padding and dimensions are checked. VP8L permits dimensions
1–16,384; VP8 permits 1–16,383 without scaling hints. VP8 partition lengths are
validated rather than recovered from truncation. VP8L consumes its complete
payload except the final byte's unused bits; VP8 permits unused arithmetic
coder padding inside its declared partitions.

Compressed transparency uses a one-byte history for single-group,
cache-free streams with no entropy map and either no transform, a palette,
or a predictor independent of the other channels. Every literal Huffman
symbol and copy distance is still checked. Predictor 11 selects its neighbor
using all four channels. Streams using that predictor, a color cache, or more
complex transforms use the general decoder in the already allocated RGBA
destination before color rendering. Raw transparency stays borrowed until the
VP8 color workspace has been freed. A zero alpha filter takes its usual work
charge and returns immediately. [Direct alpha and budget contracts](../src/native_webp.rs)

TIFF samples must be contiguous 8-bit RGB or RGBA, Predictor/FillOrder 1.
Classic/BigTIFF, either byte order, strips and padded tiles are supported.
The TIFF channel count controls alpha retention; RGB TIFFs with embedded alpha
are an accepted extension tested against libwebp, since libtiff rejects them.
Native reads preserve stored samples; the existing RGBA presentation layer
handles TIFF alpha association and orientation.

## Checked models and adapter boundary

All `webp_*`, `vp8_*`, `native_webp` and `native_vp8` production modules are
inside Verus, without FFI, heap allocation, unchecked indexing or proof escape
hatches. Public contracts cover exact acceptance, model-relative pixels,
checked work and output suffix frames. VP8's explicit model composes framing,
binary arithmetic decisions, coefficient trees, contexts, prediction,
transforms and loop filtering. Its numerical theorem is about the stated
integer operations, not real-cosine conformance. Wide intermediates give
malformed coefficients defined behavior instead of C signed-overflow behavior.
Primitive reference comparisons use the native transform's defined range.

`native_webp::required_groups` decodes bounded auxiliary metadata so callers
can allocate the required table count. `decode` reparses that metadata and
checks caller-supplied storage. Pixels and transform storage are caller-owned;
`scratch_len` returns `3 * width * height + 256` RGBA slots.

`native_vp8::storage` describes padded YUV planes, macroblock-column contexts
and filters. `decode_yuv` proves the composed YUV result; `render_rgba` separately
proves pixel conversion. ALPH header validation and inverse filtering also
have checked acceptance/output contracts. The C adapter assembles a VP8L
header around compressed ALPH, selects channels and merges alpha. That assembly,
TIFF metadata/geometry, ownership/accounting and FFI remain unverified. No
end-to-end C/BigTIFF theorem is claimed. C reads stage output atomically.

Work is charged conservatively before each phase. VP8L preparation is
`64 * encoded_bytes + 3000 * pixels + 4,000,000`; rendering is
`3000 * pixels + 1,000,000 * entropy_groups`. The planning query and decode each
charge preparation. VP8 charges `64 * encoded_bytes + 1,000,000 * macroblocks +
1000 * padded_pixels + 4,000,000`; RGB conversion adds `1000 * actual_pixels`
and alpha unfiltering adds `10 * pixels`. Compressed ALPH also pays VP8L costs.
These are abstract allowances, not instruction counts or performance results.
Configure work/output/allocation limits for large segments using existing
per-open options or environment settings.

## Regression and provenance

The pinned libwebp 1.6.0 encoder/decoders are test-only. The matrices include
192 lossless images, 50 independent hand-built transform/group streams,
140 lossy images checked in both YUV and RGBA, 64 TIFF layouts and 12 alpha,
filter and partition configurations. Hand-built streams cover every predictor,
all 24 transform orders and multiple entropy groups. Primitive comparisons
include 256,000 arithmetic decisions, 10,000 each IDCT/Walsh transforms,
10,000 intra predictors, 100,000 scalar filter kernels and 8,192 batched
filter positions in both orientations. Malformed-input/budget
checks and C mutation tests cover the integration boundary.

New negative gates break group selection, prediction, palette indexing,
cross-color math, binary arithmetic, RGBA output and alpha prediction, and
replace each public decoder with an always-error implementation. Original
whole-image WebP witnesses and all five old WebP negative gates are preserved.

Probability/quantizer constants and integer algorithms were translated from
the pinned upstream source; notices are in `third-party/libwebp`. The tables
can be regenerated with `scripts/vp8-tables.py`. Independent test code links
libwebp; production code does not.

Kernel optimization computes each VP8 filter decision/correction once per edge
window and adds an exact DC-only inverse-transform shortcut. VP8L common
predictors dispatch once per pixel and traverse incremental image coordinates;
power-of-two transform tiles use shifts proved equal to division. Every path
refines the unchanged integer pixel and acceptance models. The test oracle now
checks all 65,536 legal DC coefficients for both IDCT and Walsh transforms,
plus AC impulses and the existing random filter/transform matrix.
