# Where C libtiff is faster

The table below profiles an earlier revision. See the
[current remaining performance gaps](remaining-performance.md) for the latest
release ranking and CPU profiles. Earlier scanline and crop measurements are
available in the [incremental reader measurements](incremental-reader.md).


On an Intel Xeon Platinum 8370C, C libtiff 4.7.1 had the lower median on **84 of 95 main decode workloads** and **99 of all 116 measured workloads** against verified-tiff at `89c5713`. Giving each main decode workload equal weight, verified time was **1.97× C time**. The largest ratio was a partial scanline read. The largest absolute gap was a full-color WebP render. [Every workload by public API](evidence/api-path-x86/workloads.md) · [Ranked CSV with timings, hotspots and input-byte counts](evidence/api-path-x86/workloads.csv)

| Main decode operation | Work per handle | C had the lower median |
| --- | --- | ---: |
| `TIFFReadEncodedStrip` | All strips | 29 of 31 |
| `TIFFReadEncodedTile` | All tiles | 8 of 9 |
| `TIFFReadScanline` | Every row, in order | 8 of 9 |
| `TIFFReadRGBAImageOriented` | Whole image, top-left orientation | 25 of 28 |
| `TIFFRGBAImageBegin/Get/End` | Centered crop up to 128×128 | 14 of 18 |

