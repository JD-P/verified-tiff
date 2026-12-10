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

## Publication and mutation rules

Image metadata is set with the normal `TIFFSetField` calls before pixel data.
The first write validates geometry and constructs matching strip/tile offset and
byte-count arrays. Once any scanline, encoded block, or raw block has been
accepted, image metadata cannot be changed, unset, or freed on that handle.
This avoids reinterpreting already copied bytes under a new geometry or codec.

Scanlines are accumulated into their owning strip. Rows not supplied in an
otherwise touched strip remain zero. Completely unwritten segments receive a
zero offset and byte count. An encoded strip call must supply exactly its
logical native extent. Like libtiff, an encoded tile count below one or above
the tile size is clamped to one full tile; the caller must provide that complete
buffer, including edge-tile padding. A raw call records exactly the caller's
byte count.

All metadata, native blocks, transformed blocks, encoded blocks, strile tables,
and the complete final file remain in allocation-accounted private buffers until
finalization succeeds. Only then does the C shim seek to offset zero and publish
the complete file in bounded chunks. `TIFFWriteDirectory`, either flush call,
and `TIFFClose` can trigger publication. A failed callback or descriptor write
can leave a partial external destination, as it can in libtiff; the complete
private file is retained so the operation can be retried without re-encoding.
`TIFFCleanup` releases the handle without publishing or closing its external
resource.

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
- Single and cumulative allocation limits account for old and replacement
  buffers while both are live, plus transformed, encoded, and final-file staging.
- The segment/tag limits bound directory and strile-table traversal.
- Writer setup charges metadata and generated-table work. Encoded finalization
  reserves a conservative input-dependent allowance before transforms or codec
  work, then charges complete-file assembly. Raw payload copying and assembly
  are charged too. Work is bounded per public operation, not by wall-clock time.

Insufficient output, work, or allocation allowance fails before any destination
write. A path is still created/truncated by the open operation itself. Trusted
caller callbacks can consume arbitrary time or violate their C contracts; that
is outside the file-controlled DoS guarantee.

## Validation and proof boundary

`compat/tests/writer.py` creates encoded scanline/strip/tile files across all
five built-in compression tag values, both FillOrders and byte orders, Classic
TIFF and BigTIFF, contiguous/separate planes, edge-tile padding, every packed
width from 1–8, every byte-aligned width through 64 bits, and Predictor 2.
Pinned C libtiff 4.7.1 independently decodes every result to the
exact expected native bytes. Additional cases clone raw lossless and JPEG
strips/tiles, exercise path/fd/write-only callback transports, and prove that
quota and unsupported-feature failures publish no bytes. The C hardening suite
injects partial writes, `EINTR`, seek/write/truncate failures, bridge failures,
invalid geometry and mutation attempts. Every emitted production C line,
function, and branch remains covered.

The serializer and encoders are memory-safe Rust, but their TIFF correctness,
resource composition, C pointers, callbacks, ownership, and I/O are tested—not
formally proved. The existing Verus decoder theorems do not imply an encoder or
end-to-end C writer theorem.
