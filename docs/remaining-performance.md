# Remaining reader performance gaps

The separate [image-rs comparison](image-rs-performance.md) profiles the Rust
`image` 0.25.10 / `tiff` 0.11.3 stack. On 12 mutually supported direct
native-buffer cases, verified-tiff takes 1.139× image-rs time: it is faster on
uncompressed, PackBits, and LZW inputs, while Deflate and JPEG remain slower.
The high-level RGBA result is reported separately because generic color
conversion dominates image-rs there.

## December 2026 follow-up

The current exact-output sweep covers 95 main decode operations. Relative to
the freshly retained baseline, their geometric-mean time fell by **8.6%**
(**1.094× baseline/final**). The resulting aggregate is **0.955× C time**:
the verified reader is about 4.5% faster than libtiff on this equal-weight
population. This does not mean every API path is faster. C has the lower median
on 49 workloads, and 34 are more than 10% slower than C. No main workload is
more than 10% slower than the local baseline.

All 116 complete output preflights match the baseline byte for byte. Of those,
114 match libtiff exactly; the two textured-JPEG outputs retain their existing
bounded channel differences. The run used five shuffled 100 ms rounds on one
AMD EPYC 9V74 CPU, with a fresh handle and memory callbacks for every operation.

| Family | Workloads | Final/C geometric mean |
| --- | ---: | ---: |
| JPEG | 4 | 1.857× |
| LZW | 15 | 1.187× |
| Float/complex predictors | 6 | 1.028× |
| Deflate | 15 | 1.024× |
| Zstandard | 8 | 1.018× |
| WebP | 24 | 0.910× |
| Fax | 8 | 0.879× |
| LERC | 5 | 0.869× |
| Other | 10 | 0.545× |

Families are disjoint in this table: float/complex predictor cases take
precedence over their storage codec. The largest remaining absolute gaps are:

| Workload / operation | Final ms | C ms | Excess ms | Final/C |
| --- | ---: | ---: | ---: | ---: |
| JPEG texture / native | 46.996 | 24.336 | 22.660 | 1.931× |
| JPEG texture / RGBA | 43.621 | 24.859 | 18.762 | 1.755× |
| VP8 texture / native | 51.832 | 39.700 | 12.132 | 1.306× |
| Complex64 LZW / scan | 20.584 | 9.833 | 10.751 | 2.093× |
| VP8 texture / RGBA | 53.407 | 42.877 | 10.529 | 1.246× |
| Large-strip LZW / crop | 18.185 | 9.808 | 8.377 | 1.854× |

Fresh flat instruction samples from the exact final binaries locate these
residuals as follows. Shares are percentages of each implementation's sampled
CPU time, not percentages of the gap to C.

| Workload | Final hotspot | Share | C hotspot |
| --- | --- | ---: | --- |
| JPEG texture / native | `jpeg_scan::Cursor::next_samples` (combined entropy and IDCT after fusion) | 82.1% | `decode_mcu` 61.8%; `jpeg_idct_islow` 32.9% |
| VP8 texture / native | `vp8_image::decode_step` | 80.5% | coefficient/value decode 70.9% |
| Complex64 LZW / scan | `DirectLzw::advance` | 72.4% | `LZWDecode` 97.9% |
| Large-strip LZW / crop | `DirectLzw::advance` | 78.6% | `LZWDecode` 75.7% |
| CMYK Deflate / RGBA | `adapter_color::cmyk` plus generic RGBA placement | 77.8% | CMYK tile conversion 61.1%; zlib 38.2% |

The follow-up already removes the JPEG coefficient-array handoff, complete-LZW
replay, Predictor 3 scratch image, repeated Zstandard scratch allocation and
large-image Lab nonlinear arithmetic. The remaining gaps are therefore
algorithm/code-generation gaps in the loops above, plus small fixed handle/API
costs on sub-millisecond uncompressed reads. The profiles do not identify work
limits, allocation checks, checksum validation or strict endings as material
hotspots, so they do not support a security argument that these residuals are
necessary costs of verification.

