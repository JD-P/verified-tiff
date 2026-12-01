#!/usr/bin/env python3
"""Deterministic pairwise corpus for the typed TIFF AST mutator.

Each profile contains only combinations that the C serializer normalizes into
a legal TIFF representation.  Coverage is pairwise within a profile, not
across incompatible profiles (for example, JPEG is never crossed with planar
separate or a floating-point predictor).
"""
from __future__ import annotations

import hashlib
import heapq
import itertools
import json
import pathlib
from typing import Iterable

MODEL_MAGIC = 0x4D
MODEL_VERSION = 1
MODEL_SIZE = 32
SURVEY_PATH = pathlib.Path(__file__).with_name("feature-survey.json")

OFFSETS = {
    "profile": 2,
    "container": 3,
    "layout": 4,
    "codec": 5,
    "bits": 6,
    "format": 7,
    "samples": 8,
    "photometric": 9,
    "planar": 10,
    "predictor": 11,
    "fill": 12,
    "orientation": 13,
    "alpha": 14,
    "width": 15,
    "height": 16,
    "block": 17,
    "directories": 18,
    "fax": 19,
    "subsampling": 20,
    "quality": 21,
    "webp": 22,
    "lerc": 23,
    "pattern": 24,
    "metadata": 25,
    "seed": 26,
}

COMMON = {
    "container": range(4),       # Classic/BigTIFF x little/big endian
    "layout": range(2),          # strips/tiles
    "orientation": range(8),
    "width": range(4),
    "height": range(4),
    "block": range(4),
    "directories": range(4),    # single/main chain/SubIFD/SubIFD+main
    "metadata": range(8),        # strings, resolution and ICC independently
}


def axes(**special: Iterable[int]) -> dict[str, tuple[int, ...]]:
    result = {name: tuple(values) for name, values in COMMON.items()}
    result.update({name: tuple(values) for name, values in special.items()})
    return result


PROFILES: dict[str, tuple[int, dict[str, tuple[int, ...]]]] = {
    "generic_integer": (0, axes(codec=range(6), bits=range(64),
                                format=range(3), samples=range(64),
                                photometric=range(3), planar=range(2),
                                fill=range(2), pattern=range(4))),
    "horizontal_predictor": (1, axes(codec=range(4), bits=range(4),
                                      format=range(3), samples=range(64),
                                      photometric=range(3),
                                      planar=range(2), fill=range(2))),
    "floating_predictor": (2, axes(codec=range(4), bits=range(4),
                                    samples=range(64), photometric=range(3),
                                    planar=range(2), fill=range(2))),
    "palette": (3, axes(codec=range(6), bits=range(4), fill=range(2),
                         pattern=range(4))),
    "alpha": (4, axes(codec=range(6), bits=range(5), samples=range(2),
                       planar=range(2), predictor=range(2), fill=range(2),
                       alpha=range(2))),
    "group3_fax": (5, axes(photometric=range(2), fill=range(2), fax=range(4))),
    "group4_fax": (6, axes(photometric=range(2), fill=range(2))),
    "jpeg": (7, axes(samples=range(2), subsampling=range(6), quality=range(7),
                      pattern=range(4))),
    "webp": (8, axes(samples=range(2), alpha=range(2), webp=range(2),
                      predictor=range(2), quality=range(5), pattern=range(4))),
    "lerc": (9, axes(format=range(8), samples=range(3), alpha=range(2),
                      photometric=range(3), planar=range(2), lerc=range(3),
                      quality=range(3), pattern=range(4))),
    "logluv": (10, axes(pattern=range(4))),
    "complex": (11, axes(codec=range(6), bits=range(3), format=range(2),
                          samples=range(64), photometric=range(3),
                          planar=range(2), fill=range(2))),
    "floating_transport": (12, axes(codec=range(6), bits=range(4),
                                     samples=range(64), photometric=range(3),
                                     planar=range(2), fill=range(2))),
    "lerc_depth": (13, axes(format=range(8), samples=range(64),
                             photometric=range(3), planar=range(2),
                             lerc=range(3), quality=range(3),
                             pattern=range(4), width=(3,), height=(3,))),
    "ccitt_rle": (14, axes(photometric=range(2), fill=range(2),
                            pattern=range(4))),
    "presentation_photometric": (15, axes(codec=range(6), bits=range(2),
                                            photometric=range(2),
                                            planar=range(2), fill=range(2),
                                            pattern=range(4))),
    "subsampled_ycbcr": (16, axes(codec=range(5), subsampling=range(9),
                                    fill=range(2), pattern=range(4))),
}


def pairs(row: tuple[int, ...]) -> set[tuple[int, int, int, int]]:
    return {(i, row[i], j, row[j]) for i in range(len(row))
            for j in range(i + 1, len(row))}


