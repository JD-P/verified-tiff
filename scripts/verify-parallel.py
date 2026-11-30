#!/usr/bin/env python3
"""Run the unchanged verify.sh gate in independent chunks, including full proof.

Only orchestration differs. Every command and required failure diagnostic comes
from verify.sh. Positive verification remains a full-crate run with the audited FP and SSE2 boundaries.
"""
import argparse,concurrent.futures,hashlib,json,os,pathlib,re,subprocess,time
ROOT=pathlib.Path(__file__).resolve().parents[1]
def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()
def durable(path,text):
    temp=path.with_suffix('.tmp')
    with temp.open('w') as f:
        f.write(text);f.flush();os.fsync(f.fileno())
    temp.replace(path)
    fd=os.open(path.parent,os.O_RDONLY)
    try:os.fsync(fd)
    finally:os.close(fd)
def inputs():
    paths=[*sorted((ROOT/'src').glob('*.rs')),*sorted((ROOT/'scripts').glob('reject-*.py'))]
    paths += [ROOT/'scripts'/name for name in ['verify.sh','verify-parallel.py','verus-core.py','check-verification.py','audit.py','env.sh']]
    paths += [ROOT/'toolchain-lock.json',ROOT/'tests/proof_failure/false_contract.rs']
    for boundary in ['trusted-float','trusted-simd']:
        paths += [*sorted((ROOT/boundary/'src').glob('*.rs')),ROOT/boundary/'audit.json']
    return {str(p.relative_to(ROOT)):sha(p) for p in paths}
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--jobs',type=int,default=3)
    p.add_argument('--proof-first',action='store_true',help='require the whole proof and false-contract check before starting mutations')
    p.add_argument('--resume',action='store_true',help='reuse completed chunks only when inputs, logs and the positive proof receipt match')
    a=p.parse_args();assert 1<=a.jobs<=4
    source=(ROOT/'scripts/verify.sh').read_text()
    starts=[m.start() for m in re.finditer(r'(?m)^(?:python3 scripts/reject-|VERUS="\$VERUS" python3 scripts/reject-)',source)]
    assert len(starts)==26, 'verify.sh gate structure changed; review chunk boundaries'
    cuts=[0,*starts,len(source)];folder=ROOT/'target/parallel-verification';folder.mkdir(exist_ok=True)
    initial=inputs();receipt=folder/'receipt.json';records={}
    chunks=[]
    for i,(b,e) in enumerate(zip(cuts,cuts[1:])):
        body=source[b:e]
        if i==0:body=body.replace('source "$(dirname "$0")/env.sh"','source scripts/env.sh')
        else:body='set -euo pipefail\nsource scripts/env.sh\ncd "$TIFF_ROOT"\n'+body
        chunks.append(body)
    def chunk_inputs(body):
        # Every chunk depends on the entire core and both trust boundaries.
        # Mutation scripts are local to the chunks that actually execute them.
        common={n:h for n,h in initial.items() if not n.startswith('scripts/reject-')
                and n not in ['scripts/verify.sh','tests/proof_failure/false_contract.rs']}
        referenced=set(re.findall(r'(?:scripts|tests/proof_failure)/[A-Za-z0-9_.-]+\.(?:py|rs)',body))
        common.update({n:initial[n] for n in referenced})
        return common
    dependencies=[chunk_inputs(body) for body in chunks]
    body_hashes=[hashlib.sha256(body.encode()).hexdigest() for body in chunks]
    if a.resume and receipt.exists():
        saved=json.loads(receipt.read_text())
        for record in saved['results']:
            i=record['chunk']
            if (record['exit_code']==0 and record.get('inputs_sha256')==dependencies[i]
                    and record.get('body_sha256')==body_hashes[i]):
                assert sha(ROOT/record['log'])==record['log_sha256'],i
                if i==0:
                    assert sha(ROOT/'target/verification-summary.json')==record['positive_receipt_sha256']
                records[i]=record
        print('Reusing',len(records),'chunks with matching inputs, commands and logs.',flush=True)
    def run(item):
        i,body=item;log=folder/f'{i:02}.log';start=time.monotonic()
        with log.open('w') as f:
            r=subprocess.run(['bash','-c',body],cwd=ROOT,stdout=f,stderr=subprocess.STDOUT)
            f.flush();os.fsync(f.fileno())
        record=dict(chunk=i,exit_code=r.returncode,seconds=time.monotonic()-start,log=str(log.relative_to(ROOT)),log_sha256=sha(log),
            inputs_sha256=dependencies[i],body_sha256=body_hashes[i])
        if i==0 and r.returncode==0:
            for name in ['verification.json','verification-summary.json','false-contract.log']:
                with (ROOT/'target'/name).open('rb') as artifact:os.fsync(artifact.fileno())
            record['positive_receipt_sha256']=sha(ROOT/'target/verification-summary.json')
        return record
    def save():
        assert initial==inputs(),'Verification inputs changed during the run; rerun on final sources.'
        ordered=[records[i] for i in sorted(records)]
        durable(ROOT/'target/parallel-proof-gate.log',''.join((ROOT/r['log']).read_text() for r in ordered))
        durable(receipt,json.dumps(dict(verify_sh_sha256=hashlib.sha256(source.encode()).hexdigest(),jobs=a.jobs,
            verus_threads=os.environ.get('VTIFF_VERUS_THREADS','1'),reject_jobs=os.environ.get('VTIFF_REJECT_JOBS','1'),
            proof_first=a.proof_first,inputs_sha256=initial,results=ordered,complete=len(ordered)==len(chunks) and all(r['exit_code']==0 for r in ordered)),indent=2)+'\n')
    if a.proof_first and 0 not in records:
        records[0]=run((0,chunks[0]));save()
        if records[0]['exit_code']:raise SystemExit('Whole-crate proof/false-contract chunk failed; mutations were not started.')
        print('Whole-crate proof and false-contract check passed; starting negative chunks.',flush=True)
    with concurrent.futures.ThreadPoolExecutor(max_workers=a.jobs) as pool:
        work=[(i,body) for i,body in enumerate(chunks) if i not in records]
        # Start the largest mutation family early to avoid a long idle tail.
        # Commands, solver limits and receipt validation are unchanged.
        work.sort(key=lambda item:0 if 'scripts/reject-run-optimization.py' in item[1] else 1)
        pending=[pool.submit(run,item) for item in work]
        for future in concurrent.futures.as_completed(pending):
            record=future.result();records[record['chunk']]=record;save()
            print('Verification chunk',record['chunk'],'exit',record['exit_code'],flush=True)
    failed=[r for r in records.values() if r['exit_code']]
    if failed:raise SystemExit('Gate failures: '+str(failed))
    print('Full verification and every verify.sh negative gate passed ('+str(len(chunks))+' independent chunks).')
if __name__=='__main__':main()