[Proof, benchmark and validation receipt](evidence/performance-followup/summary.json)

## Before the December follow-up

After the [LERC/fax pass](lerc-fax-parity.md), the geometric mean across the
**95 main decode workloads is 1.000× C time**, down from **1.255×** in the
freshly rebuilt baseline. The 15 targets average **0.879× C** in this full run;
the remaining 80 average **1.025× C**. These are equal-weight workload ratios,
not a claim that every operation or application runs at C speed.

C has the lower median on **55 workloads**, and **40 exceed C time by
more than 10%**. Three apparent before/after regressions above 10% were checked
in twelve balanced adjacent pairs; their changes were +2.1% (gray LZW scan),
−0.8% (gray native) and −1.4% (RGB native). Complete outputs of all 116 cases,
including JPEG, match the rebuilt baseline byte for byte.

## Pre-follow-up measurements

These are the frozen seven-round medians in milliseconds, including a fresh
handle and the complete public operation. The reference is libtiff 4.7.1 with
scalar JPEG and enabled WebP SIMD, as in the preceding comparisons.

| Workload | Operation | Ours ms | C ms | Ours/C |
| --- | --- | ---: | ---: | ---: |
| webp-lossy-texture | rgba | 82.715 | 52.712 | 1.569× |
| jpeg-texture | native | 56.506 | 29.058 | 1.945× |
| jpeg-texture | rgba | 57.429 | 31.287 | 1.836× |
| webp-lossy-texture | native | 75.590 | 53.453 | 1.414× |
| complex64-lzw | scan | 26.973 | 13.602 | 1.983× |
| large-strip-lzw | crop | 26.051 | 13.403 | 1.944× |
| float32-deflate-p3 | native | 19.570 | 9.253 | 2.115× |

Textured JPEG and VP8 still have the largest absolute full-image gaps.
Earlier profiles suggest entropy/coefficient decoding, streaming LZW phrase
handling, and predictor accumulation/unshuffle as useful next targets. Those
profiles describe the preceding implementation and are preserved below; they
are not fresh CPU profiles of this release. The gaps do not establish a
necessary cost of verification or of the retained security invariants.

| Family | Workloads | Ours/C geometric mean |
| --- | ---: | ---: |
| JPEG | 4 | 2.093× |
| Zstd | 7 | 1.563× |
| Float/complex predictors | 6 | 1.551× |
| LZW | 15 | 1.309× |
| Deflate | 14 | 1.102× |
| Fax | 8 | 0.892× |
| LERC | 7 | 0.865× |
| WebP | 24 | 0.857× |
| Other | 10 | 0.430× |

Bringing only the slower JPEG cases to C time would move the aggregate to
**0.970×**; doing that for LZW would move it to **0.945×**. These calculations
hold all other measurements fixed and retain cases already faster than C.

[All 95 ranked workloads](evidence/lerc-fax-parity/ranked.csv) ·
[Calculated family summary](evidence/lerc-fax-parity/remaining-summary.json) ·
[All 116 measurements](evidence/lerc-fax-parity/workloads.csv) ·
[Raw samples and hashes](evidence/lerc-fax-parity/release.json.gz)

## Historical profiles before this pass

Everything below describes the preceding WebP release. In particular, the
LERC/fax timings, percentages and counterfactual are historical; use the
current measurements above for the result of this optimization.

At implementation commit `8335bf458bdb740d08266ae8a2eb901099714341`, the
geometric mean across the **95 main decode workloads is 1.249× C time**.
Verified has the higher median on 64 workloads; 60 exceed C by more than 10%.
The eighteen targeted WebP reads have a separate, longer adjacent-pair check
at **0.755× C time**, with every target at parity or faster. All 24 WebP reads
together, including textured inputs, average **0.872× C time** geometrically.