def pairwise_rows(domain: dict[str, tuple[int, ...]]) -> list[dict[str, int]]:
    """Greedy set cover over candidates that explicitly witness every pair."""
    names = tuple(domain)
    values = tuple(domain[name] for name in names)
    defaults = [axis[0] for axis in values]
    candidates: set[tuple[int, ...]] = set()
    sequence = 0
    for i in range(len(names)):
        for j in range(i + 1, len(names)):
            for left, right in itertools.product(values[i], values[j]):
                row = list(defaults)
                row[i], row[j] = left, right
                for k, axis in enumerate(values):
                    if k not in (i, j):
                        row[k] = axis[(sequence + 3 * k) % len(axis)]
                candidates.add(tuple(row))
                sequence += 1
    universe = {(i, left, j, right)
                for i in range(len(names))
                for j in range(i + 1, len(names))
                for left in values[i]
                for right in values[j]}
    coverage = {row: pairs(row) for row in candidates}
    selected: list[tuple[int, ...]] = []
    heap = [(-len(covered), row) for row, covered in coverage.items()]
    heapq.heapify(heap)
    while universe:
        while heap:
            negative_score, best = heapq.heappop(heap)
            if best not in coverage:
                continue
            useful = coverage[best] & universe
            if -negative_score != len(useful):
                heapq.heappush(heap, (-len(useful), best))
                continue
            coverage.pop(best)
            break
        else:
            raise AssertionError("pairwise generator exhausted candidates")
        if not useful:
            raise AssertionError("pairwise generator made no progress")
        selected.append(best)
        universe -= useful
    return [dict(zip(names, row)) for row in selected]


def recipe(profile: int, values: dict[str, int], sequence: int) -> bytes:
    output = bytearray(MODEL_SIZE)
    output[0] = MODEL_MAGIC
    output[1] = MODEL_VERSION
    output[OFFSETS["profile"]] = profile
    for name, value in values.items():
        output[OFFSETS[name]] = value
    output[OFFSETS["seed"]] = sequence & 0xFF
    return bytes(output)


def recipes() -> list[tuple[str, bytes]]:
    output: list[tuple[str, bytes]] = []
    for name, (profile, domain) in PROFILES.items():
        for sequence, row in enumerate(pairwise_rows(domain)):
            output.append((name, recipe(profile, row, sequence)))
    # Four uncompressed, tiled complex-int pages with 62 128-bit samples cross
    # the old 4 MiB serializer boundary.  Keep the exact normalized shape in
    # the replay corpus so the generator's file cap cannot silently truncate
    # structured fuzzing again.
    output.append(("complex", recipe(11, {
        "container": 1, "layout": 1, "codec": 0, "bits": 2,
        "format": 0, "samples": 61, "photometric": 0, "planar": 0,
        "fill": 1, "orientation": 7, "width": 2, "height": 2,
        "block": 0, "directories": 3, "pattern": 128, "metadata": 6,
    }, 235)))
    validate(output)
    return output


def validate(records: list[tuple[str, bytes]]) -> None:
    survey = json.loads(SURVEY_PATH.read_text())
    surveyed = {item["name"]: item["id"]
                for item in survey["generated_profiles"]}
    configured = {name: profile for name, (profile, _) in PROFILES.items()}
    if surveyed != configured:
        raise AssertionError("feature-survey generated profiles do not match "
                             f"the corpus generator: {surveyed!r} != "
                             f"{configured!r}")
    rejected = survey["deliberately_rejected_classes"]
    required_rejection_fields = {"id", "class", "reason", "conformance"}
    reject_ids = [item.get("id") for item in rejected]
    incomplete = [
        item.get("id", "<missing-id>")
        for item in rejected
        if not required_rejection_fields.issubset(item)
        or any(not isinstance(item[field], str) or not item[field].strip()
               for field in required_rejection_fields)
        or not ("not a conformance failure" in item["conformance"]
                or "outside the differential read target"
                in item["conformance"])
    ]
    if (not rejected or len(reject_ids) != len(set(reject_ids))
            or incomplete):
        raise AssertionError("feature-survey deliberate rejection classes "
                             f"are incomplete: {incomplete!r}")
    by_name: dict[str, list[bytes]] = {}
    for name, data in records:
        assert len(data) == MODEL_SIZE
        assert data[:2] == bytes((MODEL_MAGIC, MODEL_VERSION))
        by_name.setdefault(name, []).append(data)
    for name, (profile, domain) in PROFILES.items():
        actual = by_name[name]
        assert all(row[OFFSETS["profile"]] == profile for row in actual)
        names = tuple(domain)
        for left in range(len(names)):
            for right in range(left + 1, len(names)):
                expected = set(itertools.product(domain[names[left]],
                                                 domain[names[right]]))
                seen = {(row[OFFSETS[names[left]]], row[OFFSETS[names[right]]])
                        for row in actual}
                missing = expected - seen
                if missing:
                    raise AssertionError(f"{name}: missing {names[left]} x "
                                         f"{names[right]} pairs: {missing}")


def write_corpus(output: pathlib.Path) -> dict[str, int]:
    output.mkdir(parents=True, exist_ok=True)
    counts: dict[str, int] = {}
    for profile, data in recipes():
        digest = hashlib.sha256(data).hexdigest()
        (output / digest).write_bytes(data)
        counts[profile] = counts.get(profile, 0) + 1
    return counts


def main() -> None:
    import argparse
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=pathlib.Path, nargs="?")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    records = recipes()
    if args.output:
        counts = write_corpus(args.output)
    else:
        counts = {name: sum(record_name == name for record_name, _ in records)
                  for name in PROFILES}
    print(json.dumps({"recipes": len(records), "profiles": counts,
                      "pairwise": True}, sort_keys=True))
    if not args.check and not args.output:
        parser.error("provide OUTPUT or --check")


if __name__ == "__main__":
    main()