The additional 21 workloads cover first-row reads, strip-height changes, default strip chopping, and eager and lazy metadata access. An independent set of 28 measurements times individual public calls with open and close outside the read timer. C had the lower median on 19 of those 28. [Individual call results](#one-public-call-at-a-time)

A follow-up measured how much of the gap survives when the decoder keeps its validation and failure guarantees. [Full-image cost controls](full-image-cost.md)

## Which paths account for the gaps

Times below are fresh-handle medians in milliseconds. Percentages are shares of each implementation’s own sampled CPU time on that row.

| Public call and input | C ms | Verified ms | Verified/C | Where the time goes |
| --- | ---: | ---: | ---: | --- |
| `TIFFReadScanline`, row 0 of one 4096×4096 Deflate strip | 0.0374 | 9.43 | 252× | Verified expands through the last row and checks the trailer before releasing the first row. `Inflater::pull` had 88% of samples. C can return after expanding the prefix. |
| `TIFFReadScanline`, row 0 of one 4096×4096 LZW strip | 0.421 | 53.21 | 126× | Verified checks the segment ending. Its streaming decoder had 97% of samples. C fetched the compressed strip, decoded the first row, and spent 97% in the memory-copy routine. |
| `TIFFRGBAImageGet`, center crop of the same large LZW strip | 13.91 | 60.42 | 4.34× | C decodes far enough to reach the crop. Verified validates the strip while capturing the requested rows. Its streaming decoder had 86% of samples. |
| `TIFFReadRGBAImageOriented`, textured lossy WebP tiles | 54.06 | 147.43 | 2.73× | The largest absolute gap was 93.37 ms. Verified spent 50% in VP8 tree decoding and 26% in coefficient decoding. C spent 51% in `GetCoeffsFast` and 24% in `GetLargeValue`. |
| `TIFFReadEncodedStrip`, opaque lossy WebP strips | 4.32 | 31.55 | 7.31× | On this smoother input, the hotspot changes to deblocking (34%) and RGBA rendering (16%). The reference uses libwebp’s coefficient and transform routines and SSE4.1 color conversion. The same fixture’s full RGBA render was 6.43× and its crop was 7.08×. |
| `TIFFReadEncodedStrip`, opaque lossless WebP strips | 3.61 | 14.37 | 3.97× | VP8L inverse transforms, pixel decoding and color expansion accounted for 32%, 29% and 23%. C spent 61% in its SSE2 predictor. |
| `TIFFReadRGBAImageOriented`, upstream single-strip 1-bit LZW | 14.67 | 82.63 | 5.63× | The output is 92.83 MiB. Verified spent 48% clearing memory and 23% copying it. C spent 81% in its packed 1-bit expansion routine. This path also read the compressed strip twice. |
| `TIFFReadEncodedTile`, unsigned 16-bit LERC | 3.29 | 13.44 | 4.09× | Verified spent 70% reconstructing LERC blocks in `decode_tiles` and 5% checksumming. C split its time between `ReadTile` (39%) and integer bit unpacking (37%). |
| `TIFFReadEncodedStrip`, CCITT RLE / Group 3 / Group 4 | 0.639 / 0.682 / 0.606 | 2.66 / 2.93 / 1.53 | 4.16× / 4.29× / 2.52× | Verified spent 66% and 57% decoding run lengths on RLE and G3. G4 spent 36% in row decoding and 35% in segment processing. C’s fax decoder expands runs directly into packed output. |
| `TIFFReadEncodedStrip`, textured JPEG | 28.81 | 69.78 | 2.42× | Verified spent 71% in JPEG coefficient blocks and 11% in inverse DCT. C spent 73% in `decode_mcu` and 20% in inverse DCT. The pinned JPEG reference uses scalar code. |
| `TIFFReadEncodedStrip`, noisy Zstandard | 0.149 | 0.667 | 4.47× | Verified spent 49% clearing memory, 25% in `brk`, and 19% copying. The adapter allocates zeroed output and scratch for each segment. C spent 74% copying. |
| `TIFFReadScanline`, all rows of float32 Deflate with Predictor 3 | 8.94 | 18.62 | 2.08× | Verified spent 54% undoing the floating-point predictor in `transform_native` and 26% inflating. C spent 52% in `fpAcc` and 27% in zlib’s fast inflater. |
| `TIFFReadRGBAImageOriented`, uncompressed Gray8 | 0.649 | 1.422 | 2.19× | Verified spent 55% expanding gray rows to RGBA, 25% copying and 17% clearing. C spent 86% in its dedicated `putgreytile` routine. |

Other paths depend on what the caller requests. On uncompressed Gray8, a complete scanline traversal took 0.184 ms verified versus 0.094 ms C. The verified per-row path spent 23% preparing the native range and 10% querying handle information. On CMYK Deflate RGBA, verified took 9.34 ms versus 4.16 ms C, with 37% in the enclosing render function, 26% inflating and 22% converting CMYK. On CIELab, color conversion dominated both implementations. [Sampled functions and instruction offsets](evidence/api-path-x86/profiles.json.gz) · [Verified rendering and staging](../compat/src/decoder.rs) · [Color conversion](../compat/src/color.rs)

The same call can also favor the verified reader. Reading all LZW tiles of the 1024×1024 RGB fixture took **2.88 ms verified and 3.82 ms C** using `TIFFReadEncodedTile`. The UInt16 LERC case above uses the same public call. On Gray8 PackBits, the verified reader took 1.08 ms versus 2.92 ms C for all encoded strips, and also won the scanline and RGBA workloads. [Complete workload table](evidence/api-path-x86/workloads.md)

## Bytes read and guarantees enforced

A separate callback trace counted the actual overlapping file ranges returned after open. **One of the 116 operation bodies fetched any compressed or uncompressed image payload byte twice.** On the upstream single-strip LZW RGBA render, verified fetched 152,084 payload bytes from a 76,042-byte strip. C fetched 76,042 bytes. Its 7795×3122 image exceeds the adapter’s 1 MiB grouped-row staging threshold, so validation and a subsequent streaming pass both read the strip. The large RGBA buffer accounts for the clearing and copying visible in its profile. Opening a TIFF can also touch a few payload bytes while reading its header. The evidence reports open and body separately. [Callback counts and distinct payload bytes](evidence/api-path-x86/callbacks.json.gz) · [Streaming and staging conditions](../compat/src/stream.rs)

For the generated single-strip images, both read bodies fetched **91,468 compressed bytes for Deflate** and **5,544,799 for LZW**, once each, even when the caller requested just row zero. C can buffer the input and expand a prefix. Verified must establish the allowed ending and, for Deflate, the Adler-32 checksum before committing the row. An earlier matched experiment changed only how far a C control expanded and validated this Deflate strip. Its first-row time rose from **0.0351 ms to 7.7476 ms**. The verified reader took **9.3382 ms** in that experiment. About **83% of that particular first-row gap** was reproduced by imposing full validation on C. The remaining codec, memory and adapter costs need their own controls for causal attribution. [Matched validation experiment](evidence/one-pass-x86/validation-controls.json.gz) · [Reader invariants](one-pass-reader.md#what-each-read-enforces)

## One public call at a time

These medians measure time inside a single call on a prepared memory-backed client. Each read is the first on a freshly opened handle. The benchmark sizes and allocates the destination beforehand, and applies native JPEG or LogLuv settings before starting the clock. Warm metadata getters run 1,024 times per timed interval on the same handle. The open timer uses already allocated options. † marks overlapping interquartile ranges across the seven batches. [Measurement client](../benchmarks/reader-call.c) · [Raw call timings and result checks](evidence/api-path-x86/calls.json.gz)

| Public call | Fixture | Scope | C | Verified | Verified/C |
| --- | --- | --- | ---: | ---: | ---: |
| `TIFFClientOpenExt` | gray-deflate | open | 8.97 µs | 2.22 µs | 0.25× |
| `TIFFClose` | gray-deflate | close | 508.3 ns | 271.2 ns | 0.53× |
| `TIFFGetField` | gray-deflate | warm width | 11.9 ns | 23.6 ns | 1.98× |
| `TIFFScanlineSize` | gray-deflate | warm row size | 5.3 ns | 8.6 ns | 1.61× |
| `TIFFClientOpenExt` | many-strips | open | 1.350 ms | 0.002 ms | 0.0014× |
| `TIFFClose` | many-strips | close | 128.74 µs | 0.18 µs | 0.0014× |
| `TIFFGetStrileOffsetWithErr` | many-strips | warm final offset | 3.0 ns | 9.1 ns | 3.04× |
| `TIFFReadRawStrip` | rgb-deflate | first strip | 62.0 ns | 671.3 ns | 10.82× |
| `TIFFReadEncodedStrip` | rgb-deflate | first strip | 93.28 µs | 144.67 µs | 1.55× |
| `TIFFReadRGBAStrip` | rgb-deflate | first strip | 147.30 µs | 355.43 µs | 2.41× |
| `TIFFReadRawTile` | rgb-tiled-lzw | first tile | 0.09 µs | 1.37 µs | 15.84× |
| `TIFFReadEncodedTile` | rgb-tiled-lzw | first tile | 56.86 µs | 43.63 µs | 0.77× † |
| `TIFFReadTile` | rgb-tiled-lzw | first tile | 58.39 µs | 48.79 µs | 0.84× † |
| `TIFFReadRGBATile` | rgb-tiled-lzw | first tile | 78.76 µs | 56.66 µs | 0.72× |
| `TIFFReadScanline` | large-strip-deflate | first row | 0.019 ms | 9.624 ms | 498.12× |
| `TIFFReadScanline` | large-strip-lzw | first row | 0.452 ms | 57.096 ms | 126.40× |
| `TIFFReadEncodedStrip` | webp-lossy-opaque | first strip | 0.360 ms | 2.178 ms | 6.04× |
| `TIFFReadRGBAImage` | webp-lossy-opaque | whole image | 6.225 ms | 38.346 ms | 6.16× |
| `TIFFReadEncodedStrip` | fax-g4 | first strip | 78.68 µs | 167.79 µs | 2.13× |
| `TIFFReadEncodedTile` | lerc-uint16-tiled | first tile | 51.67 µs | 204.99 µs | 3.97× |
| `TIFFReadRGBAImage` | gray-none | whole image | 0.691 ms | 1.424 ms | 2.06× |
| `TIFFReadEncodedStrip` | gray-packbits | first strip | 190.52 µs | 69.52 µs | 0.36× |
| `TIFFReadRawStrip` | noise-zstd | first strip | 1.66 µs | 5.23 µs | 3.15× |
| `TIFFReadEncodedStrip` | noise-zstd | first strip | 14.93 µs | 32.06 µs | 2.15× |
| `TIFFReadRGBAImage` | ojpeg_zackthecat_subsamp22_single_strip | whole image | 0.612 ms | 1.157 ms | 1.89× |
| `TIFFReadRGBAImage` | ojpeg_chewey_subsamp21_multi_strip | whole image | 3.247 ms | 5.554 ms | 1.71× † |
| `TIFFReadEncodedStrip` | logluv-3c-16b | first strip | 0.15 µs | 4.77 µs | 31.94× |
| `TIFFReadRGBAImage` | palette-1c-8b | whole image | 21.29 µs | 20.11 µs | 0.94× † |

- **Raw data.** The raw RGB Deflate strip is only 1,797 bytes and the raw LZW tile is 5,579 bytes. C reads into the caller’s destination. Verified checks the source range, allocates a zeroed private buffer, reads into it and commits a second copy. This preserves caller output on failure. The 10.82× and 15.84× ratios cost about 0.61 µs and 1.29 µs per call, respectively. [Raw read path](../compat/src/decoder.rs) · [Source buffering](../compat/src/storage.rs) · [C adapter commit](../compat/tiff_compat.c)
- **Metadata.** A cached width lookup takes 11.9 ns in C and 23.6 ns verified. Verified samples land in directory value lookup (31%), the public getter implementation (23%) and its scalar bridge (22%). A cached final offset costs 3.0 ns C and 9.1 ns verified. Opening the same 200,000-strip image takes 1.350 ms C and 1.87 µs verified. C fetched 1,600,122 bytes from the input during open, while verified fetched 150. C spent 70% of its open workload in directory-array conversion. [Both getter profiles](evidence/api-path-x86/profiles.json.gz) · [Open callback counts](evidence/api-path-x86/callbacks.json.gz)
- **Tiny or legacy images.** The LogLuv strip contains one pixel and returns six bytes. Its 31.94× ratio is a 4.62 µs difference per call. The verified special-codec path builds a segment container, inspects it, allocates output and scratch, then decodes. On the two legacy JPEG RGBA inputs the verified render and block decoder dominate. Compared outputs differed by at most four and three channel levels respectively under the libraries’ JPEG rendering rules. [Special-codec adapter](../compat/src/decoder.rs) · [JPEG rendering model](jpeg.md) · [Per-file byte differences](evidence/api-path-x86/calls.json.gz)

## Measurement details

The 116 workloads use the release’s four benchmark executables, two libraries and 50 inputs, checked against their recorded SHA-256 hashes. Seven independently shuffled uninstrumented rounds ran on CPU 0, with at least 100 ms per engine and workload per round. The 116 medians include a fresh memory-callback handle, API work and close. Input-file loading, initial output allocation and the digest occur outside the timer. Strip chopping is disabled except in the six defaults rows. C uses libtiff 4.7.1 with zlib, libdeflate disabled and libjpeg-turbo SIMD disabled. The linked libwebp does use x86 SIMD. The verified client uses the same raised benchmark limits as the release suite. [Release build settings and input hashes](evidence/one-pass-x86/results.json.gz) · [Client workload](../benchmarks/reader.c) · [Fresh timing batches](evidence/api-path-x86/timings.json.gz)

Separate SIGPROF runs sampled both unchanged release executables for every workload. This yielded 85,086 interrupted instructions over 232 profiles, with 261–544 samples per profile. Seven additional pairs sampled the individual-call client. Sampling covers the whole process, including setup, warmup, the final digest and teardown. The percentages are flat self time and can include inlined work. The individual-call timers isolate the call body. For stripped libraries, zlib symbols were matched by GNU build ID, and glibc memory routines by their IFUNC addresses and unwind ranges. Shared memcpy/memmove entry points are grouped. The evidence includes per-module instruction-offset counts and all unresolved samples. [Profiles and symbolization metadata](evidence/api-path-x86/profiles.json.gz) · [Sampler and resolver](../benchmarks/profile.py)

All measured runs reproduced their engine’s release or direct-probe output. In the 116-workload matrix, 114 outputs matched C byte for byte and both textured JPEG outputs differed by at most one channel level. Of the 28 direct comparisons, the two legacy JPEG renders differed as described above. Scope is successful in-memory reader calls on this x86-64 machine. Codec, strip or tile layout, requested region and prior handle state are part of each measurement. [Release pixel comparisons](evidence/one-pass-x86/results.json.gz) · [Direct comparisons](evidence/api-path-x86/calls.json.gz)

To repeat a profile with prepared release artifacts, run the following command with either engine and the fixture and mode from the workload table. The single-call runner rebuilds its client twice and accepts the same verified and reference library builds. The read-trace patch adds offset reporting to a diagnostic copy of the client. [Benchmark preparation](one-pass-reader.md) · [Single-call runner](../benchmarks/reader-call-bench.py) · [Callback trace instrumentation](evidence/api-path-x86/callback-reads.patch)

```sh
python3 benchmarks/profile.py --output target/profile/webp-verified.json target/run-optimization/after target/reader-benchmark/inputs/webp-lossy-opaque.tif native 1050 memory
python3 benchmarks/profile.py --output target/profile/webp-c.json target/reader-benchmark/reference target/reader-benchmark/inputs/webp-lossy-opaque.tif native 1050 memory
python3 benchmarks/reader-call-bench.py --output target/profile/direct-calls.json.gz
```
