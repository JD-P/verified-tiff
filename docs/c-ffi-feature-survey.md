# Differential C reader feature and rejection survey

This document defines what the coverage-guided libtiff comparison does and,
equally importantly, what a rejection means. The machine-readable inventory is
[`compat/fuzz/feature-survey.json`](../compat/fuzz/feature-survey.json). Corpus
generation checks that its generated profile names and numeric IDs exactly match
this inventory. Every push and pull request also rejects duplicate or incomplete
deliberate-rejection entries: each class must name its boundary, rationale and
explicit conformance disposition.

The survey covers the verified-tiff C **reader** adapter against the
checksum-pinned libtiff 4.7.1 reader. It is not a writer-conformance fuzzer and
does not claim that the Rust core implements libtiff writing, every extension
hook, or every permissive recovery policy. The separate bounded C writer and
its pinned-libtiff output matrix are documented in [writer.md](writer.md).

## Two lanes, two meanings

| Lane | Input invariant | Meaning of rejection |
| --- | --- | --- |
| Typed model | A 32-byte semantic recipe is normalized and serialized by the pinned libtiff writer. It rebuilds Classic TIFF or BigTIFF headers, IFD links, SubIFD offsets, strile offsets/counts, compressed payloads, and codec checksums after every mutation. | Either implementation rejecting the generated file or a required generated read is a conformance failure. |
| Raw/negative | Imported fixtures and byte-level mutations; no shared-profile membership claim is made. | One reader rejecting is expected and **not** a conformance failure. When both readers accept the same metadata or decode operation, mutually accepted results must still agree. |

This separation prevents “libtiff accepted it” from silently redefining the
verified security profile. It also prevents deliberately rejected inputs from
being reported as compatibility bugs. Raw inputs still run under ASan/UBSan and
the verified allocation, input, output, traversal, and work limits.

For a typed file, the target visits every main directory, follows bounded SubIFD
children and their successor chains, compares normalized metadata, reads every
supported scanline, and reads every encoded strip or tile. Padded edge-tile
samples are compared for native/lossless profiles. A documented block-only
layout, such as vertically subsampled non-JPEG YCbCr, skips only its unsupported
scanline operation; all of its strips or tiles remain strict.

## Generated combinatorial matrix

Every profile crosses both TIFF variants, both byte orders, strips/tiles,
orientations 1–8, one or more main directories, SubIFDs, dimensions and block
geometries, optional strings/resolution/ICC metadata, and codec-specific axes.
The deterministic corpus provides pairwise coverage of every axis value inside
each legal profile. The semantic custom mutator then changes one to four recipe
fields per libFuzzer mutation and reserializes a valid file.

The current deterministic corpus contains **8,930 recipes in 17 profiles**:
8,929 pairwise recipes plus one explicit multi-page complex-sample boundary
case whose serialized TIFF is larger than 4 MiB.

- Generic native integer, floating, complex, palette, alpha, CMYK and CIELab
  transport, with 1–64 uniform channels where the profile permits it.
- None, PackBits, LZW, Deflate tags 8 and 32946, and dictionary-free Zstandard;
  integer Predictor 2 and floating Predictor 3 across their supported widths.
- CCITT RLE, Group 3 (all supported T4 option combinations) and Group 4, both
  polarities and FillOrders.
- Modern JPEG across the six supported sampling layouts and seven quality
  levels; static lossy/lossless WebP with RGB/RGBA, both alpha conventions,
  transparent colors, exact/non-exact encoding and five quality levels.
- All eight LERC scalar types, depths 1–64, contiguous/separate samples,
  plain/Deflate/Zstandard wrappers, and three max-error settings.
- SGILog-compressed native LogLuv16.
- Non-JPEG packed YCbCr with all nine horizontal/vertical combinations from
  1, 2 and 4, using None, LZW, both Deflate tags and Zstandard.

The pinned oracle enables every codec shared with this generated/read profile:
JPEG/OJPEG, LERC, Zstandard, WebP, Deflate, SGILog, fax, LZW, PackBits and None.
OJPEG remains fixture/model-test based because libtiff has no OJPEG encoder.
JBIG and LZMA are deliberately disabled in the oracle build because neither is
a verified-tiff reader feature.

## Deliberately rejected classes

The following are policy classes, not accidental gaps. A matching raw input may
be rejected without failing conformance:

