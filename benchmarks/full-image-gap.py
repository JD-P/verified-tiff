#!/usr/bin/env python3
"""Measure the public readers against the release workloads on one CPU."""
import argparse
import datetime
import gzip
import hashlib
import json
import os
from pathlib import Path
import random
import statistics
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / 'docs/evidence/one-pass-x86/results.json.gz'
FRAMES = [('webp-lossy-texture', 'rgba'), ('original-lzw-single-strip.tiff', 'rgba'),
          ('jpeg-texture', 'native')]
CROP = ('large-strip-lzw', 'crop')


def sha(path):
    with Path(path).open('rb') as f:
        return hashlib.file_digest(f, 'sha256').hexdigest()


def distribution(values):
    q1, median, q3 = statistics.quantiles(values, method='inclusive')
    return dict(median=median, q1=q1, q3=q3)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('before', 'after', 'reference'):
        parser.add_argument('--' + name, required=True, type=Path)
        parser.add_argument('--' + name + '-defaults', type=Path)
    parser.add_argument('--all', action='store_true', help='include all 116 release workloads')
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--cpu', type=int, default=0)
    parser.add_argument('--rounds', type=int, default=15)
    parser.add_argument('--ms', type=int, default=200)
    parser.add_argument('--seed', type=int, default=72961)
    args = parser.parse_args()
    assert args.ms > 0 and args.rounds >= 2
    os.sched_setaffinity(0, {args.cpu})
    rng = random.Random(args.seed)
    release = json.load(gzip.open(FIXTURES))
    records = release['records']
    if not args.all:
        records = [r for r in records if r['group'] == 'main'
                   and (r['case']['name'], r['mode']) in [*FRAMES, CROP]]
        assert len(records) == 4
    engines = ('before', 'after', 'reference')
    inputs, binaries, samples, expected = {}, {}, {}, {}

    def invoke(i, engine, ms, dump=None):
        r = records[i]
        key = engine + ('_defaults' if r['group'] == 'defaults' else '')
        binary = getattr(args, key)
        if not binary:
            parser.error('missing --' + key.replace('_', '-'))
        binaries.setdefault(key, str(binary.resolve()))
        cmd = [binaries[key], r['case']['file'], r['mode'], str(ms), 'memory']
        if dump is not None:
            cmd.append(str(dump))
        sample = json.loads(subprocess.check_output(cmd, cwd=ROOT))
        golden = r['correctness']['libtiff' if engine == 'reference' else 'after']
        for field in ('bytes', 'hash'):
            assert sample[field] == golden[field], (i, engine, field, sample, golden)
        if dump is not None:
            assert sha(dump) == golden['sha256'], (i, engine)
        assert sample['seconds'] + 1e-6 >= ms / 1000
        return sample

    with tempfile.TemporaryDirectory() as tmp:
        for i, r in enumerate(records):
            c = r['case']
            if c['file'] not in inputs:
                inputs[c['file']] = sha(ROOT / c['file'])
                assert inputs[c['file']] == c['sha256']
            for e in engines:
                invoke(i, e, 0, Path(tmp) / 'pixels')
            expected[i] = {e: r['correctness']['libtiff' if e == 'reference' else 'after']['sha256']
                           for e in engines}
            samples[i] = {e: [] for e in engines}
    print(f'Checked complete outputs on {len(records)} workloads.', flush=True)
    orders = []
    for j in range(args.rounds):
        order = [(i, e) for i in range(len(records)) for e in engines]
        rng.shuffle(order)
        orders.append(order)
        for i, e in order:
            samples[i][e].append(invoke(i, e, args.ms))
        print(f'Finished round {j + 1}/{args.rounds}', flush=True)
    rows = []
    for i, r in enumerate(records):
        rows.append(dict(name=r['case']['name'], mode=r['mode'], group=r['group'],
                         file=r['case']['file'], output_sha256=expected[i], samples=samples[i],
                         ms={e: distribution([s['ns_per_operation'] / 1e6 for s in samples[i][e]])
                             for e in engines}))
    mix = [r for r in rows if r['group'] == 'main' and (r['name'], r['mode']) in FRAMES]
    assert len(mix) == 3
    totals = {e: [sum(r['samples'][e][j]['ns_per_operation'] for r in mix) / 1e6
                  for j in range(args.rounds)] for e in engines}
    share = [(b - a) / (b - c) for b, a, c in zip(totals['before'], totals['after'], totals['reference'])]
    summary = dict(ms={e: distribution(t) for e, t in totals.items()}, gap_removed=distribution(share))
    libraries = {}
    for e in ('before', 'after'):
        linkage = subprocess.check_output(['ldd', binaries[e]], text=True)
        path = next(line.split('=>', 1)[1].split()[0] for line in linkage.splitlines()
                    if line.lstrip().startswith('libtiff.so.6 => '))
        libraries[e] = sha(path)
    reference = release['metadata']
    reference_matches = {'reference': sha(binaries['reference']) == reference['binary_sha256']['libtiff']}
    if args.all:
        reference_matches['reference_defaults'] = (sha(binaries['reference_defaults']) ==
                                                   reference['binary_sha256']['libtiff-defaults'])
    cpu_model = next(line.split(':', 1)[1].strip() for line in Path('/proc/cpuinfo').read_text().splitlines()
                     if line.startswith('model name'))
    receipt = dict(reference_matches_release_binary=reference_matches, libraries_sha256=libraries, reference_release_sha256=sha(FIXTURES), cpu_model=cpu_model,
                   rounds=args.rounds, batch_ms=args.ms, seed=args.seed, cpu=args.cpu,
                   date=datetime.datetime.now(datetime.timezone.utc).isoformat(), host=os.uname().machine,
                   binaries_sha256={k: sha(p) for k, p in binaries.items()}, inputs_sha256=inputs,
                   driver_sha256=sha(__file__), orders=orders, records=rows, three_frames=summary)
    args.output.write_bytes(gzip.compress(json.dumps(receipt, separators=(',', ':')).encode(), mtime=0))
    print(json.dumps(summary, indent=2))
    for r in rows:
        if r['group'] == 'main' and (r['name'], r['mode']) in [*FRAMES, CROP]:
            print(r['name'], {e: round(r['ms'][e]['median'], 2) for e in engines})


if __name__ == '__main__':
    main()
