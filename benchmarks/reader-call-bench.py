#!/usr/bin/env python3
"""Paired individual libtiff calls, using the libraries from build-reader.sh."""
import argparse
import gzip
import hashlib
import json
import os
from pathlib import Path
import platform
import random
import statistics
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
INPUTS = Path("target/reader-benchmark/inputs")
UPSTREAM = Path("tests/upstream")
CASES = {
    INPUTS / "gray-deflate.tif": ["TIFFClientOpenExt", "TIFFClose", "TIFFGetField", "TIFFScanlineSize"],
    INPUTS / "many-strips.tif": ["TIFFClientOpenExt", "TIFFClose", "TIFFGetStrileOffsetWithErr"],
    INPUTS / "rgb-deflate.tif": ["TIFFReadRawStrip", "TIFFReadEncodedStrip", "TIFFReadRGBAStrip"],
    INPUTS / "rgb-tiled-lzw.tif": ["TIFFReadRawTile", "TIFFReadEncodedTile", "TIFFReadTile", "TIFFReadRGBATile"],
    INPUTS / "large-strip-deflate.tif": ["TIFFReadScanline"],
    INPUTS / "large-strip-lzw.tif": ["TIFFReadScanline"],
    INPUTS / "webp-lossy-opaque.tif": ["TIFFReadEncodedStrip", "TIFFReadRGBAImage"],
    INPUTS / "fax-g4.tif": ["TIFFReadEncodedStrip"],
    INPUTS / "lerc-uint16-tiled.tif": ["TIFFReadEncodedTile"],
    INPUTS / "gray-none.tif": ["TIFFReadRGBAImage"],
    INPUTS / "gray-packbits.tif": ["TIFFReadEncodedStrip"],
    INPUTS / "noise-zstd.tif": ["TIFFReadRawStrip", "TIFFReadEncodedStrip"],
    UPSTREAM / "ojpeg_zackthecat_subsamp22_single_strip.tiff": ["TIFFReadRGBAImage"],
    UPSTREAM / "ojpeg_chewey_subsamp21_multi_strip.tiff": ["TIFFReadRGBAImage"],
    UPSTREAM / "logluv-3c-16b.tiff": ["TIFFReadEncodedStrip"],
    UPSTREAM / "palette-1c-8b.tiff": ["TIFFReadRGBAImage"],
}
def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def build(directory):
    ref = ROOT / "target/reader-benchmark/tiff-4.7.1"
    source = ROOT / "benchmarks/reader-call.c"
    binaries = {engine: directory / ("call-" + engine) for engine in ("verified", "libtiff")}
    cc = ["cc", "-std=c11", "-O3", "-g", "-Wall", "-Wextra", "-Werror"]
    subprocess.run([*cc, "-DVERIFIED_ADAPTER", "-Icompat/include", source, "-Ltarget/compat",
                    "-Wl,-rpath," + str(ROOT / "target/compat"), "-ltiff", "-o", binaries["verified"]], check=True)
    subprocess.run([ref / "libtool", "--mode=link", "--tag=CC", *cc, "-I" + str(ref / "libtiff"),
                    source, ref / "libtiff/libtiff.la", "-Wl,-rpath," + str(ROOT / "target/lerc-reference"),
                    "-Wl,-rpath," + str(ROOT / "target/zstd-reference/lib"), "-o", binaries["libtiff"]], check=True)
    return binaries

def invoke(binary, path, api, ms, *extra):
    result = subprocess.run([binary, path, api, str(ms), *extra], check=True, capture_output=True, text=True)
    return json.loads(result.stdout)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--milliseconds", type=int, default=120)
    args = parser.parse_args()
    assert args.rounds >= 4 and args.milliseconds > 0
    os.chdir(ROOT)
    cpu = min(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    directory = ROOT / "target/api-path-profile"
    directory.mkdir(parents=True, exist_ok=True)
    binaries = build(directory)
    records = []
    seed = 62491
    rng = random.Random(seed)
    with tempfile.TemporaryDirectory(dir=directory) as tmp:
        for path, apis in CASES.items():
            for api in apis:
                ids, data = {}, []
                for engine, binary in binaries.items():
                    out = Path(tmp) / engine
                    result = invoke(binary, path, api, 0, out)
                    ids[engine] = {k: result[k] for k in ("bytes", "hash")}
                    data.append(out.read_bytes())
                a, b = data
                assert len(a) == len(b) == ids["verified"]["bytes"] == ids["libtiff"]["bytes"]
                delta = max((abs(x-y) for x, y in zip(a, b)), default=0) if a != b else 0
                # Rendering legacy JPEG has a documented transform/color-model difference.
                assert delta == 0 or (path.name.startswith("ojpeg_") and api == "TIFFReadRGBAImage"), (path, api, delta)
                records.append(dict(file=str(path), input_sha256=sha(path), api=api, output=ids,
                                    max_abs_byte_difference=delta, differing_bytes=sum(x!=y for x,y in zip(a,b))
                                    if delta else 0, rounds=[]))
    for _ in range(args.rounds):
        order = records.copy()
        rng.shuffle(order)
        for row in order:
            engines = list(binaries)
            rng.shuffle(engines)
            batch = {}
            for engine in engines:
                run = invoke(binaries[engine], row["file"], row["api"], args.milliseconds)
                assert all(run[k] == v for k,v in row["output"][engine].items())
                batch[engine] = {k: run[k] for k in ("calls", "ns_per_call")}
            row["rounds"].append(batch)
    for row in records:
        stats = {}
        for engine in binaries:
            ns = [r[engine]["ns_per_call"] for r in row["rounds"]]
            q1, _, q3 = statistics.quantiles(ns, method="inclusive")
            stats[engine] = dict(median_ns=statistics.median(ns), q1_ns=q1, q3_ns=q3)
        row["statistics"] = stats
    files = [Path("benchmarks/reader.c"), Path("benchmarks/reader-call.c"),
             Path("benchmarks/reader-call-bench.py"), Path("target/compat/libtiff.so.6"),
             Path("target/reader-benchmark/tiff-4.7.1/libtiff/.libs/libtiff.a")]
    evidence = dict(cpu=cpu, machine=platform.machine(), seed=seed, minimum_batch_wall_ms=args.milliseconds,
                    rounds=args.rounds, source_sha256={str(p):sha(p) for p in files},
                    binary_sha256={engine:sha(path) for engine,path in binaries.items()}, records=records)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_bytes(gzip.compress((json.dumps(evidence, separators=(",", ":")) + "\n").encode(), mtime=0))

if __name__ == "__main__":
    main()
