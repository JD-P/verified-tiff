#!/usr/bin/env python3
"""Compare fresh native WebP reads and require byte equality on all WebP fixtures."""
import argparse
import gzip
import hashlib
import json
import os
import platform
from pathlib import Path
import random
import statistics
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(exe, image, mode, ms, dump=None):
    args = [exe, image, mode, str(ms), "memory"]
    if dump is not None:
        args.append(dump)
    return json.loads(subprocess.check_output(args))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("before", "filter", "after", "scalar", "reference", "output"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--inputs", type=Path, default=ROOT / "target/reader-benchmark/inputs")
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--ms", type=int, default=300)
    args = parser.parse_args()
    if args.rounds < 1 or args.ms < 1:
        parser.error("--rounds and --ms must both be positive")
    cpu = min(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    engines = {name: getattr(args, name) for name in ("before", "filter", "after", "scalar", "reference")}
    rng = random.Random(31749)
    checks, times = [], []
    images = sorted(args.inputs.glob("webp-*.tif"))
    expected_images = {f"webp-{codec}{suffix}" for codec in ("lossy", "lossless")
                       for suffix in ("", "-opaque", "-texture", "-odd")}
    assert {image.stem for image in images} == expected_images, "Generate all eight WebP benchmark fixtures first"
    with tempfile.TemporaryDirectory() as td:
        dump = Path(td) / "pixels"
        for image in images:
            for mode in ("native", "rgba", "crop"):
                reference = run(engines["reference"], image, mode, 0, dump)
                expected = dump.read_bytes()
                for name, exe in engines.items():
                    if name != "reference":
                        measured = run(exe, image, mode, 0, dump)
                        assert dump.read_bytes() == expected, (name, image, mode)
                        assert measured["hash"] == reference["hash"]
                checks.append(dict(image=image.stem, mode=mode, input_sha256=digest(image),
                                   output_sha256=hashlib.sha256(expected).hexdigest(), bytes=len(expected)))
                if mode != "native" or not image.stem.startswith("webp-lossy"):
                    continue
                names = ["before", "filter", "after", "reference"]
                samples = {name: [] for name in names}
                for _ in range(args.rounds):
                    rng.shuffle(names)
                    for name in names:
                        result = run(engines[name], image, mode, args.ms)
                        assert result["hash"] == reference["hash"]
                        samples[name].append(result["ns_per_operation"] / 1e6)
                medians = {k: statistics.median(v) for k, v in samples.items()}
                times.append(dict(image=image.stem, mode=mode, ms=samples, median_ms=medians))
                print(image.name, {k: round(v, 3) for k, v in medians.items()}, flush=True)
    libraries = {}
    for name, exe in engines.items():
        linked = subprocess.check_output(["ldd", exe], text=True)
        match = next((line.split("=>")[1].split()[0] for line in linked.splitlines() if "libtiff.so" in line), None)
        libraries[name] = dict(executable_sha256=digest(exe), library_sha256=digest(Path(match)) if match else None)
    model = next((line.split(":", 1)[1].strip() for line in Path("/proc/cpuinfo").read_text().splitlines()
                  if line.startswith("model name")), platform.machine())
    output = dict(cpu=cpu, cpu_model=model, system=platform.platform(), clock="CLOCK_MONOTONIC", rounds=args.rounds, batch_ms=args.ms, libraries=libraries,
                  filter_control="baseline with just the VP8 deblocking source changes",
                  scalar_control="final reader with force-scalar, checked against every reference byte",
                  checks=checks, timings=times, harness_sha256=digest(Path(__file__)))
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_bytes(gzip.compress((json.dumps(output, indent=2) + "\n").encode(), mtime=0))


if __name__ == "__main__":
    main()
