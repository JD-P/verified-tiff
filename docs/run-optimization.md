# Run and entropy optimizations

This change is independently written from the locally reviewed performance
summary. It does not import, fetch or execute the contributor's pull request.
The original input, pixel, numerical and acceptance models remain the reference.
The pinned compiler, solver, standard library and two reviewed trusted boundaries
are unchanged.

The current ARM whole-crate proof passed 1,969 obligations with zero errors.
The [complete benchmark](evidence/run-optimization/performance-report.md) records
a 1.687× geometric-mean speedup over the freshly built local baseline across
95 main decode workloads, 1.736× across all 106 decode workloads, and 1.713×
across all 116 workloads. Main decode operations still take 3.053× libtiff's
time on this host. All before/after bytes match, including JPEG; 114 outputs
match libtiff exactly and two JPEG outputs differ by at most one channel value.
There are no slowdowns above 10% or median peak-RSS increases above 0.5 MiB.
Smaller slowdowns remain visible in the full report. All 173 negative proof
checks passed, with no compiler-error or solver-limit substitutes. The
[final evidence receipt](evidence/run-optimization/summary.json) records current
source hashes, checkpoint reuse, raw logs and both unchanged trusted boundaries.

Runtime validation passed 82 workspace Rust tests, 98 core Python methods,
70 ordinary C methods, 70 Clang ASan/UBSan C methods, all 31 original corpus
images and 20,000 deterministic mutations. The C suites also ran their 2,000
mutations and shim-hardening assertions. The independently built libtiff passed
its own 108 tests. Historical C function/line/branch coverage is explicitly
reused by matching all 24 C/header/include source files; it is not a fresh
coverage run. The sanitizer and optional-Pillow limitations below still apply.

## Execution changes and contracts

| Area | Execution change | Required correspondence |
| --- | --- | --- |
| VP8L | Ordered symbols, alphabet-bounded construction, 16-bit lookahead and 256 short-code entries per table | Original `ranked`, tree completeness, single-leaf zero-bit behavior, canonical symbol and cursor models |
| Deflate | Bulk stored/nonoverlapping match copies, nonwrapping ring appends, exit-free scalar runs and batched charging | Original byte transitions, Adler recurrence, ring history, ending/checksum checks, exact fuel and two streaming work units per transition |
| Native LZW | Recorded positions of prior dictionary phrases, validating decode and length-only discard validation | Original byte-string dictionary, early/late widths, Clear/EOI, legacy freeze, exact expansion, documented sub-byte ending and protected suffix |
| Native PackBits | One packet copy/fill rather than one cursor transition per byte | Row-contained packets, no-ops, exact expansion, literal-source advancement and destination frame |
| JPEG | Reusable short-code tables, buffered amplitudes, shared per-pixel sample loads and optional sample capture during inspection | Original byte stuffing, restart/end policy, coefficient model, integer IDCT/color values, pixels, work and scratch frames |
| Strip placement | Contiguous fax/JPEG strip copies; tiled fallback retained | Original segment/local geometry including the short final strip and photometric polarity |
| Sample transport | Fixed-width loads/stores, row/channel counters, conditional modular reduction and sample-wise Predictor 3 unshuffle | Exact words, separate row/channel resets, all supported widths, significance planes, endian policy and suffixes |
| RGBA adapter | Exact row slices, constant-width packed expansion, shared crop spans and direct CMYK/Lab runs | Existing gray/RGB/alpha rounding, mirrored placement and caller publication policy |

`native::decode` selects recorded-position LZW when `needed <= u32::MAX` and
retains the prior cursor path above that bound. New dictionary entries record
the previous phrase's start; the newly decoded first byte completes that entry.
Malformed input may modify the private prefix below `needed`. The suffix is
protected on every return. Copies are exact-length and disjoint. The suggested
speculative eight-byte copy-ahead was deliberately not adopted: this version
keeps the stronger interior frame as well as the suffix frame.

