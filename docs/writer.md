# Bounded single-directory TIFF writer

The C compatibility library now implements `TIFFWriteScanline`,
`TIFFWriteEncodedStrip`, `TIFFWriteEncodedTile`, `TIFFWriteRawStrip`, and
`TIFFWriteRawTile`. `TIFFWriteTile`, `TIFFWriteCheck`, `TIFFWriteDirectory`,
`TIFFFlushData`, `TIFFFlush`, and close-time finalization use the same writer.
This is a bounded, single-directory compatibility writer in the ordinary safe
Rust/C adapter. It is not part of the formally verified decoder core.

## Supported files and calls

Writer handles can be opened through `TIFFOpen[Ext]`, `TIFFFdOpen[Ext]`, or
`TIFFClientOpen[Ext]` with `w`. The optional mode letters are `b`/`l` for file
byte order, `8` for BigTIFF, and `+` for source compatibility; `+` does not add
read-back or in-place editing. Path opens create and truncate the destination.
Descriptor handles publish to the supplied descriptor. Client writers require
write and seek callbacks; read and size callbacks may be null.

The encoded APIs accept native samples for contiguous or separate planes,
strips or tiles, Classic TIFF or BigTIFF, either byte order, and both FillOrders.
As in libtiff, 16/24/32/64-bit words are supplied in host byte order; other
packed widths 1–8 and byte-aligned widths through 64 bits are transported as
byte strings. Horizontal Predictor 2 is implemented for 8/16/32/64-bit samples
with LZW or Deflate. Predictor 1 is supported for all encoded layouts in this
writer profile. Subsampled non-JPEG YCbCr scanline writing is deliberately not
implemented; use block/raw writing with an independently encoded payload.

The built-in encoders are deliberately small and bounded:

| Compression tag | Encoded-write behavior |
| --- | --- |
| 1, None | Stores the transformed native rows directly. |
| 32773, PackBits | Emits independently bounded PackBits packets per storage row. |
| 5, LZW | Emits valid TIFF LZW literal runs and clears before the 9-bit code width changes. This favors auditability over compression ratio. |
| 8 / 32946, Deflate | Emits a valid zlib stream made of stored Deflate blocks with an Adler-32 trailer. This also favors auditability over compression ratio. |

Other compression tags and Predictor 3 fail encoded writes with `ENOSYS`.
The raw strip/tile APIs do not interpret the payload and therefore support any
compression tag whose metadata and bytes the caller supplies consistently.
Tests clone both strip and tile JPEG this way. Raw writing is not an encoder and
does not certify that opaque payload bytes are valid for their declared codec.

## Performance against C libtiff

On the 2026-12-10 x86-64 measurement host, a fresh memory-backed handle, tag
setup, all writes, `TIFFWriteDirectory`, and close took **0.288x C libtiff
4.7.1 time** by geometric mean over eleven selected API workloads. Seven
shuffled rounds ran for at least 150 ms per engine/workload on one pinned CPU;
payload construction and result hashing were outside the timing interval.
Ratios below one favor this writer.

| Workload | This writer | C libtiff | Time ratio | File-size ratio |
| --- | ---: | ---: | ---: | ---: |
| None, noisy strips | 0.116 ms | 0.113 ms | 1.031x | 1.000x |
| None, noisy scanlines | 0.189 ms | 0.216 ms | 0.877x | 1.000x |
| None, RGB tiles | 0.087 ms | 0.086 ms | 1.011x | 1.000x |
| PackBits, smooth strips | 1.173 ms | 1.568 ms | 0.748x | 1.000x |
| LZW, smooth strips | 16.035 ms | 23.305 ms | 0.688x | 11.275x |
| LZW, noisy strips | 16.208 ms | 34.935 ms | 0.464x | 0.825x |
| Deflate/Predictor 2, smooth strips | 5.407 ms | 14.547 ms | 0.372x | 270.845x |
| Deflate, noisy strips | 2.298 ms | 80.138 ms | 0.029x | 1.000x |
| Deflate/Predictor 2, RGB scanlines | 4.824 ms | 173.300 ms | 0.028x | 1.905x |
| Deflate/Predictor 2, RGB tiles | 3.156 ms | 179.630 ms | 0.018x | 1.888x |
| Raw noisy strips | 0.109 ms | 0.108 ms | 1.005x | 1.000x |

The original writer implementation measured 1.433x C time in the same suite,
including 29.2x for uncompressed strips, 16.6x for scanlines, 4.79x for tiles,
and 23.5x for raw strips. Those copy/allocation regressions are gone. The
compressed timing ratios are not compression-ratio parity: this profile's LZW
literal runs and stored Deflate blocks intentionally trade density for a small,
auditable encoder. File-size ratio is therefore reported alongside time. The
uncompressed, raw, PackBits, and noisy-Deflate cases have equal output sizes and
provide the cleanest throughput comparison. These are host- and
workload-specific medians, not an application workload distribution.

## Publication and mutation rules

