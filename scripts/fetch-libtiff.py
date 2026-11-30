#!/usr/bin/env python3
"""Fetch the checksum-pinned libtiff source archive without building it."""
import hashlib
import json
import pathlib
import urllib.request

root = pathlib.Path(__file__).resolve().parents[1]
tools = root / ".tools"
tools.mkdir(exist_ok=True)
lock = json.loads((root / "toolchain-lock.json").read_text())
version = lock["libtiff"]
archive = tools / f"tiff-{version}.tar.gz"
if not archive.exists():
    temporary = archive.with_suffix(archive.suffix + ".partial")
    urllib.request.urlretrieve(
        f"https://download.osgeo.org/libtiff/tiff-{version}.tar.gz", temporary)
    temporary.replace(archive)
actual = hashlib.file_digest(archive.open("rb"), "sha256").hexdigest()
if actual != lock["libtiff_sha256"]:
    raise SystemExit(f"libtiff archive checksum mismatch: {actual}")
print(archive)
