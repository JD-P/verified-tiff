# Incremental TIFF scanline reads

For PackBits, LZW and Deflate strips, `TIFFReadScanline` returns once the requested row and its sample transforms are ready. An invalid header, packet or code needed for that row fails immediately. For Deflate, the handle retains the bit cursor, history window and running Adler-32. A bad checksum in the zlib trailer fails the call that finishes the strip. An application that needs the complete strip checked can request `TIFFReadEncodedStrip` with size `-1`.

Sized encoded-strip and encoded-tile reads can also return a prefix. Strip-based RGBA crops stop after the requested storage rows. An RGBA tile operation finishes every touched tile, including its padding. Whole-image Rust inspection and complete segment reads still check the codec ending, permitted output length and applicable checksum. [C API contract](c-api.md#pixel-and-raw-reads) · [Limits and allocation policy](reader-features.md#large-image-memory-behavior)

## First scanline and central crop

These 4,096 × 4,096 grayscale fixtures store all rows in one strip. The table gives median milliseconds per operation including a fresh handle, the public read and close. The inputs were already in memory. Concurrent proof work was confined to two other logical CPUs. Each case ran in 13 shuffled before/after/C triplets of at least 180 ms per implementation on one logical CPU of an Intel Xeon Platinum 8370C. The baseline came from `1a58ad8`.

| Public operation | Previous verified | Incremental verified | C libtiff 4.7.1 |
| --- | ---: | ---: | ---: |
| Deflate, first scanline | 9.31 | 0.033 | 0.035 |
| LZW, first scanline | 46.86 | 0.035 | 0.383 |
| Deflate, central 128 × 128 RGBA crop | 9.26 | 4.75 | 4.54 |
| LZW, central 128 × 128 RGBA crop | 37.12 | 24.43 | 12.96 |

The separate API timer measures only the row-zero call on a fresh handle. Deflate took 0.030 ms versus 0.016 ms in C. LZW took 0.032 ms versus 0.385 ms in C. Both readers returned identical row bytes. [Operation samples](evidence/incremental-reader-x86/scanlines.json.gz) · [Isolated API samples](evidence/incremental-reader-x86/calls.json.gz)

Across the profiled fresh-handle Deflate workload, 54% of CPU samples landed in the verified inflater and 11% in Huffman table construction. Those operations still run to produce row zero. The sampled run includes handle setup and teardown. [Flat CPU profiles](evidence/incremental-reader-x86/profiles.json.gz)

The first scanline fetched 65,536 compressed bytes in each incremental read. The previous release and C both fetched all 91,468 Deflate bytes and all 5,544,799 LZW bytes. C can fetch the full compressed strip and still expand just one row. For the central crop, the incremental reader fetched 65,536 Deflate bytes and 2,883,521 LZW bytes. Reaching that crop requires decoding or advancing past the preceding rows. [Callback measurements](evidence/incremental-reader-x86/callbacks.json)

## Reading all scanlines

These 1,024 × 1,024 fixtures store 64 rows per strip. Each operation reads all 1,024 rows through separate scanline calls. The previous implementation could decode these strips in one batch and serve subsequent rows from a checked buffer. Incremental traversal suspends and resumes at row boundaries. LZW retains phrase positions in private output when a buffer of up to 1 MiB fits. Forward native-order reads can reuse the caller-independent row buffer.

| Public operation | Previous verified | Incremental verified | C libtiff 4.7.1 |
| --- | ---: | ---: | ---: |
| 8-bit gray, Deflate | 0.863 | 0.984 | 0.591 |
| 8-bit gray, LZW | 1.55 | 2.00 | 1.13 |
| 8-bit gray, PackBits | 0.951 | 0.915 | 2.87 |
| 64-bit complex, LZW | 20.43 | 25.84 | 13.42 |

The separate 116-workload release suite used seven shuffled batches of at least 100 ms per implementation. All 116 outputs matched the previous verified release byte for byte, including JPEG. Against C, 114 matched exactly, with the two established textured JPEG differences. Across the 95 main decode workloads, the geometric mean was 1.84× C time before and 1.85× after. The first-row probes are reported separately from that mean. [Full release measurements](evidence/incremental-reader-x86/release.json.gz)

## Work, memory and validation

A fresh cursor reserves the previous size-dependent segment quota before reading payload. Actual decoding spends from that quota. A later public operation that resumes the cursor pays for its remaining work before opening more segments. Backward requests can restart from the beginning. The heap allocation limits cover the retained input window, persistent decoder state and private buffers. A small segment can fall back to a fixed-size temporary decoder under tight heap limits. A failed read leaves that call's destination untouched.

The whole-core Verus run verified 2,030 obligations with zero errors. The common LZW append step proves the value and extent of each copied phrase and preserves the decoded prefix. The full decoder still proves exact acceptance against its prior stream model. The C adapter selects when to resume and publish output. Tests cover early failures, late checksum errors, sized strip and tile reads, stale-cursor recovery, a tight allocation limit, and a crop that resumes one strip before opening another. [Proof ledger](verification.md#incremental-c-scanlines) · [Proof receipt](evidence/incremental-reader-x86/verification-summary.json) · [Run summary](evidence/incremental-reader-x86/summary.json)
