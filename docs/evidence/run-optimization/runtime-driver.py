#!/usr/bin/env python3
"""Record current-source runtime validation with durable per-command checkpoints."""
import argparse, datetime, hashlib, json, os, pathlib, subprocess, time
ROOT=pathlib.Path(__file__).resolve().parents[1]
TARGET=ROOT/'target'
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def inputs():
    paths=[]
    for folder in ['src','compat','trusted-float','trusted-simd','tests']:
        paths += [p for p in (ROOT/folder).rglob('*') if p.is_file() and not p.is_symlink()
                  and p.suffix in ['.rs','.c','.h','.inc','.py','.sh','.toml','.json']]
    paths += [ROOT/p for p in ['Cargo.toml','Cargo.lock','rust-toolchain.toml','toolchain-lock.json']]
    paths += [ROOT/'scripts'/p for p in ['test.sh','test-compat.sh','build-compat.sh','test-shim-hardening.sh',
              'fuzz-smoke.sh','lerc-dependency.py','webp-dependency.py','jpeg-dependency.py','zstd-dependency.py',
              'upstream.py','zstd-tiff-dependency.py','lerc-tiff-dependency.py','env.sh','bootstrap.py']]
    return {str(p.relative_to(ROOT)):sha(p) for p in sorted(set(paths))}
def durable(path, data):
    tmp=path.with_suffix('.tmp')
    with tmp.open('w') as f:
        f.write(data);f.flush();os.fsync(f.fileno())
    tmp.replace(path)
    fd=os.open(path.parent,os.O_RDONLY)
    try:os.fsync(fd)
    finally:os.close(fd)

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--resume',action='store_true')
    parser.add_argument('--plan',action='store_true')
    args=parser.parse_args()
    initial=inputs();driver=sha(pathlib.Path(__file__))
    common=dict(CARGO_BUILD_JOBS='1',CARGO_PROFILE_DEV_OPT_LEVEL='3',VTIFF_UPSTREAM_TIMEOUT='30',CC='cc')
    jobs=[
        ('core',['bash','scripts/test.sh'],'run-tests-optimized.log',{}),
        ('compat',['bash','scripts/test-compat.sh'],'run-compat.log',{}),
        ('sanitizers',['bash','scripts/test-compat.sh'],'run-sanitizers.log',
         dict(CC='clang',VTIFF_SANITIZE='1',VTIFF_COMPAT_OUTPUT=str(TARGET/'compat-asan'),
              ASAN_OPTIONS='detect_leaks=0:halt_on_error=1',UBSAN_OPTIONS='halt_on_error=1')),
        ('corpus',['python3','tests/corpus.py'],'run-corpus.log',{}),
        ('fuzz',['bash','scripts/fuzz-smoke.sh','20000'],'run-fuzz.log',{}),
    ]
    # test.sh has a simple, sequential command list after its environment setup.
    # Preserve every command and their order, sourcing the same environment for
    # each process. Reject new shell control structure rather than guessing.
    lines=(ROOT/'scripts/test.sh').read_text().splitlines()
    assert lines[:5]==['#!/usr/bin/env bash','set -euo pipefail','source "$(dirname "$0")/env.sh"','cd "$TIFF_ROOT"','python3 scripts/webp-dependency.py']
    core=[line for line in lines[4:] if line.strip()]
    assert all(line.startswith(('python3 ','cargo ')) and not any(c in line for c in [';','|','&','`']) for line in core)
    setup='set -euo pipefail\nsource scripts/env.sh\ncd "$TIFF_ROOT"\n'
    plan=[]
    for name,command,filename,extra in jobs:
        commands=[['bash','-c',setup+line] for line in core] if name=='core' else [command]
        for i,cmd in enumerate(commands):
            plan.append(dict(key=f'{name}-{i:02}',phase=name,command=cmd,environment=common|extra))
    if args.plan:
        print(json.dumps(plan,indent=2));return
    folder=TARGET/'run-runtime-steps';folder.mkdir(exist_ok=True)
    receipt=TARGET/'run-current-validation.json';checkpoint=folder/'receipt.json'
    done=[]
    if args.resume and checkpoint.exists():
        saved=json.loads(checkpoint.read_text())
        assert saved['inputs_sha256']==initial and saved['driver_sha256']==driver and saved['plan']==plan
        assert not saved['inputs_changed']
        for result in saved['results']:
            if result['exit_code']!=0:break
            assert result['key']==plan[len(done)]['key']
            assert sha(ROOT/result['log'])==result['log_sha256']
            done.append(result)
        print('Reusing',len(done),'completed commands with matching source, driver and logs.',flush=True)
    def save(changed=False):
        payload=dict(utc=datetime.datetime.now(datetime.timezone.utc).isoformat(),inputs_sha256=initial,
                     driver_sha256=driver,plan=plan,results=done,complete=len(done)==len(plan) and all(r['exit_code']==0 for r in done),inputs_changed=changed)
        durable(checkpoint,json.dumps(payload,indent=2)+'\n')
        records=[]
        for name,command,filename,extra in jobs:
            selected=[r for r in done if r['phase']==name]
            expected=[r for r in plan if r['phase']==name]
            if len(selected)!=len(expected) or any(r['exit_code'] for r in selected):break
            log=TARGET/filename
            durable(log,''.join((ROOT/r['log']).read_text() for r in selected))
            records.append(dict(name=name,command=command,execution='Equivalent sequential commands with the same sourced environment' if name=='core' else 'Direct script invocation',
                environment=common|extra,exit_code=0,seconds=sum(r['seconds'] for r in selected),
                log=str(log.relative_to(ROOT)),log_sha256=sha(log),steps=[r['key'] for r in selected]))
        durable(receipt,json.dumps(dict(utc=payload['utc'],inputs_sha256=initial,driver_sha256=driver,
            results=records,complete=len(records)==5,inputs_changed=changed,
            step_receipt=str(checkpoint.relative_to(ROOT)),step_receipt_sha256=sha(checkpoint)),indent=2)+'\n')
    save()
    for item in plan[len(done):]:
        assert initial==inputs(),'Runtime inputs changed before '+item['key']
        log=folder/(item['key']+'.log')
        if log.exists():
            stamp=datetime.datetime.now(datetime.timezone.utc).strftime('%Y%m%dT%H%M%S%fZ')
            log.rename(log.with_name(log.stem+'-interrupted-'+stamp+'.log'))
        env=dict(os.environ,**item['environment']);env['PATH']='/usr/bin:'+env['PATH']
        start=time.monotonic()
        with log.open('w') as out:
            result=subprocess.run(item['command'],cwd=ROOT,env=env,stdout=out,stderr=subprocess.STDOUT)
            out.flush();os.fsync(out.fileno())
        changed=initial!=inputs()
        done.append(dict(item,exit_code=result.returncode,seconds=time.monotonic()-start,
                         log=str(log.relative_to(ROOT)),log_sha256=sha(log)))
        save(changed)
        print(item['key'],'exit',result.returncode,'seconds',round(done[-1]['seconds'],1),flush=True)
        if result.returncode or changed:raise SystemExit('Validation stopped: '+item['key'])
    print('All five current-source runtime phases passed.',flush=True)

if __name__=='__main__':main()
