#!/usr/bin/env python3
"""Compare the frozen local baseline, current reader and pinned libtiff on this host.

Uses the unchanged reader.c consumer, the complete original workload matrix,
eight RGB strip-height diagnostics, and six default-strip-chopping checks. Before/after
outputs must agree byte-for-byte, including JPEG. Run after the full proof gate
and builds, with no concurrent CPU-heavy work. This script never edits codecs.
"""
import argparse, datetime, hashlib, json, os, pathlib, random, statistics, subprocess

ROOT = pathlib.Path(__file__).resolve().parents[1]
OUT = ROOT / 'target/run-optimization'
READER = ROOT / 'target/reader-benchmark'

def sha(p):
    return hashlib.sha256(pathlib.Path(p).read_bytes()).hexdigest()

def checkpoint(path, value):
    """Publish a complete, durable receipt without truncating the previous one."""
    temporary = path.with_name(path.name + '.tmp')
    with temporary.open('w') as stream:
        stream.write(json.dumps(value, indent=2) + '\n')
        stream.flush()
        os.fsync(stream.fileno())
    os.replace(temporary, path)
    directory = os.open(path.parent, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(directory)
    finally:
        os.close(directory)

def cmd(args):
    return subprocess.run(list(map(str, args)), capture_output=True, text=True,
                          check=True, timeout=300).stdout

def check_proof(root, proof):
    assert proof['success'] and proof['is-verifying-entire-crate'] and proof['errors'] == 0
    for name, digest in proof['core_sources_sha256'].items():
        assert sha(root / name) == digest, name
    for boundary in ['trusted_float', 'trusted_simd']:
        for name, digest in proof[boundary]['source_sha256'].items():
            assert sha(root / name) == digest, name

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--rounds', type=int, default=7)
    parser.add_argument('--milliseconds', type=float, default=100)
    parser.add_argument('--resume', action='store_true')
    parser.add_argument('--baseline-root',type=pathlib.Path,default=ROOT/'target/performance-baseline')
    parser.add_argument('--validate-only',action='store_true')
    args = parser.parse_args()
    assert args.rounds >= 2 and args.milliseconds > 0
    proof = json.loads((ROOT / 'target/verification-summary.json').read_text())
    check_proof(ROOT, proof)
    OUT.mkdir(exist_ok=True)
    # Rebuild before measuring, and tie the library to the verified inputs.
    source = {str(p.relative_to(ROOT)): sha(p) for d in ['src', 'compat', 'trusted-float', 'trusted-simd']
              for p in sorted((ROOT/d).rglob('*')) if p.is_file() and p.suffix in ['.rs','.c','.h','.inc']}
    config = {name:sha(ROOT/name) for name in ['Cargo.toml','Cargo.lock','rust-toolchain.toml',
              'toolchain-lock.json','scripts/build-compat.sh','scripts/env.sh']}
    build_log = OUT/'build-after.log'
    with build_log.open('w') as log:
        subprocess.run(['bash','scripts/build-compat.sh'], cwd=ROOT,
                       env=dict(os.environ,CARGO_BUILD_JOBS='1'), stdout=log,stderr=subprocess.STDOUT,check=True)
    check_proof(ROOT, proof)
    for name,digest in (source | config).items():assert sha(ROOT/name)==digest,name
    after_receipt=dict(source_sha256=source,config_sha256=config,
        library_sha256=sha(ROOT/'target/compat/libtiff.so.6'),build_log_sha256=sha(build_log),
        proof_sha256=sha(ROOT/'target/verification-summary.json'))
    checkpoint(OUT/'after-build-receipt.json', after_receipt)
    baseline=args.baseline_root.resolve();receipt=json.loads((baseline/'build-receipt.json').read_text())
    library=baseline/'target/compat/libtiff.so.6'
    assert sha(library)==receipt['library_sha256']
    for name,digest in receipt['sources_sha256'].items():assert sha(baseline/name)==digest,name
    baseline_proof=json.loads((baseline/'verification-summary.json').read_text())
    check_proof(baseline, baseline_proof)
    engines={'before':OUT/'before','after':OUT/'after','libtiff':READER/'reference'}
    flags=['cc','-std=c11','-O3','-g','-Wall','-Wextra','-Werror']
    for name,lib in [('before',library.parent),('after',ROOT/'target/compat')]:
        cmd(flags+['-DVERIFIED_ADAPTER','-I'+str(ROOT/'compat/include'),ROOT/'benchmarks/reader.c',
            '-L'+str(lib),'-Wl,-rpath,'+str(lib),'-ltiff','-o',engines[name]])
    text = (ROOT / 'benchmarks/reader.c').read_text()
    needle = '?"rmOc":"rmc"'
    assert text.count(needle) == 1
    derived = OUT / 'reader-defaults.c'
    derived.write_text(text.replace(needle, '?"rmOc":"rm"'))
    defaults = {e: OUT/(e+'-defaults') for e in engines}
    for e, lib in [('before', library.parent), ('after', ROOT/'target/compat')]:
        cmd(flags + ['-DVERIFIED_ADAPTER', '-I'+str(ROOT/'compat/include'), derived,
                     '-L'+str(lib), '-Wl,-rpath,'+str(lib), '-ltiff', '-o', defaults[e]])
    ref = READER/'tiff-4.7.1'
    cmd([ref/'libtool', '--mode=link', '--tag=CC'] + flags +
        ['-I'+str(ref/'libtiff'), derived, ref/'libtiff/libtiff.la',
         '-Wl,-rpath,'+str(ROOT/'target/lerc-reference'),
         '-Wl,-rpath,'+str(ROOT/'target/zstd-reference/lib'), '-o', defaults['libtiff']])
    cases = json.loads((READER/'inputs.json').read_text())
    # Retain the old WebP crop cases, additional LERC word cases, layout and
    # strip-chopping diagnostics. Reporting never drops slow workloads.
    for case in cases:
        if case['name'] in ['webp-lossy','webp-lossless'] and 'crop' not in case['modes']:case['modes'].append('crop')
    def generated(name,label,parameters,modes):
        path=READER/'inputs'/(name+'.tif');cmd([READER/'encode',path,*parameters])
        cases.append(dict(name=name,label=label,file=str(path.relative_to(ROOT)),sha256=sha(path),bytes=path.stat().st_size,modes=modes))
    for lossless,kind in [(0,'lossy'),(1,'lossless')]:
        for label,w,h,ch,noise,tiled in [('opaque',1024,1024,3,0,0),('texture',1024,1024,4,1,1),('odd',257,259,4,0,0)]:
            generated('webp-'+kind+'-'+label,'WebP '+kind+' '+label,[50001,8,ch,noise,tiled,1,w,h,h if label=='odd' else 64,1,2,0,lossless],['native','rgba','crop'])
    for name,bits,fmt,tiled in [('lerc-float64-tiled',64,3,1),('lerc-uint16-tiled',16,1,1),('lerc-int16-tiled',16,2,1),('lerc-float32-strips',32,3,0)]:
        generated(name,name,[34887,bits,1,0,tiled,1,1024,1024,128,fmt,1,0,1],['native'])
    work = [(c, m, 'main') for c in cases for m in c['modes']]
    for rows in [16, 32, 64, 256]:
        path = READER/'inputs'/('layout-rgb-deflate-'+str(rows)+'.tif')
        cmd([READER/'encode', path, 8, 8, 3, 0, 0, 1, 1024, 1024, rows, 1, 2, 0, 1])
        c = dict(name='layout-rgb-deflate-'+str(rows), label=f'RGB Deflate, {rows} rows/strip',
                 file=str(path.relative_to(ROOT)), sha256=sha(path), bytes=path.stat().st_size,
                 rows_per_strip=rows, decoded_strip_kib=rows*3)
        work.extend((c, m, 'layout') for m in ['native', 'crop'])
    work.extend((c, m, 'defaults') for c in cases if c['name'].startswith('large-strip-')
                for m in ['firstrow', 'crop'])
    cpu = min(os.sched_getaffinity(0)); os.sched_setaffinity(0, {cpu})
    policy = pathlib.Path('/sys/devices/system/cpu')/f'cpu{cpu}'/'cpufreq'
    cpu_policy = {name:(policy/name).read_text().strip() for name in
                  ['scaling_governor','scaling_min_freq','scaling_max_freq','scaling_cur_freq'] if (policy/name).exists()}
    meta = dict(utc=datetime.datetime.now(datetime.timezone.utc).isoformat(), cpu=cpu,
        cpu_policy=cpu_policy,
        cpu_model=next((l.split(':',1)[1].strip() for l in pathlib.Path('/proc/cpuinfo').read_text().splitlines() if l.startswith(('model name','Hardware'))),os.uname().machine),
        uname=cmd(['uname','-a']).strip(), cc=cmd(['cc','--version']).splitlines()[0],
        rounds=args.rounds, milliseconds=args.milliseconds, seed=20261020,
        versions={e:cmd([exe,'--version']).strip() for e,exe in engines.items()},
        timing_io='memory callbacks; fresh handle; no mmap; load/allocation/hash excluded',
        rss_io='three separate file-backed processes; process VmHWM including output buffer',
        strip_chopping='disabled except defaults group', jpeg_simd=False,
        reference_cflags=next(line for line in (ref/'libtiff/Makefile').read_text().splitlines() if line.startswith('CFLAGS = ')),
        reference_fp_policy='Separate multiply/add operations; pinned test references use -ffp-contract=off.',
        proof_sha256=sha(ROOT/'target/verification-summary.json'),
        baseline_receipt=receipt,baseline_proof_sha256=sha(baseline/'verification-summary.json'), source_sha256=source,
        after_receipt=after_receipt,
        benchmark_sha256={str(p.relative_to(ROOT)):sha(p) for p in
                          [ROOT/'benchmarks/reader.c', ROOT/'benchmarks/reader-encode.c', pathlib.Path(__file__),
                           ROOT/'benchmarks/prepare-reader.py',ROOT/'benchmarks/build-reader.sh',ROOT/'benchmarks/run-optimization-report.py',
                           ROOT/'scripts/lerc-dependency.py',ROOT/'scripts/upstream.py']},
        binary_sha256={e:sha(p) for e,p in engines.items()} | {e+'-defaults':sha(p) for e,p in defaults.items()} |
            {'before-library':sha(library), 'after-library':sha(ROOT/'target/compat/libtiff.so.6'),
             'reference-library':sha(ref/'libtiff/.libs/libtiff.a')},
        codec_library_sha256={str(p.relative_to(ROOT)):sha(p) for p in [ROOT/'.tools/jpeg/lib/libjpeg.a',
             ROOT/'.tools/webp/lib/libwebp.a', ROOT/'target/lerc-reference/libLerc.so', ROOT/'target/zstd-reference/lib/libzstd.so']},
        reference_config_sha256=sha(ref/'libtiff/tif_config.h'),
        reference_linkage=cmd(['ldd',engines['libtiff']]).strip(),
        adapter_linkage=cmd(['ldd',ROOT/'target/compat/libtiff.so.6']).strip(),
        toolchain=json.loads((ROOT/'toolchain-lock.json').read_text()))
    dest=OUT/('preflight.json' if args.validate_only else 'results.json');records=[]
    if args.resume and dest.exists():
        previous = json.loads(dest.read_text())
        for key in ['rounds','milliseconds','cpu','source_sha256','benchmark_sha256','binary_sha256','proof_sha256',
                    'codec_library_sha256','reference_config_sha256','reference_cflags','toolchain']:
            assert previous['metadata'][key] == meta[key], key
        records = previous['records']; meta = previous['metadata']
        planned = {(c['name'], m, g): c for c, m, g in work}
        assert len({(r['case']['name'], r['mode'], r['group']) for r in records}) == len(records)
        for r in records:
            key = (r['case']['name'], r['mode'], r['group'])
            assert r['case'] == planned[key], key
            assert sha(ROOT/r['case']['file']) == r['case']['sha256'], key
    done = {(r['case']['name'],r['mode'],r['group']) for r in records}
    for case, mode, group in work:
        key = (case['name'], mode, group)
        if key in done: continue
        assert sha(ROOT/case['file']) == case['sha256']
        binaries = defaults if group == 'defaults' else engines
        def run(e, ms, io='memory', dump=None):
            return json.loads(cmd([binaries[e],ROOT/case['file'],mode,ms,io]+([dump] if dump else [])))
        checks = {}; raw = {}
        r = dict(case=case,mode=mode,group=group,correctness={},samples={e:[] for e in engines},memory_samples={e:[] for e in engines})
        for e in engines:
            path = OUT/(e+'.bin'); checks[e] = run(e,0,dump=path); raw[e] = path.read_bytes()
            r['correctness'][e] = dict(sha256=sha(path),hash=checks[e]['hash'],bytes=len(raw[e]))
        assert raw['before'] == raw['after'], (key,'before/after output changed')
        assert len(raw['after']) == len(raw['libtiff']), (key,'length')
        if raw['after'] != raw['libtiff']:
            diff=[abs(a-b) for a,b in zip(raw['after'],raw['libtiff'])]
            r['difference']=dict(max_channel_error=max(diff),mean_channel_error=sum(diff)/len(diff))
            assert case.get('jpeg') and max(diff)<=3,(key,r['difference'])
        else: r['difference'] = dict(max_channel_error=0,mean_channel_error=0)
        # Per-workload seed keeps order reproducible even after resuming.
        rng = random.Random(str(meta['seed'])+repr(key))
        for _ in range(0 if args.validate_only else args.rounds):
            order = list(engines); rng.shuffle(order)
            for e in order:
                m = run(e,args.milliseconds); assert m['hash'] == checks[e]['hash']; r['samples'][e].append(m)
        for _ in range(0 if args.validate_only else 3):
            order = list(engines); rng.shuffle(order)
            for e in order:
                m = run(e,0,'file'); assert m['hash'] == checks[e]['hash']; r['memory_samples'][e].append(m)
        if args.validate_only:
            records.append(r);checkpoint(dest, dict(metadata=meta,records=records))
            print(group,case['name'],mode,'exact baseline match',flush=True);continue
        r['statistics'] = {}
        for e in engines:
            x = [m['ns_per_operation']/1e6 for m in r['samples'][e]]
            q = statistics.quantiles(x,n=4,method='inclusive')
            rss = [m['peak_rss_kib']/1024 for m in r['memory_samples'][e]]
            r['statistics'][e] = dict(median_ms=statistics.median(x),q1_ms=q[0],q3_ms=q[2],min_ms=min(x),max_ms=max(x),
                                     median_rss_mib=statistics.median(rss),min_rss_mib=min(rss),max_rss_mib=max(rss))
        r['speedup'] = r['statistics']['before']['median_ms']/r['statistics']['after']['median_ms']
        r['vs_libtiff'] = r['statistics']['after']['median_ms']/r['statistics']['libtiff']['median_ms']
        records.append(r); checkpoint(dest, dict(metadata=meta,records=records))
        print(group,case['name'],mode,{e:round(s['median_ms'],4) for e,s in r['statistics'].items()},flush=True)
    if not args.validate_only:
        all_decode=[r for r in records if r['mode'] in ['native','scan','rgba','crop']]
        decode=[r for r in all_decode if r['group']=='main']
        import math
        def geometric(values):return math.exp(sum(map(math.log,values))/len(values))
        summary=dict(total_workloads=len(records),main_decode_workloads=len(decode),decode_before_over_after=geometric([r['speedup'] for r in decode]),
            all_decode_workloads=len(all_decode),all_decode_before_over_after=geometric([r['speedup'] for r in all_decode]),
            all_before_over_after=geometric([r['speedup'] for r in records]),decode_after_over_libtiff=geometric([r['vs_libtiff'] for r in decode]),
            regressions=[dict(case=r['case']['name'],mode=r['mode'],group=r['group'],after_over_before=1/r['speedup']) for r in records if r['speedup']<1/1.1],
            rss_growth=[dict(case=r['case']['name'],mode=r['mode'],group=r['group'],mib=r['statistics']['after']['median_rss_mib']-r['statistics']['before']['median_rss_mib']) for r in records if r['statistics']['after']['median_rss_mib']-r['statistics']['before']['median_rss_mib']>0.5])
        checkpoint(OUT/'summary.json', summary)
    print('Completed',len(records),'workloads; all before/after output bytes exact',flush=True)

if __name__ == '__main__': main()
