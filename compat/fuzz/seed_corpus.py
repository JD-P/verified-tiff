#!/usr/bin/env python3
"""Build independent raw seeds and pairwise typed-model conformance seeds."""
from __future__ import annotations

import argparse
import hashlib
import pathlib
import struct

from model_corpus import write_corpus

root = pathlib.Path(__file__).resolve().parents[2]
RAW_MAGIC = b"R"
LIMIT = 1 << 20


def fixture_paths() -> list[pathlib.Path]:
    paths = list((root / "tests/fixtures").glob("*.tif"))
    paths += list((root / "tests/upstream").glob("*.tif"))
    paths += list((root / "tests/upstream").glob("*.tiff"))
    return sorted(paths)


def independent_files() -> list[bytes]:
    seen: set[bytes] = set()
    result: list[bytes] = []
    for path in fixture_paths():
        data = path.read_bytes()
        if not data or len(data) > LIMIT:
            continue
        digest = hashlib.sha256(data).digest()
        if digest in seen:
            continue
        seen.add(digest)
        result.append(data)
    return result


def store(output: pathlib.Path, record: bytes) -> None:
    output.mkdir(parents=True, exist_ok=True)
    (output / hashlib.sha256(record).hexdigest()).write_bytes(record)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--abi", type=pathlib.Path, required=True)
    parser.add_argument("--conformance", type=pathlib.Path, required=True)
    args = parser.parse_args()
    files = independent_files()
    for data in files:
        digest = hashlib.sha256(data).digest()
        actions = bytes(range(10)) + digest[:22]
        store(args.abi, struct.pack("<I", len(data)) + data + actions)
        store(args.conformance, RAW_MAGIC + struct.pack("<I", len(data)) + data)
    profiles = write_corpus(args.conformance)
    print(f"C fuzz corpus: {len(files)} independent TIFFs; "
          f"{sum(profiles.values())} deterministic model recipes across "
          f"{len(profiles)} profiles")


if __name__ == "__main__":
    main()