These are residual gaps against C. They are not all regressions introduced by
the latest optimization. The longer before/after
[regression rechecks](evidence/webp-parity/regressions-recheck.json) reproduce
none of the apparent main-workload slowdowns above 10%.

### Where the remaining time goes

Times below are the frozen seven-round release medians, in milliseconds,
including a fresh handle and the complete public API operation. The CPU shares
come from fresh samples of the same implementation library on 2026-11-30.
Each share is a percentage of that implementation's own sampled CPU time;
it does not directly measure the excess over C.

| Workload / output | Verified ms | C ms | Verified/C | Profiled baseline hotspot |
| --- | ---: | ---: | ---: | --- |
| Original single-strip LZW / native | 7.621 | 1.439 | 5.29× | 92.6% in streaming decode, including inlined dictionary/phrase work |
| LERC uint16 tiles / native | 14.654 | 3.424 | 4.28× | 68.9% in tile/sample reconstruction; 6.9% in packed integer unpacking |
| Original Group 4 fax / RGBA | 19.965 | 7.041 | 2.84× | 39.6% clearing/copying, 27.1% packed-to-RGBA expansion, 7.1% bilevel packing |
| Float32 Deflate Predictor 3 / native | 22.252 | 8.848 | 2.51× | 50.2% native predictor transform, 25.5% inflate, 16.4% clearing |
| Textured JPEG / native | 57.673 | 29.947 | 1.93× | 67.8% coefficient/entropy cursor, 14.2% inverse DCT |
| Textured lossy WebP / native | 77.474 | 50.741 | 1.53× | 81.7% macroblock decode step, including inlined entropy/coefficient work; 2.7% postfilter |
| Noisy Zstd / native | 0.627 | 0.162 | 3.87× | 49.7% clearing, 17.1% copying, 22.1% `brk`; only 0.465 ms absolute excess |

Native output uses encoded-strip or encoded-tile calls; RGBA uses
`TIFFReadRGBAImageOriented`. The
[complete ranking](evidence/remaining-performance/ranked.csv) includes all 95
workloads, including scanlines and crops. The largest absolute gaps are the
native and RGBA textured JPEG/WebP reads, each adding about 25–28 ms.
Large-strip LZW crop also adds 12.735 ms (27.851 versus 15.117 ms).

The profiles identify these implementation opportunities:

* **LERC:** specialize the reconstruction loop by sample type and micro-block
  mode, rather than repeatedly dispatching generic numeric/storage operations.
  The current packed path scales, adds, clamps and converts individual values
  through [the generic reconstruction model](../src/lerc_block.rs).
  C's corresponding hot code is typed `ReadTile<unsigned short>` and
  `BitUnStuff`. Arithmetic must retain separately rounded multiplication and
  addition, exact narrowing and exceptional-value fallbacks.
* **Fax:** reduce intermediate representations and memory passes. The reader
  captures byte-per-pixel bilevel output, packs native bilevel bytes, then
  expands packed bytes for RGBA. Clearing/copying alone accounts for about 40%
  on this input. The changing-element reference-row representation is already
  present; reference lookup is only 0.3% here.
* **JPEG:** optimize bounded entropy/coefficient batches and retain decoder
  state across blocks. This is the dominant textured-image stage, ahead of
  inverse DCT. C spends 68.3% in `decode_mcu` and 25.1% in inverse DCT. The
  pinned JPEG reference has SIMD disabled, so this gap is already against
  scalar C. Smooth JPEG differs: render, entropy and copying dominate; its
  short-batch ratio is also variable, falling from 3.73× to 2.16× in the
  longer recorded recheck.
* **Textured VP8:** reduce serial arithmetic-reader, coefficient and context
  overhead in [the macroblock step](../src/vp8_image.rs). C spends 77.6% in
  `GetCoeffsFast`/`GetLargeValue`. The filter is now only 2.7% of our samples;
  even eliminating its entire cost would leave most of this gap.
