# LERC and fax performance work

This pass targets the seven LERC and eight CCITT public API workloads in the
95-workload reader benchmark. The baseline is `d4395c5d6ddaf8dd97f468592e9ef72ea4e453ee`,
rebuilt on the same host before changing decoder sources. The baseline decoder
is identical to the implementation measured in [the preceding report](remaining-performance.md#historical-profiles-before-this-pass).

The fresh 95-workload geometric mean falls from **1.255× to 1.000× C time**.
The fifteen LERC/fax targets fall from **2.866× to 0.879× C**, a **3.26×**
speedup. All 116 complete outputs, including JPEG, match the rebuilt baseline
byte for byte. All fifteen target outputs also match C exactly.

| Population | Workloads | Before/C | After/C |
| --- | ---: | ---: | ---: |
| Main decode operations | 95 | 1.255× | 1.000× |
| Targeted LERC/fax reads | 15 | 2.866× | 0.879× |
| Other main decode operations | 80 | 1.075× | 1.025× |

These are seven shuffled 100 ms rounds on CPU 2 of an Intel Xeon Platinum
8370C, using warm memory input and fresh handles. Builds, proofs and tests were
paused during timing. The independent C binary matches the preceding release's
reference hash. Three apparent regressions above 10% were rechecked in twelve
balanced before/after pairs; their paired changes were +2.1%, −0.8% and −1.4%.
This aggregate still includes substantial individual [remaining gaps](remaining-performance.md).

The separate nine-round, 200 ms target run gives **0.875× C**. Twelve balanced
adjacent pairs of 300 ms batches give **0.865× C**. Thirteen targets have a
paired median at or below C time. Native Deflate-wrapped LERC remains **2.9%**
behind, and native fax RLE **2.4%** behind. These are measured small residual
gaps, not a proof that every target is faster on every machine.
[Target table](evidence/lerc-fax-parity/targeted.md) ·
[All paired samples](evidence/lerc-fax-parity/adjacent-15.json) ·
[Regression rechecks](evidence/lerc-fax-parity/regressions-recheck.json)

[Complete table](evidence/lerc-fax-parity/workloads.csv) ·
[Raw samples and binary hashes](evidence/lerc-fax-parity/release.json.gz) ·
[Calculated summary](evidence/lerc-fax-parity/performance.json)

## Same invariants, fewer intermediate representations

LERC still checks its bounded header, Fletcher checksum, mask count, packed
integer structure, exact reconstruction, and complete blob ending before the
adapter publishes pixels. Multiplication and addition round separately. The
original software bit models, exceptional-value fallback, accepted numeric
representations and word-decoder acceptance contract remain the specifications.

The decoder reconstructs four samples together, specializes their storage type,
and reuses one 256-word block buffer per blob. Dense single-depth typed blocks
write directly into private packed output. Quantized spans reconstruct and store
four values together; raw, zero and constant blocks use the same bounded staged
row path. Const type/byte-order specialization retains packed stores, and fixed
eight-sample 9-bit unpacking removes a variable inner loop. A ghost word raster relates those
bytes to the original `native_lerc::decoded` result, including byte order and
suffix framing. The optional entry point succeeds only when it refines that
result; other image layouts or exceptional intermediates select the ordinary
word decoder. The fallback retains its complete acceptance theorem.

The optional attempt checks the original work fee before entering its bounded
block loop. Success charges exactly the original fee; failure leaves the budget
intact before the adapter's single fallback attempt. This may repeat bounded
checksum/block work once. It introduces no input-controlled retry loop or new
asymptotic cost. The conservative fee still dominates both attempts. Repeated
API calls remain subject to the caller's per-operation/request accounting policy.

A zero-initialized word entry point has an explicit all-zero precondition. The
adapter establishes it with a tracked zeroed allocation, rather than clearing
that allocation a second time. Other calls retain unconditional initialization.
Optional word/mask and wrapper scratch reuse retains at most 2 MiB in total in
the handle, stays charged in the allocation ledger, and is discarded on incompatible
segment or directory changes. Dense output and fax segment buffers can also reuse
the existing private output allocation. An incompatible extent is released before
reading the next payload, preserving the required allocation peak.
Direct packed output avoids the image-sized 64-bit scratch allocation entirely;
this can permit reads that previously exceeded the scratch allocation limit,
while preserving limits on all actual allocations.

Fax retains the original codeword/run models, duplicate 2D endpoints, zero-pair
normalization, both FillOrders, exact row expansion and strict end-marker policy.
The packed renderer fills black spans directly into independently padded rows.
Its theorem relates every output bit to the original endpoint pixel model and
proves zero padding and unchanged destination suffixes. A small endpoint array
handles ordinary rows; capacity exhaustion retries with the original full-size
endpoint representation. No damaged-row filling or bitmap-only reference is used.

A bounded byte window and an eight-bit leaf/node cache refine the original
bit-by-bit codebook traversal. The cache either produces the same terminating
symbol or resumes at the corresponding trie node. Short physical tails and
LSB inputs retain the scalar reader. A five-bit tail cache covers remaining trie
nodes. One bounded 64-bit window can decode four short terminating runs; if only
the first two qualify, their result is retained rather than decoded again. Eight
consecutive vertical-zero modes copy strictly increasing reference endpoints in
one batch. Duplicates, other modes and physical tails retain the ordinary path.
Every batch refines the corresponding individual steps and fuel deductions. No
lookahead crosses the declared segment.

The short-run lookup extracts its eight-bit prefix directly from that window.
A bit-vector proof relates this single shift to the original thirteen-bit
lookahead followed by a five-bit shift. Keeping the thirteen-bit intermediate
ghost-only removes runtime operations without changing the table or its model.

Native Group 3/4 reads retain both original inspection/decode work charges; RLE
retains its original charge. The small-array attempt and one full-array fallback
have bounded input/output work and preserve the same conservative reservation.
Eligible grayscale RGBA calls validate only touched strips into a private packed plane
before initializing caller pixels. Crops neither validate untouched strips nor
allocate storage for those rows. The existing path handles other layouts,
crops, alignments and tight-memory cases. Callback, checksum/ending, budget and
allocation errors occur before publication.

## Deflate headers and long Huffman codes

Wrapped LERC also benefits from Deflate changes. Long codes use the same
proved canonical-interval lookup as VP8L: four comparisons select a code
length, followed by the original ranked-symbol lookup. The short eight-bit
cache and bitwise reader at physical tails remain. Compact offsets make room
for the interval endpoints without enlarging the decoder state.

The short-lived code-length alphabet builds sixteen four-bit prefixes and
replicates them across the existing eight-bit table. Longer codes use the
canonical lookup. Codebook counting and ordering visit only the declared
alphabet: at most 19 code-length symbols and 32 distance symbols. Callers prove
that the omitted tail is zero, and the builder proves the same original
288-entry counts and acceptance predicate. Dynamic headers copy their two
active length spans directly into zeroed arrays. No malformed tree, checksum
or trailing-byte rule is relaxed.

[Independent zlib fixture](../tests/fixtures/deflate-lerc.json) and
[budget, suffix and malformed-stream tests](../tests/deflate_lookup.rs) exercise
short header codes, long nine/ten-bit codes and both padded alphabets. The
lookup introduces no additional trusted primitive.

## Numerical trust boundary

The FP dependency now has nine explicitly trusted numerical contracts and a
platform capability. The original five primitives are joined by bounded positive
truncation, four-lane reconstruction, 16-bit conversion and reconstruction narrowed
to float32. Their bodies are not verified. They operate on fixed-size values,
with separately rounded products/sums, finite-intermediate guards and executable
conversion range checks. Parsing, pointers, buffers, allocation and work accounting
remain in the core/adapter. The two guarded unchecked-conversion blocks contain
five numerical casts; they cannot access memory. See [native floating point](native-float.md),
[the exact bodies](../trusted-float/src/lib.rs), and [reviewed hashes](../trusted-float/audit.json).

An opaque `Hardware` value gates all nine operations. x86-64 and AArch64 support
the required rounding; 32-bit x86 requires both an SSE2-targeted build and runtime
SSE2. Generic x87 builds use the verified integer implementation because x87 can
retain excess precision and double round. SSE2 float32/integer batches have portable
fallbacks, and the `force-scalar` feature disables them. The default FP environment
assumptions still apply; the detector does not inspect or repair the caller's FP
control state.

The SIMD boundary adds one fixed-size operation to its previous 29 integer
operations: `adler16` computes an exact byte sum and descending-weighted sum.
The core proves equality to the original Adler recurrence, including eight-byte
spans padded with zero. The original scalar checksum loop handles unsupported
CPUs and tails. SSE2 intrinsic bodies and dispatch are trusted, not proved.
Fletcher32 also batches bounded carry reductions, with an exact refinement of
the previous per-word checksum model. No checksum acceptance rule changes.

The core remains allocation-free and contains no unsafe code or proof escapes.
Platform execution tests and the trusted FP environment assumptions are reported
separately from the decoder proof. Hardware-only comparisons are inapplicable on
x87; known IEEE words, independently coded pixels and verified software dispatch
are still checked there.

The original whole-image Raster acceptance theorem is unchanged. The C adapter's
I/O, ownership, allocation-event completeness and foreign pointers remain outside
the local decoder contracts; this pass does not claim end-to-end C verification.

## Validation

The fresh whole-crate proof verifies **2,598 obligations with zero errors at
resource limit 100**, relative to the explicit FP/SIMD contracts above. The
nightly mutation suite covers 278 deliberately broken cases, including 146 run mutations,
and nine correct implementation controls. Compiler and resource-limit failures
do not count as semantic rejections.

All ten final runtime commands passed on one frozen 302-file source/fixture
snapshot: the native and C API unit suites, public C comparisons, C sanitizers,
WebP and LERC/fax forced-scalar checks, portable execution, 20,000 deterministic
fuzz mutations, C coverage and restoration of the measured library. Pentium III
without SSE2, Core 2 without AVX2, and Cortex-A53 tests actually executed under
QEMU. The six hardware-only numeric comparisons are inapplicable on Pentium III;
known IEEE words, independent pixels and software dispatch still run there.

The emitted C coverage is 1,363/1,363 lines, 243/243 functions and 1,465/1,465
branches, with no exclusions. Coverage is not a proof of the adapter. The
restored production library has the same hash as the library in every final
benchmark, and all runtime input hashes still match.

[Proof receipt](evidence/lerc-fax-parity/verification-summary.json) ·
[Validation summary](evidence/lerc-fax-parity/validation.json) ·
[Execution receipts](evidence/lerc-fax-parity/runtime-receipts.json) ·
[Complete runtime log](evidence/lerc-fax-parity/runtime.log.gz)

The local mutation run was stopped at the user's request after the production
proof and runtime checks passed. It recorded 142 successful run mutations;
four checks need diagnostic or solver follow-up. These are not counted as
successful rejections. Full mutation runs now belong to nightly CI and manual
dispatch. The original diagnostic settings were restored for those runs.
[Recorded partial status](evidence/lerc-fax-parity/mutation-status.json) ·
[Nightly workflow](../.github/workflows/verification.yml)

## Reproduction

Prepare fixtures and the pinned libtiff 4.7.1 reference using the
[reader benchmark instructions](one-pass-reader.md#reproduction). Build this
tree and baseline `d4395c5d6ddaf8dd97f468592e9ef72ea4e453ee` separately with
`scripts/build-compat.sh`. Compile the unchanged `benchmarks/reader.c` against
the pinned headers with `-DVERIFIED_ADAPTER`; the targeted driver selects either
shared library for that same executable. Complete verification and runtime
checks before recording results, and stop other CPU-heavy jobs during timing.
The reference retains the preceding suite's scalar JPEG and enabled WebP SIMD.

```sh
python3 benchmarks/full-image-gap.py --all \
  --before "$before" --after "$after" --reference "$reference" \
  --before-defaults "$before_defaults" --after-defaults "$after_defaults" \
  --reference-defaults "$reference_defaults" \
  --cpu 2 --rounds 7 --ms 100 --output target/release-workloads.json.gz
python3 benchmarks/lerc-fax-parity.py \
  --reader "$reader" --reference "$reference" \
  --before-lib "$before_lib" --after-lib "$after_lib" \
  --cpu 2 --rounds 9 --ms 200 --output target/targeted-15.json
python3 benchmarks/lerc-fax-pairs.py \
  --results target/release-workloads.json.gz \
  --reader "$reader" --reference "$reference" --lib "$after_lib" \
  --cpu 2 --pairs 12 --ms 300 --output target/adjacent-15.json
python3 benchmarks/lerc-fax-report.py \
  --results target/release-workloads.json.gz --output target/lerc-fax-report
```

Each iteration opens a fresh handle and completes the public operation.
Output allocation and hashing sit outside the timing; decoder-private
allocations remain inside it. The complete outputs must match the rebuilt
baseline exactly, including JPEG. LERC and fax outputs must also match C
exactly. Geometric means weight each workload equally and describe this
fixture inventory on the measured host, rather than all TIFF applications.
