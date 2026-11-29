#!/usr/bin/env python3
"""Print the complete measured baseline/final comparison as Markdown."""
import argparse
import hashlib
import json
import math
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[1]
ENGINES = ['before', 'after', 'libtiff']
DECODE = ['native', 'scan', 'rgba', 'crop']


def gm(values):
    assert values and all(math.isfinite(v) and v > 0 for v in values)
    return math.exp(sum(map(math.log, values)) / len(values))


def table(headers, rows):
    def escape(value):
        return str(value).replace('|', '\\|').replace('\n', ' ')
    return '\n'.join([
        '| ' + ' | '.join(headers) + ' |',
        '| ' + ' | '.join(['---'] * len(headers)) + ' |',
        *['| ' + ' | '.join(map(escape, row)) + ' |' for row in rows],
    ])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--results', type=pathlib.Path,
                        default=ROOT / 'target/run-optimization/results.json')
    args = parser.parse_args()
    raw = args.results.read_bytes()
    data = json.loads(raw)
    records, meta = data['records'], data['metadata']
    assert len(records) == 116
    assert len({(r['group'], r['case']['name'], r['mode']) for r in records}) == 116
    assert {g: sum(r['group'] == g for r in records) for g in ['main', 'layout', 'defaults']} == {
        'main': 102, 'layout': 8, 'defaults': 6}
    for r in records:
        assert r['correctness']['before'] == r['correctness']['after']
        for engine in ENGINES:
            median = r['statistics'][engine]['median_ms']
            assert math.isfinite(median) and median > 0
            assert len(r['samples'][engine]) == meta['rounds']
            assert len(r['memory_samples'][engine]) == 3
        assert math.isclose(r['speedup'], r['statistics']['before']['median_ms'] / r['statistics']['after']['median_ms'])
        assert math.isclose(r['vs_libtiff'], r['statistics']['after']['median_ms'] / r['statistics']['libtiff']['median_ms'])
        assert r['difference']['max_channel_error'] == 0 or (
            r['case'].get('jpeg') and r['difference']['max_channel_error'] <= 3)
    decode = [r for r in records if r['mode'] in DECODE]
    main_decode = [r for r in decode if r['group'] == 'main']
    assert len(main_decode) == 95 and len(decode) == 106
    exact = sum(r['difference']['max_channel_error'] == 0 for r in records)
    max_error = max(r['difference']['max_channel_error'] for r in records)
    print('# Run optimization measurements\n')
    print(f"Measured {meta['utc']} on {meta['cpu_model']} (CPU {meta['cpu']}). "
          f"Each workload used {meta['rounds']} shuffled serial batches of at least "
          f"{meta['milliseconds']:g} ms per implementation.\n")
    print(f'All 116 recorded before/after comparisons are byte-exact, including JPEG. '
          f'{exact} outputs match libtiff exactly. The maximum absolute channel '
          f'difference from libtiff is {max_error}.\n')
    print('Baseline/final above one means the final reader is faster. Final/libtiff '
          'above one means the final reader is slower than libtiff. Aggregates are '
          'geometric means of per-workload ratios.\n')
    groups = [('Main decode operations', main_decode), ('All decode operations', decode),
              ('All workloads', records)]
    print(table(['Population', 'Count', 'Baseline/final', 'Final/libtiff'], [
        [name, len(rs), f"{gm([r['speedup'] for r in rs]):.3f}×",
         f"{gm([r['vs_libtiff'] for r in rs]):.3f}×"] for name, rs in groups]))
    print('\n## Main suite by operation\n')
    modes = sorted({r['mode'] for r in records if r['group'] == 'main'})
    rows = []
    for mode in modes:
        rs = [r for r in records if r['group'] == 'main' and r['mode'] == mode]
        rows.append([mode, len(rs), f"{gm([r['speedup'] for r in rs]):.3f}×",
                     f"{gm([r['vs_libtiff'] for r in rs]):.3f}×"])
    print(table(['Operation', 'Count', 'Baseline/final', 'Final/libtiff'], rows))
    print('\n## All workloads\n\nTimes are median milliseconds per operation.\n')
    print(table(['Group', 'Fixture', 'Task', 'Baseline ms', 'Final ms', 'libtiff ms',
                 'Baseline/final', 'Final/libtiff'], [
        [r['group'], r['case']['name'], r['mode'],
         *[f"{r['statistics'][e]['median_ms']:.6g}" for e in ENGINES],
         f"{r['speedup']:.3f}×", f"{r['vs_libtiff']:.3f}×"] for r in records]))
    regressions = [r for r in records if r['speedup'] < 1/1.1]
    print(f'\n## Slowdowns above 10% ({len(regressions)})\n')
    print(table(['Group', 'Fixture', 'Task', 'Final/baseline'], [
        [r['group'], r['case']['name'], r['mode'], f"{1/r['speedup']:.3f}×"]
        for r in regressions]) if regressions else 'None in this run.')
    growth = [(r, r['statistics']['after']['median_rss_mib'] -
               r['statistics']['before']['median_rss_mib']) for r in records]
    growth = [(r, delta) for r, delta in growth if delta > 0.5]
    print(f'\n## Peak RSS growth above 0.5 MiB ({len(growth)})\n')
    print(table(['Group', 'Fixture', 'Task', 'Increase MiB'], [
        [r['group'], r['case']['name'], r['mode'], f'{delta:.3f}'] for r, delta in growth])
        if growth else 'None in this run.')
    print('\nRSS is the median of three separate file-backed process samples, including '
          'caller buffers. Timing uses fresh handles and warm memory callbacks. Input '
          'loading, caller output allocation, hashing and process startup are outside the timer. '
          'Large partial compressed reads retain validation-before-exposure, so their '
          'first-row work differs from libtiff. No OJPEG or SGILog/LogLuv timing is included.\n')
    print(f"The results SHA-256 is `{hashlib.sha256(raw).hexdigest()}`.\n\n"
          f"The full-proof receipt SHA-256 is `{meta['proof_sha256']}`.")


if __name__ == '__main__':
    main()
