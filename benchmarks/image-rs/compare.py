#!/usr/bin/env python3
"""Compare direct native TIFF reads with a pinned image-rs build."""

import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import random
import statistics
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[2]
READER = ROOT / "target/reader-benchmark"
IMAGE = Path(__file__).resolve().parent / "target/release/image-rs-tiff-bench"
CASES = {
    "gray-none": "uncompressed",
    "rgb-none": "uncompressed",
    "gray-packbits": "packbits",
    "gray-lzw": "lzw",
    "rgb-lzw": "lzw",
    "noise-lzw": "lzw",
    "gray-deflate": "deflate",
    "rgb-deflate": "deflate",
    "noise-deflate": "deflate",
    "gray16-deflate-p2": "deflate",
    "jpeg-smooth": "jpeg",
    "jpeg-texture": "jpeg",
}


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cases", nargs="*", metavar="CASE")
    parser.add_argument("--baseline", type=Path, help="Directory with the baseline libtiff.so.6")
    parser.add_argument("--current", type=Path, default=ROOT / "target/compat")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--milliseconds", type=int, default=200)
    parser.add_argument("--cpu", type=int, default=max(os.sched_getaffinity(0)))
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    cases = list(dict.fromkeys(args.cases or CASES))
    if args.rounds < 1 or args.milliseconds < 1 or any(case not in CASES for case in cases):
        parser.error("use positive rounds and milliseconds and known fixture names")
    os.sched_setaffinity(0, {args.cpu})
    libraries = {"verified": args.current.resolve()}
    if args.baseline:
        libraries["before"] = args.baseline.resolve()
    versions = ["image", *libraries]
    order = random.Random(20261209)
    report = {
        "cpu": args.cpu,
        "host": next(line.split(":", 1)[1].strip() for line in Path("/proc/cpuinfo").read_text().splitlines()
                     if line.startswith("model name")),
        "rounds": args.rounds,
        "minimum_ms": args.milliseconds,
        "sha256": {"image": sha(IMAGE), "consumer": sha(READER / "verified"),
                   **{key: sha(path / "libtiff.so.6") for key, path in libraries.items()}},
        "records": {},
    }

    def run(key, source, ms, dump=None):
        if key == "image":
            command = [IMAGE, source, "direct", str(ms)]
            env = None
        else:
            command = [READER / "verified", source, "native", str(ms), "memory"]
            env = dict(os.environ, LD_LIBRARY_PATH=str(libraries[key]))
        if dump is not None:
            command.append(dump)
        return json.loads(subprocess.check_output(command, env=env, timeout=120))

    for case in cases:
        source = READER / "inputs" / (case + ".tif")
        samples = {key: [] for key in versions}
        with tempfile.TemporaryDirectory(prefix="vtiff-image-comparison-") as directory:
            dumps = {key: Path(directory) / (key + ".raw") for key in versions}
            preflight = {key: run(key, source, 0, dumps[key]) for key in versions}
            pixels = {key: dumps[key].read_bytes() for key in versions}
        assert len({(x["width"], x["height"], x["bytes"]) for x in preflight.values()}) == 1, case
        assert len({len(output) for output in pixels.values()}) == 1, case
        max_error = 0
        differing_bytes = 0
        if pixels["verified"] != pixels["image"]:
            assert case == "jpeg-texture", case
            for verified, image in zip(pixels["verified"], pixels["image"]):
                error = abs(verified - image)
                if error:
                    differing_bytes += 1
                    max_error = max(max_error, error)
            assert max_error <= 3, (case, max_error)
        if "before" in libraries:
            assert pixels["verified"] == pixels["before"], case
        for _ in range(args.rounds):
            shuffled = versions[:]
            order.shuffle(shuffled)
            for key in shuffled:
                sample = run(key, source, args.milliseconds)
                assert sample["hash"] == preflight[key]["hash"], (case, key)
                samples[key].append(sample)
        median = {key: statistics.median(x["ns_per_operation"] for x in rows) / 1e6
                  for key, rows in samples.items()}
        report["records"][case] = {"sha256": sha(source), "family": CASES[case],
                                    "preflight": preflight, "samples": samples, "median_ms": median,
                                    "max_channel_error": max_error, "differing_bytes": differing_bytes}
        print(case, " · ".join(f"{key} {ms:.3f} ms" for key, ms in median.items()), file=sys.stderr)
    subsets = {"all": cases}
    for family in dict.fromkeys(CASES[case] for case in cases):
        subsets[family] = [case for case in cases if CASES[case] == family]
    report["verified_over_image"] = {
        family: math.exp(statistics.mean(
            math.log(report["records"][case]["median_ms"]["verified"]
                     / report["records"][case]["median_ms"]["image"]) for case in subset))
        for family, subset in subsets.items()
    }
    payload = json.dumps(report, indent=2) + "\n"
    if args.output:
        args.output.write_text(payload)
    else:
        print(payload, end="")


if __name__ == "__main__":
    main()
