#!/usr/bin/env python3
"""Frame the independent TIFF fixtures as C state-machine fuzz seeds."""
import hashlib
import pathlib
import struct
import sys

root = pathlib.Path(__file__).resolve().parents[2]
outputs = [pathlib.Path(arg) for arg in sys.argv[1:]]
if not outputs:
    raise SystemExit("usage: seed_corpus.py OUTPUT [OUTPUT ...]")
for output in outputs:
    output.mkdir(parents=True, exist_ok=True)

count = 0
for path in sorted((root / "tests/fixtures").glob("*.tif")):
    data = path.read_bytes()
    if not data or len(data) > 1 << 20:
        continue
    digest = hashlib.sha256(data).digest()
    actions = bytes(range(10)) + digest[:22]
    record = struct.pack("<I", len(data)) + data + actions
    name = hashlib.sha256(record).hexdigest()
    for output in outputs:
        (output / name).write_bytes(record)
    count += 1
print(f"C fuzz corpus: {count} framed TIFF fixtures in {len(outputs)} corpora")