| Class | Deliberate boundary |
| --- | --- |
| Unsupported compression families | NeXT, CCITT RLEW, ThunderScan, PixarLog, SGILog24, JBIG, LZMA, JPEG 2000 and externally registered codecs have no verified decoder profile. |
| JPEG outside the checked profile | Progressive, arithmetic, lossless, multi/non-interleaved scan, 12-bit, CMYK/YCCK, alpha, custom luma, unsupported reference/color-management forms and unsupported historical OJPEG layouts. |
| Fax recovery/extensions | Damaged-row recovery, resynchronization, uncompressed extensions, unsupported T4/T6 bits, extra samples, incomplete rows and invalid trailers. Exact bounded rows are required; the reader does not repair hostile streams. |
| WebP outside static TIFF segments | Animation/interframes, invalid or duplicate chunks, non-RGB(A) layouts, TIFF prediction/FillOrder transforms, scaling hints and malformed VP8/VP8L/ALPH endings. |
| LERC outside Lerc2 v4 | Lerc1, versions other than 4, invalid type/depth/layout, nonfinite extrema, masks/checksums or trailing data. |
| Zstandard outside one dictionary-free frame | External/nonzero dictionaries, skippable or concatenated frames, reserved headers, checksum/size failures and trailing data. |
| LogLuv outside native LogLuv16 | LogL grayscale, SGILog24, alpha/separate forms, malformed packet expansion and trailing non-no-op packets. |
| Native sample layouts outside the bounded model | More than 64 channels, mixed per-channel widths/formats, packed or complex Predictor 2, invalid palettes, nonuniform planes and unsupported display conversion for signed/floating/complex/LogLuv samples. |
| PackBits/subsampled-YCbCr row crossing | PackBits packets must end inside the adapter's decoded clump-row boundary. Some tiled YCbCr written by libtiff 4.7.1 crosses it; that permissive cross-row interpretation is rejected. |
| Invalid TIFF structure | Cycles, duplicate recognized fields, malformed nonzero tombstones, invalid types/ranges, arithmetic overflow, out-of-file offsets, inconsistent strile arrays, missing planes and mixed strip/tile geometry. |
| Configured resource excess | Inputs, dimensions, tags, directories, segments, output, allocations, traversal or abstract work above the caller's configured bounds. Bounded failure is the intended DoS-resistance behavior. |
| Operations outside this differential reader target | Writer calls (including unsupported multipage/update and codec-encoder classes), external codec registration, tiled or vertically subsampled-YCbCr scanline reads, custom RGBA callbacks and documented ENOSYS functions. The bounded writer is tested separately rather than treated as a reader-conformance failure. |

The JSON inventory is the canonical short-form list. When a new rejection
policy is added, it must be added there and here; when a formerly rejected
feature becomes supported, it should move into a strict generated profile or
an explicitly justified non-writer fixture lane.

## Comparison normalizations

Four differences are normalized rather than misreported:

- Generated JPEG uses neutral chroma and permits an absolute difference of at
  most three for the documented integer-IDCT approximation. Arbitrary raw JPEG
  is decoded for safety and coverage, but its bytes are not compared because
  libjpeg's filtered chroma policy is intentionally different.
- Big-endian LERC reverses libtiff's extra generic post-decode word swap before
  comparing native samples.
- Unused low bits in a final packed row byte have no sample meaning and are
  masked; every meaningful bit is compared.
- Native/lossless padded edge-tile samples are compared. JPEG MCU padding is an
  encoder implementation detail, so only its logical tile rectangle is compared.

These are numerical or representation policies, not acceptance exemptions.
Generated files still must open, traverse and decode successfully in both
implementations.

## Coverage outside the in-memory serializer

The raw corpus currently imports 111 distinct repository/upstream TIFFs.
Dedicated deterministic suites retain coverage that cannot be represented by
the pinned writer: legacy OJPEG reconstruction, sparse offsets above 4 GiB,
RGBA presentation details, and the complete metadata varargs/API state machine.
The serializer is capped at 4 MiB and therefore tests BigTIFF semantics, not
large sparse-file storage. `compat/fuzz/abi_state.c` separately mutates legal
public-API call sequences and checked metadata getter shapes.

The fuzzer is evidence, not a proof that libtiff is the TIFF specification or
that every pairwise combination has been exhaustively enumerated. Its strict
lane does ensure that a generated shared-profile rejection cannot be dismissed
as an expected security policy without first updating the documented survey.