The streaming adapter may stage/cache LZW when both encoded and decoded sizes
are at most 1 MiB and input, output and tracked allocation limits admit the
buffers. It retains the conservative validation-plus-replay reservation and
charges a new partial cache entry only once. Complete requests decode into
private storage; partial requests are exposed only after complete validation.
Larger and tightly bounded requests retain streaming. Allocation admission is
ordinary adapter code; this is not an end-to-end C proof.

Deflate bulk copies require length at least 32, sufficient visible output and
fuel, and nonwrapping source/destination ring spans. Matches also require
`length <= distance`. Overlap and ring-boundary cases use scalar emission with
the original LZ semantics. Pending Adler chunks still reduce every 256 bytes.
Nonfinal streaming windows retain the 1 KiB lookahead requirement at every
transition, including every byte of stored runs.

JPEG's new `decode_jpeg_into` API can keep samples from a single segment's
validation and render them without repeating entropy decoding. It protects all
caller output on failure, allows partial scratch below `max_output`, and keeps
the original conservative inspection/decode charge. Existing inspection and
decode APIs remain available. Per-scan Huffman setup is skipped below 64 blocks;
zero table entries and insufficient lookahead use the canonical decoder.
See [jpeg.md](jpeg.md) for the sufficient bound and profile.

Bilevel adapter packing sets a bit exactly for an expanded sample equal to
255; other nonzero bytes do not become white. Inversion applies before the
partial final byte's unused bits are cleared. These presentation helpers and
numerical CMYK/Lab conversion remain outside the core proof.

## Memory and platform decisions

Each VP8L table has 16 counts, 16 offsets, 2,328 `u16` symbol IDs and 256 `u16`
short-code entries. Original code lengths are ghost state. Header code lengths
remain bounded temporary input data. Native LZW adds 4,096 `u32` phrase positions.
JPEG uses up to three DC/AC short tables per scan. Exact compiled stack placement
and exhaustion are not proved; tracked adapter heap accounting does not include
stack storage or allocator rounding.

No Intel branch-padding flag is added for the PinePhone. No ARM SIMD primitive
or additional trusted operation is introduced. The native verifier's baseline
run found one `vp8_transform::pass4` solver resource-limit failure. Its proof
context is now isolated with `spinoff_prover`; the executable, contracts and
resource limit 100 are preserved. The original and alpha profile witnesses
also use isolated solver contexts, preserving their bytes and postconditions.
The ARM proof repairs make PackBits prefix preservation, RGBA byte extents,
channel-counter wrapping and Predictor 3 quotient/remainder identities explicit.
They do not change runtime arithmetic, accepted input or the reference models.

## Reproduction and evidence

Run the entire crate and every negative gate with `bash scripts/verify.sh`.
`VTIFF_VERUS_THREADS=2` enables two proof workers on the native ARM host;
the default is one. This changes scheduling only, preserving the same crate,
contracts, solver and resource limits. `--trace` prints module progress while
keeping the whole-crate JSON result separate.
The 45 new run/entropy/geometry mutations supplement all 128 prior gates.
Existing float-coordinate, shuffle, RGBA and match-work gates are retargeted
where code moved. Exact LZW copy-prefix and `needed`-suffix mutations replace
the proposed copy-ahead-specific gates, because this implementation does not
write ahead. Rejection must be a semantic proof failure, not a compile error or
a solver timeout.
The ARM rejection harness uses concrete valid inputs for the SIMD color-position,
one-byte-store and two-sample predictor counterexamples when a generic search
exceeds the unchanged solver limit. The identity-copy mutation is restricted to
eight-bit layouts. Original pixel and buffer contracts remain intact. Named Huffman
mutations may fail the premises of explicit equivalence lemmas; those semantic
`requires`/precondition diagnostics are checked separately from compiler errors.
The initial unsuccessful negative-check attempts are retained separately.
Cargo intermediates stay in `target/`; pinned tools and imported Verus
metadata stay in `.tools/`. The native Verus version has no persistent
mid-crate proof-resume option. The orchestration can reuse completed negative
groups only when their source, command and log hashes match. The runtime
evidence driver checkpoints each of the 24 core test-script commands and each
remaining phase, with flushed logs and atomic, flushed receipts. Reboot-
interrupted attempts are retained separately and are never counted as passes.
After repeated host reboots, validation uses one proof worker and runs runtime
tests, proofs and benchmarks sequentially to reduce peak load.
The native negative group also caches individual cases by generated source,
tool inputs, selected function, resource limit and diagnostic/log hashes. The
initial successful cases were migrated only after comparing their complete
generated source trees and prior successful group receipts; the evidence records
that reuse explicitly. Subsequent cases save their actual exit status.

