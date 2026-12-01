# C FFI contracts and coverage-guided fuzzing

The C boundary is still outside the Verus end-to-end proof, so its prevention
strategy combines a smaller unsafe surface, generated calling contracts,
sanitizers and persistent fuzzing. This is defense in depth, not a claim that C
undefined behavior has been proved absent.

## Metadata calling contracts

Every pinned standard, EXIF, GPS and codec field now carries an immutable getter
shape, setter shape and default rule generated from libtiff 4.7.1's declarative
field tables. Generation fails if a source row is unparsed, a codec schema is
missing, or the inventory of special pair/strile/palette/transfer fields changes.
Pseudo tags also have explicit contracts.

The file supplies values, never ABI decisions. Rust converts and validates the
complete host-typed value and checks its exact count against the generated
contract. Only after that succeeds does the C shim consume `va_arg` outputs.
Custom registrations get a fixed contract at registration; unknown on-file tags
use one conservative `uint32_t count, void **data` convention until explicitly
registered. Image-only internal code reads typed metadata directly and no longer
round-trips through a public variadic API.

`VTIFFGetFieldView` exposes the same checked value without varargs. It is the
recommended interface for new adapter code and for programs that can use the
extension API. Existing applications keep libtiff's legacy conventions,
including its geometry-dependent TransferFunction special case.

These rules prevent the main exploitable tag pattern: attacker-controlled type
or count metadata causing the shim to extract the wrong number or width of C
arguments and then write through a misinterpreted pointer. They cannot validate
that a caller-supplied pointer is genuinely writable, correctly aligned, or as
large as its declared C type; those remain C API preconditions.

## Output publication contracts

Image reads obtain width, height, block dimensions, planar layout and segment
count in one bridge snapshot. The C shim validates the complete segment grid
before using any of those values for division, indexing or output placement.
Implicit-size scanline, strip and tile reads independently derive the public
API's caller-buffer capacity, and every bridge result must fit that capacity.
RGBA reads likewise require the bridge's byte count to equal the checked raster
extent before publishing any byte. A bridge failure or inconsistent snapshot
therefore leaves the caller buffer untouched instead of feeding a sentinel
value into later pointer arithmetic.

The boundary harness can fail the snapshot or replace each geometry component,
size and returned length independently. Its ASan/UBSan run includes regressions
for zero block dimensions, inconsistent segment grids and overlong native/RGBA
bridge results. These checks protect the unverified FFI composition; they do
not turn caller-provided invalid pointers into supported inputs.

## Fuzz targets

`compat/fuzz/abi_state.c` is a coverage-guided, type-correct public API state
machine. It opens arbitrary callback-backed TIFF bytes, queries generated and
custom fields, traverses directories, mutates a constrained custom tag, and
performs guarded scanline, strip, tile, raw and RGBA reads. Arbitrary tags go
through `VTIFFGetFieldView`, so the harness itself does not introduce invalid
variadic calls. Each handle uses 1 MiB input/output/single-allocation limits, a
4 MiB cumulative allocation limit and two million work units per operation.

`compat/fuzz/conformance.c` loads the verified library and a separately built,
checksum-pinned libtiff 4.7.1 shared object with local symbol scope. Its strict
lane consumes typed recipes. The pinned oracle writer reserializes each recipe
after mutation, repairing TIFF/BigTIFF directory links, offsets/counts, strile
tables and compressed payload framing. Both readers must accept these files.
The target compares every main directory, bounded SubIFD chains, metadata,
supported scanlines, and every decoded strip/tile. The deterministic seed set
currently has 8,930 recipes across 17 legal profiles: 8,929 pairwise cases and
one explicit multi-page complex-sample case above 4 MiB. The serializer and
strict-lane input cap are both 8 MiB, so that boundary case is reserialized and
compared rather than silently dropped.

The raw lane imports 111 distinct `.tif`/`.tiff` fixtures and permits malformed
byte mutations. A one-sided rejection there is an expected stricter-acceptance
result, not a conformance failure. If both readers accept a field or operation,
their mutually accepted result still must agree. The exact generated matrix,
normalizations and every deliberate rejection class are documented in the
[feature and rejection survey](c-ffi-feature-survey.md); its machine-readable
inventory is validated on every push and pull request as well as during corpus
generation. The check requires every rejection class to have a unique ID, a
named boundary, a rationale and an explicit conformance disposition.

All codec families shared with the verified reader are enabled in the oracle,
including JPEG/OJPEG, LERC, Zstandard and WebP. JBIG and LZMA are deliberately
disabled and documented as unsupported classes. The semantic custom mutator
preserves the 32-byte model framing; raw records retain a separate length frame.

## Running and CI

With Clang and its sanitizer runtime installed:

```bash
python3 scripts/bootstrap.py --build-only
bash scripts/build-c-fuzzers.sh
target/c-fuzz/bin/abi-state -max_total_time=300 \
  target/c-fuzz/corpus/abi-state
target/c-fuzz/bin/conformance -max_total_time=300 \
  target/c-fuzz/corpus/conformance
```

The build uses ASan for the Rust static library and the C shim, ASan/UBSan for
the pinned oracle, and ASan/UBSan plus libFuzzer coverage for both harnesses.
The script first replays every seed once, so a newly generated shared-profile
rejection fails before mutation time begins. The nightly FFI security workflow then
runs each target for five minutes, restores and saves the evolving corpora
between jobs, and uploads those corpora plus any crash or conformance artifacts.
Pull requests and pushes run the complete C boundary fault-injection harness
under ASan/UBSan.

The deterministic `scripts/fuzz-smoke.sh` and `compat/tests/mutate.c` loops are
still useful reproducible regression sweeps, but they are not described as
coverage-guided fuzzing. Likewise, 100% measured shim branch coverage says that
known branches ran; only continued mutation can explore unexpected state and
value combinations.