* **LZW:** batch the streaming code/phrase loop while preserving dictionary,
  ending, output-frame and work-accounting rules. Its 92.6% sample share
  includes inlined callees, so the flat profile does not separate dictionary
  traversal, phrase copying and budget checks.
* **Predictors and Zstd:** improve byte accumulation/unshuffle and reuse
  scratch capacity. On noisy Zstd, clearing and heap operations dominate;
  decoding arithmetic is a small share. Removing initialization requires an
  explicit proof or adapter argument that every subsequently read byte is
  initialized, plus the existing allocation and failure guarantees.

These are implementation hotspots, not evidence that the security invariants
require the measured slowdown. Work limits, allocation limits, exact output
and failure-atomic publication remain constraints on the next optimization.
Flat profiles alone cannot establish how close every path can get to C.

### Which work would move the aggregate

Families are disjoint; float/complex predictors take precedence over their
compression codec. Geometric means give each workload equal weight.

| Family | Workloads | Verified/C geometric mean |
| --- | ---: | ---: |
| LERC | 7 | 3.302× |
| Fax | 8 | 2.453× |
| JPEG | 4 | 2.344× |
| Float/complex predictors | 6 | 1.641× |
| Zstd | 7 | 1.509× |
| Deflate | 14 | 1.402× |
| LZW | 15 | 1.286× |
| WebP | 24 | 0.872× |
| Other | 10 | 0.409× |

Bringing the fifteen LERC/fax workloads to parity would change the overall
ratio from **1.249× to 1.060×**. Adding JPEG parity would make it **1.023×**.
These calculations replace only slower cases with C time and retain cases
already faster than C. They are equal-weight benchmark counterfactuals, not
predictions of an application's latency. LERC/fax are the next targets for the
aggregate; textured JPEG/WebP offer the largest absolute full-image savings.
[Calculated summary](evidence/remaining-performance/summary.json)

### Evidence and limits

The timings are taken unchanged from
[the full release run](evidence/webp-parity/release.json.gz): seven shuffled
100 ms rounds on CPU 2 of an Intel Xeon Platinum 8370C. The C reference is
libtiff 4.7.1; libjpeg-turbo is scalar and libwebp uses available x86 SIMD.
The benchmark uses the previously documented raised resource limits. The
default library limits and decoder source are unchanged by this report.

Fresh profiles cover eight workloads on both implementations using
[the flat CPU sampler](../benchmarks/profile.py), a requested 1 ms SIGPROF
interval and a 2500 ms batch argument. They include startup, preflight,
warmup, the timed batch and teardown, and do not contain a call graph. Compiler
inlining can combine several operations under one symbol. Diagnostic timings
under sampling are retained but are not used in the timing tables or ratios.
Each diagnostic output hash matches its implementation's recorded release
hash, including the distinct expected JPEG outputs.

The sampled verified shared library and C reference hashes match the release
artifacts. The verified driver is the retained common C benchmark client;
its hash is recorded separately in each profile. glibc IFUNC clearing/copy
samples are resolved against this host's selected entry points and ELF unwind
extents. `memcpy` and `memmove` share an implementation and cannot be separated.

[Fresh flat profiles](evidence/remaining-performance/profiles.json.gz) ·
[Memory attribution](evidence/remaining-performance/memory-symbols.json) ·
[Raw instruction samples](evidence/remaining-performance/raw-pcs.json.gz) ·
[Capture driver](evidence/remaining-performance/profile-current.py) ·
[Memory resolver](evidence/remaining-performance/resolve-memory.py) ·
[Ranking calculation](evidence/remaining-performance/rank.py)

This follow-up changes documentation and profiling evidence only. It reuses
the implementation's [existing validation and proof receipts](webp-parity.md),
rather than presenting them as fresh decoder validation runs.
