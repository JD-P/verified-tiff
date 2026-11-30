#!/usr/bin/env python3
"""Rank the recorded LERC/fax-parity measurements, without rebenchmarking."""
import csv
import gzip
import hashlib
import json
import math
import pathlib

ROOT = pathlib.Path.cwd()
OUT = ROOT / 'target/lerc-fax-parity'
OUT.mkdir(parents=True, exist_ok=True)
SOURCE = OUT / 'release.json.gz'
data = json.load(gzip.open(SOURCE, 'rt'))


def family(name):
    if 'lerc' in name:
        return 'LERC'
    if 'jpeg' in name:
        return 'JPEG'
    if 'fax' in name:
        return 'Fax'
    if name.startswith('webp'):
        return 'WebP'
    if name.startswith(('float', 'complex')):
        return 'Float/complex predictors'
    for codec in ('lzw', 'deflate', 'zstd'):
        if codec in name:
            return codec.upper() if codec == 'lzw' else codec.capitalize()
    return 'Other'


def geomean(values):
    values = list(values)
    return math.exp(sum(math.log(x) for x in values) / len(values))


rows = []
for record in data['records']:
    if record['group'] != 'main' or record['mode'] not in ('native', 'scan', 'rgba', 'crop'):
        continue
    verified = record['ms']['after']['median']
    c = record['ms']['reference']['median']
    rows.append(dict(fixture=record['name'], operation=record['mode'],
                     family=family(record['name']), verified_ms=verified, c_ms=c,
                     verified_over_c=verified/c, excess_ms=verified-c))
assert len(rows) == 95
rows.sort(key=lambda r: r['verified_over_c'], reverse=True)
with (OUT / 'ranked.csv').open('w', newline='') as stream:
    writer = csv.DictWriter(stream, fieldnames=list(rows[0]), lineterminator='\n')
    writer.writeheader()
    writer.writerows(rows)


def at_parity(families):
    return geomean(min(1, r['verified_over_c']) if r['family'] in families
                   else r['verified_over_c'] for r in rows)


groups = []
for label in sorted({r['family'] for r in rows}):
    selected = [r for r in rows if r['family'] == label]
    groups.append(dict(family=label, count=len(selected),
                       geomean_over_c=geomean(r['verified_over_c'] for r in selected),
                       slower_than_c=sum(r['verified_over_c'] > 1 for r in selected),
                       more_than_ten_percent_slower=sum(r['verified_over_c'] > 1.1 for r in selected),
                       overall_if_slower_cases_at_parity=at_parity({label})))
summary = dict(implementation='Source hashes in verification-summary.json and validation.json',
               source='release.json.gz',
               source_sha256=hashlib.sha256(SOURCE.read_bytes()).hexdigest(),
               count=len(rows), geomean_over_c=geomean(r['verified_over_c'] for r in rows),
               slower_than_c=sum(r['verified_over_c'] > 1 for r in rows),
               more_than_ten_percent_slower=sum(r['verified_over_c'] > 1.1 for r in rows),
               family_assignment='First match: LERC, JPEG, fax, WebP, float/complex, LZW, Deflate, Zstd, other.',
               groups=groups,
               counterfactual_note='Replace only ratios above one in the selected families with one. Equal-weight benchmark calculation, not an application speedup prediction.',
               counterfactuals={'JPEG': at_parity({'JPEG'}),
                                'LZW': at_parity({'LZW'}),
                                'JPEG_LZW_and_predictors': at_parity({'JPEG', 'LZW', 'Float/complex predictors'})})
(OUT / 'remaining-summary.json').write_text(json.dumps(summary, indent=2) + '\n')
print(json.dumps({k: v for k, v in summary.items() if k not in ('groups',)}, indent=2))