Image metadata is set with the normal `TIFFSetField` calls before pixel data.
The first write validates geometry and constructs matching strip/tile offset and
byte-count arrays. Once any scanline, encoded block, or raw block has been
accepted, image metadata cannot be changed, unset, or freed on that handle.
This avoids reinterpreting already copied bytes under a new geometry or codec.

Scanlines are assigned to their owning strip. Rows not supplied in an otherwise
touched strip remain zero. Completely unwritten segments receive a zero offset
and byte count. An encoded strip call must supply exactly its logical native
extent. Like libtiff, an encoded tile count below one or above the tile size is
clamped to one full tile; the caller must provide that complete buffer,
including edge-tile padding. A raw call records exactly the caller's byte count.

Publication has two bounded paths. An exact uncompressed block whose byte and
bit order need no transformation is written directly from the caller's buffer
to its deterministic final offset. Uncompressed scanlines use the same path
when the image has at most 65,536 storage rows. Before the first such write, the
Rust adapter validates the complete geometry, precomputes every strile extent,
and proves that the deterministic direct layout fits the configured output and
Classic-TIFF offset limits. A Rust-owned completion bitmap is marked only after
the external write succeeds. Each validated block uses one callback request,
matching libtiff; positive short writes are retried, while generated zero-fill
pieces remain bounded to 65,536 bytes. Until directory publication, those payload bytes
have no published TIFF header or strile entry and are therefore not a complete
image.

All other inputs remain private. Encoded block calls transform and encode once
at call time and retain only their encoded result. Raw or fallback scanline data
is staged under the allocation ledger. Finalization constructs a metadata
prefix and a checked scatter plan over those buffers; it does not allocate or
copy a second complete-file image. Missing rows and any reserved but
unreferenced direct-layout ranges are published as bounded zero-fill pieces, so
an existing descriptor or callback buffer cannot leak stale destination bytes.
`TIFFWriteDirectory`, either flush call, and `TIFFClose` can trigger this final
publication.

A failed callback or descriptor write can leave a partial external destination,
as it can in libtiff. Failed direct writes are not marked complete and are not
advertised by later metadata; a retry crosses the Rust boundary again. Staged
encoded bytes and the checked plan remain available for finalization retries.
`TIFFCleanup` releases the handle without publishing the directory or closing
its external resource.

Client I/O has no truncate callback. Client destinations should therefore begin
empty; rewriting a shorter image can leave irrelevant trailing bytes. Path
writers are truncated at open and descriptor writers are truncated after a
successful publish.

`TIFFWriteDirectory` finalizes the one image but does not create a fresh second
directory. Multipage writing, SubIFD writing, append/update modes, in-place
editing, custom-directory writing, deferred strile arrays, and caller-managed
codec buffers remain explicit unsupported classes.

## Denial-of-service bounds

The ordinary adapter limits apply to writing as well as reading:

- The output limit bounds each copied segment and the complete serialized file.
  A direct layout is checked against that complete bound before its first byte
  reaches the destination.
- Single and cumulative allocation limits account for old and replacement
  buffers while both are live, plus transformed and encoded staging, strile
  tables, completion bitmaps, the metadata prefix, and bounded zero-fill
  scratch. There is no complete-file staging allocation.
- The segment/tag limits bound directory and strile-table traversal.
- Writer setup charges metadata and generated-table work. Each encoded write
  reserves a conservative input-dependent allowance before transforms or codec
  work. Direct and raw writes charge their input, and finalization charges all
  plan traversal, zero-fill discovery, metadata assembly, and output extents.
  Work is bounded per public operation, not by wall-clock time.

Each public call checks the work and allocations it may perform before that
call's external write. A later finalization can still exhaust its own work or
allocation allowance after earlier direct payload bytes were written; without
the directory those bytes are not a published TIFF image. A path is still
created/truncated by the open operation itself. Trusted caller callbacks can
consume arbitrary time or violate their C contracts; that is outside the
file-controlled DoS guarantee.

## Validation and proof boundary

`compat/tests/writer.py` creates encoded scanline/strip/tile files across all
five built-in compression tag values, both FillOrders and byte orders, Classic
TIFF and BigTIFF, contiguous/separate planes, edge-tile padding, every packed
width from 1–8, every byte-aligned width through 64 bits, and Predictor 2.
Pinned C libtiff 4.7.1 independently decodes every result to the
exact expected native bytes. Additional cases clone raw lossless and JPEG
strips/tiles, exercise path/fd/write-only callback transports, verify zero fill
for omitted out-of-order scanlines and sparse direct layouts, and prove that
quota and unsupported-feature failures publish no directory. The C hardening
suite injects partial writes,
`EINTR`, seek/write/truncate failures, malformed scatter/direct layouts, bridge
failures, invalid geometry, stale-pointer lifetime attempts, and mutation
attempts. Every emitted production C line, function, and branch remains covered.

The serializer and encoders are memory-safe Rust, but their TIFF correctness,
resource composition, C pointers, callbacks, ownership, and I/O are tested—not
formally proved. The existing Verus decoder theorems do not imply an encoder or
end-to-end C writer theorem.