Runtime validation includes the Rust suites, independent CLI/native/C matrices,
large JPEG scans with active short tables, original corpus comparisons, C
sanitizers and 20,000 deterministic core mutations. C sanitizers instrument the
shim and consumers; they do not instrument all Rust code. This is mutation smoke
testing, not a coverage-guided fuzz campaign. No C source changes are intended,
so the existing C-source coverage receipt can be reused only by exact hash match.
Sanitizer builds use `-fno-sanitize-recover=all`: violations terminate immediately.
This also avoids GCC 15's null-format warning from recoverable UBSan
instrumentation in the existing diagnostic forwarding function on this host.
The native musl host supplies these runtimes through Clang 22/compiler-rt;
its C sanitizer run uses `CC=clang`, shared sanitizer runtimes and their compiler
runtime search path. `-ffp-contract=off` preserves the ordinary GCC build's
separate rounding and the independent reference policy. A separate deliberate overflow checks that instrumentation
is active. LeakSanitizer is disabled because its process inspection fails inside
the execution sandbox; ASan and UBSan remain enabled with fatal errors.
Pillow is not installed on this host, so its optional loader smoke test is not
part of these results.

On the PinePhone the CLI suite uses `CARGO_PROFILE_DEV_OPT_LEVEL=3` and
`VTIFF_UPSTREAM_TIMEOUT=30`. The original five-second wall timeout also expired
in the independent C oracle on the 24.3 MP LZW fixture during concurrent proof
work. Pixel hashes, acceptance expectations and decoder quotas are unchanged.
`scripts/test.sh` includes workspace tests, including the
adapter's exact-white packing check and the trusted SIMD lane suite. The
independent libtiff/LERC references disable FP contraction as described in
[arm.md](arm.md); this preserves exact numerical comparison with the existing
separate-rounding implementation.

`benchmarks/run-optimization.py` compares the freshly built frozen local baseline,
current reader and pinned libtiff using the unchanged C consumer. It checks proof
and source hashes, requires every before/after byte to match including JPEG,
uses seven shuffled serial batches on one CPU, and reports regressions and RSS
growth. Each completed workload is checkpointed with an atomic replacement and
filesystem flush. Resume checks source, proof, toolchain, benchmark, binary,
reference configuration and fixture hashes before reusing measurements.
It retains the LERC, old WebP crop, strip-layout and default-chopping
workloads instead of copying the contributor's smaller reporting population.
It records decode-only and all-workload aggregates separately. Timing must run
without concurrent proofs/builds/tests. Historical x86 measurements are not ARM
measurements, and the contributor's reported values are not reused.
The comparison is baseline versus final implementation. No per-commit timing
sequence or Callgrind instruction-count reduction is claimed.
The fixture writer was corrected to send only the real rows of a short final
strip, retaining full tile padding. The first failed fixture-generation attempt
is included in the evidence. Final measurements retain the original WebP
texture tiles, smooth odd-size single strips and 128-row LERC strip cases.

`benchmarks/prepare-run-baseline.py` rebuilds the frozen local snapshot, or
exports the trusted base from the local Git repository for a new destination.
It checks the original full-proof hashes and records explicit historical proof
reuse. The current benchmark checks both trusted-boundary sources, rebuilds the
optimized library and records its inputs before checking outputs and timing.
The 45 new gates checkpoint each completed rejection and support `--resume`
only with matching source, boundary, toolchain, runner and log hashes.
