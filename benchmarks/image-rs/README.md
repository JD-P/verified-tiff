# image-rs TIFF comparison harness

This standalone helper benchmarks `image` 0.25.10's public TIFF decoder. Its
TIFF implementation is supplied by the transitive `tiff` 0.11.3 dependency.

Build with the repository's pinned Rust toolchain:

```bash
cargo build --release --locked --manifest-path benchmarks/image-rs/Cargo.toml
```

The executable accepts `INPUT MODE MILLISECONDS [DUMP]`. `direct` constructs a
fresh `TiffDecoder` and calls `ImageDecoder::read_image` into a reused exact-size
buffer. This is the closest comparison with the C reader benchmark's native
output operation. `native` uses the high-level `DynamicImage::into_bytes` path;
`rgba` also converts that image to RGBA8. The latter two own and allocate their
output on each operation.

Input bytes are loaded once, before timing. Decoder construction and complete
decode are timed; output hashing and optional dumping are outside the timed
region. Every timed iteration checks dimensions and retains the output through
`black_box`.

To run the 12 direct native-buffer comparisons from the repository root,
build the C consumer and its fixtures with `benchmarks/build-reader.sh` and
`benchmarks/reader-bench.py --generate-only`, then run:

```bash
python3 benchmarks/image-rs/compare.py --rounds 7 --milliseconds 250 \
  --output target/image-rs-direct.json
```

Use `--baseline path/to/library-directory` to add a separately built
`libtiff.so.6` from the earlier verified reader. The harness compares the
verified output bytes across builds, checks the bounded textured JPEG
difference against image-rs, and records hashes and every timing batch.
