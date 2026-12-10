#!/usr/bin/env python3
"""Build and compare the bounded writer with pinned C libtiff."""
import argparse
import datetime
import hashlib
import json
import math
import os
import pathlib
import random
import statistics
import subprocess

ROOT = pathlib.Path(__file__).resolve().parents[1]
OUT = ROOT / "target/writer-benchmark"


def run(command, **kwargs):
    subprocess.run([str(value) for value in command], cwd=ROOT, check=True, **kwargs)


def build():
    OUT.mkdir(parents=True, exist_ok=True)
    source = ROOT / "benchmarks/writer.c"
    run(["bash", "scripts/build-compat.sh"])
    run(
        [
            os.environ.get("CC", "cc"),
            "-O3",
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-Icompat/include",
            source,
            "-Ltarget/compat",
            f"-Wl,-rpath,{ROOT / 'target/compat'}",
            "-ltiff",
            "-o",
            OUT / "verified",
        ]
    )
    libtool = ROOT / ".tools/tiff-4.7.1/libtool"
    if not libtool.exists():
        raise SystemExit("pinned libtiff is missing; run python3 scripts/bootstrap.py")
    run(
        [
            libtool,
            "--mode=link",
            "--tag=CC",
            os.environ.get("CC", "cc"),
            "-O3",
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-I.tools/tiff-4.7.1/libtiff",
            source,
            ".tools/tiff-4.7.1/libtiff/libtiff.la",
            "-o",
            OUT / "reference",
        ]
    )


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--rounds", type=int, default=7)
    parser.add_argument("--milliseconds", type=int, default=150)
    parser.add_argument("--cpu", type=int, default=min(os.sched_getaffinity(0)))
    args = parser.parse_args()
    if args.rounds < 1 or args.milliseconds < 1:
        parser.error("rounds and milliseconds must be positive")
    build()
    engines = {"verified": OUT / "verified", "libtiff": OUT / "reference"}
    cases = subprocess.check_output(
        [str(engines["verified"]), "--list"], text=True
    ).split()
    os.sched_setaffinity(0, {args.cpu})
    jobs = [
        (engine, case, round_)
        for round_ in range(args.rounds)
        for case in cases
        for engine in engines
    ]
    random.Random(0x575249544552).shuffle(jobs)
    records = []
    for number, (engine, case, round_) in enumerate(jobs, 1):
        output = subprocess.check_output(
            [str(engines[engine]), case, str(args.milliseconds)], text=True
        )
        row = json.loads(output)
        row.update(engine=engine, round=round_)
        records.append(row)
        print(
            f"{number:3}/{len(jobs)} {engine:8} {case:28} "
            f"{row['total_ns']/1e6:8.3f} ms",
            flush=True,
        )

    summary = []
    for case in cases:
        row = {"case": case}
        for engine in engines:
            values = [
                record
                for record in records
                if record["case"] == case and record["engine"] == engine
            ]
            for key in ["setup_ns", "writes_ns", "directory_ns", "close_ns", "total_ns"]:
                row[f"{engine}_{key}"] = statistics.median(
                    value[key] for value in values
                )
            row[f"{engine}_output_bytes"] = values[-1]["output_bytes"]
        row["ratio"] = row["verified_total_ns"] / row["libtiff_total_ns"]
        row["size_ratio"] = (
            row["verified_output_bytes"] / row["libtiff_output_bytes"]
        )
        summary.append(row)

    result = {
        "metadata": {
            "utc": datetime.datetime.now(datetime.timezone.utc).isoformat(),
            "commit": subprocess.check_output(
                ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
            ).strip(),
            "source_sha256": sha256(ROOT / "benchmarks/writer.c"),
            "cpu": args.cpu,
            "cpu_model": next(
                line.split(":", 1)[1].strip()
                for line in pathlib.Path("/proc/cpuinfo").read_text().splitlines()
                if line.startswith("model name")
            ),
            "rounds": args.rounds,
            "milliseconds_per_batch": args.milliseconds,
            "method": (
                "Fresh memory-backed handle; open, tags, writes, "
                "TIFFWriteDirectory and TIFFClose timed; payload generation "
                "and result digest excluded."
            ),
            "binary_sha256": {name: sha256(path) for name, path in engines.items()},
            "verified_library_sha256": sha256(ROOT / "target/compat/libtiff.so.6"),
            "reference_library_sha256": sha256(
                ROOT / ".tools/tiff-4.7.1/libtiff/.libs/libtiff.a"
            ),
        },
        "records": records,
        "summary": summary,
        "geometric_mean_ratio": math.exp(
            statistics.mean(math.log(row["ratio"]) for row in summary)
        ),
    }
    (OUT / "results.json").write_text(json.dumps(result, indent=2) + "\n")
    print("\ncase                           verified ms  libtiff ms   ratio  size ratio")
    for row in summary:
        print(
            f"{row['case']:30} {row['verified_total_ns']/1e6:11.3f} "
            f"{row['libtiff_total_ns']/1e6:11.3f} {row['ratio']:7.3f}x "
            f"{row['size_ratio']:9.3f}x"
        )
    print(f"geometric mean: {result['geometric_mean_ratio']:.3f}x")


if __name__ == "__main__":
    main()
