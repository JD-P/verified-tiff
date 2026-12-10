"""Write API matrix decoded independently by pinned C libtiff 4.7.1."""
import itertools
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests"))
from extended import make_extended

OUT = pathlib.Path(os.environ.get("VTIFF_COMPAT_OUTPUT", ROOT / "target/compat"))


def value(x, y, sample, bits):
    result = x * 977 + y * 613 + sample * 1009 + 37
    if bits == 64:
        return (result * 0x9E3779B97F4A7C15) & ((1 << 64) - 1)
    return result & ((1 << bits) - 1)


def expected(layout, bits, samples, planar):
    width, height = ((29, 19) if layout in ("tile", "writetile") else (17, 19))
    size = bits // 8
    output = bytearray()
    planes = range(samples) if planar == 2 else (None,)
    for plane in planes:
        blocks = (
            ((x, y, 16, 16) for y in range(0, height, 16) for x in range(0, width, 16))
            if layout in ("tile", "writetile")
            else ((0, 0, width, height),)
        )
        for x0, y0, block_width, block_height in blocks:
            for y in range(y0, y0 + block_height):
                if bits < 8:
                    stored = 1 if plane is not None else samples
                    row = bytearray((block_width * stored * bits + 7) // 8)
                    for x in range(x0, x0 + block_width):
                        channels = (plane,) if plane is not None else range(samples)
                        for stored_channel, sample in enumerate(channels):
                            bit = ((x - x0) * stored + stored_channel) * bits
                            sample_value = value(x, y, sample, bits)
                            for j in range(bits):
                                if sample_value & (1 << (bits - 1 - j)):
                                    row[(bit + j) // 8] |= 1 << (7 - (bit + j) % 8)
                    output.extend(row)
                else:
                    for x in range(x0, x0 + block_width):
                        channels = (plane,) if plane is not None else range(samples)
                        for sample in channels:
                            output.extend(value(x, y, sample, bits).to_bytes(size, sys.byteorder))
    return bytes(output)


class Writer(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.path = pathlib.Path(self.temp.name)

    def tearDown(self):
        self.temp.cleanup()

    def run_app(self, application, *arguments):
        result = subprocess.run(
            [str(OUT / application), *map(str, arguments)],
            capture_output=True,
            timeout=30,
        )
        self.assertEqual(result.returncode, 0, result.stderr.decode(errors="replace"))

    def decode(self, source, name, mode="scan"):
        destination = self.path / name
        self.run_app("dump-libtiff", source, mode, destination, 0, 1)
        return destination.read_bytes()

    def test_encoded_and_scanline_matrix(self):
        cases = [
            # layout, codec, bits, samples, planar, predictor, BigTIFF, big endian, transport, fill
            ("scanline", 1, 8, 3, 1, 1, 0, 0, "path", 1),
            ("scanline", 32773, 8, 3, 2, 1, 0, 1, "callback", 2),
            ("scanline", 5, 16, 1, 1, 2, 1, 0, "fd", 2),
            ("scanline", 8, 16, 3, 2, 2, 1, 1, "path", 1),
            ("strip", 1, 16, 3, 1, 1, 0, 1, "fd", 2),
            ("strip", 32773, 8, 1, 1, 1, 1, 0, "path", 1),
            ("strip", 5, 8, 3, 2, 2, 0, 0, "callback", 1),
            ("strip", 8, 16, 1, 1, 2, 1, 1, "path", 2),
            ("tile", 1, 8, 3, 1, 1, 1, 1, "path", 1),
            ("tile", 32773, 16, 1, 1, 1, 0, 0, "fd", 2),
            ("tile", 5, 16, 3, 2, 2, 1, 0, "callback", 1),
            ("tile", 8, 8, 3, 1, 2, 0, 1, "path", 2),
            ("writetile", 8, 16, 1, 1, 2, 1, 1, "path", 1),
            ("strip", 5, 1, 1, 1, 1, 0, 0, "path", 1),
            ("tile", 32773, 4, 1, 1, 1, 1, 1, "callback", 2),
            ("scanline", 8, 32, 3, 1, 2, 0, 1, "fd", 1),
            ("strip", 5, 64, 1, 1, 2, 1, 0, "path", 1),
            ("strip", 32946, 32, 1, 1, 2, 0, 0, "callback", 1),
            ("tile", 5, 3, 3, 1, 1, 0, 1, "path", 2),
            ("strip", 32773, 5, 3, 1, 1, 1, 0, "fd", 1),
            ("scanline", 1, 6, 1, 1, 1, 0, 1, "path", 2),
            ("tile", 8, 7, 1, 1, 1, 1, 0, "callback", 1),
            ("strip", 1, 24, 3, 1, 1, 0, 1, "path", 1),
            ("tile", 32773, 40, 1, 1, 1, 1, 0, "fd", 2),
            ("scanline", 5, 48, 1, 1, 1, 0, 0, "path", 1),
            ("strip", 8, 56, 1, 1, 1, 1, 1, "callback", 2),
        ]
        for index, case in enumerate(cases):
            layout, codec, bits, samples, planar, predictor, big, be, transport, fill = case
            with self.subTest(case=case):
                source = self.path / f"encoded-{index}.tif"
                self.run_app(
                    "writer-test",
                    "generate",
                    source,
                    transport,
                    layout,
                    codec,
                    bits,
                    samples,
                    planar,
                    predictor,
                    big,
                    be,
                    fill,
                )
                header = source.read_bytes()[:4]
                self.assertEqual(header[:2], b"MM" if be else b"II")
                self.assertEqual(int.from_bytes(header[2:4], "big" if be else "little"), 43 if big else 42)
                want = expected(layout, bits, samples, planar)
                mode = "native" if layout in ("tile", "writetile") else "scan"
                self.assertEqual(self.decode(source, f"oracle-{index}.raw", mode), want)
                ours = self.path / f"ours-{index}.raw"
                self.run_app("dump", source, mode, ours, 0, 1)
                self.assertEqual(ours.read_bytes(), want)
        print(f"Writer: {len(cases)} encoded/scanline files decoded exactly by pinned libtiff")

    def test_raw_strip_and_tile_clones(self):
        cases = itertools.product(
            (False, True),
            ((32773, 1), (5, 2), (8, 2)),
        )
        count = 0
        for tiled, (compression, predictor) in cases:
            with self.subTest(tiled=tiled, compression=compression):
                data, _, _ = make_extended(
                    w=32 if tiled else 17,
                    h=32 if tiled else 19,
                    bits=16,
                    ch=3,
                    le=(count % 2 == 0),
                    tiled=tiled,
                    separate=(count % 3 == 0),
                    compression=compression,
                    predictor=predictor,
                )
                source = self.path / f"raw-source-{count}.tif"
                clone = self.path / f"raw-clone-{count}.tif"
                source.write_bytes(data)
                mode = "native" if tiled else "scan"
                before = self.decode(source, f"raw-before-{count}.raw", mode)
                self.run_app("writer-test", "raw-clone", source, clone, "unused")
                self.assertEqual(self.decode(clone, f"raw-after-{count}.raw", mode), before)
                count += 1
        for fixture, tiled in (("jpeg-ycbcr.tif", False), ("jpeg-tile.tif", True)):
            source = ROOT / "tests" / "fixtures" / fixture
            clone = self.path / f"raw-clone-{count}.tif"
            mode = "native" if tiled else "scan"
            before = self.decode(source, f"raw-before-{count}.raw", mode)
            self.run_app("writer-test", "raw-clone", source, clone, "unused")
            self.assertEqual(self.decode(clone, f"raw-after-{count}.raw", mode), before)
            count += 1
        print(f"Writer: {count} raw strip/tile clones decoded exactly by pinned libtiff")

    def test_limits_and_unsupported_encoding_publish_nothing(self):
        for kind in ("output", "work", "codec", "predictor"):
            with self.subTest(kind=kind):
                destination = self.path / f"failure-{kind}.tif"
                self.run_app("writer-test", "limit-failure", kind, destination)
                self.assertEqual(destination.read_bytes(), b"")

    def test_partial_direct_scanlines_zero_missing_rows(self):
        source = self.path / "partial-scanline.tif"
        self.run_app("writer-test", "partial-scanline", source)
        decoded = self.decode(source, "partial-scanline.raw")
        self.assertEqual(
            decoded,
            b"\0" * 8
            + b"\x11" * 8
            + b"\0" * 8
            + b"\x33" * 8
            + b"\x44" * 8
            + b"\0" * 8,
        )

    def test_sparse_direct_layout_zeroes_unreferenced_ranges(self):
        destination = self.path / "sparse-padding.tif"
        self.run_app("writer-test", "sparse-padding", destination)


if __name__ == "__main__":
    unittest.main(verbosity=2)
