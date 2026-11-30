#!/usr/bin/env python3
"""Compare the seven LERC and eight fax target reads using one unchanged public C client."""
import argparse,datetime,gzip,hashlib,json,os,random,statistics,subprocess,tempfile
from pathlib import Path

ROOT=Path(__file__).resolve().parents[1]
def sha(p):
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for name in ('reader','reference','before-lib','after-lib','output'):
        p.add_argument('--'+name,type=Path,required=True)
    p.add_argument('--family',choices=['all','lerc','fax'],default='all')
    p.add_argument('--rounds',type=int,default=9)
    p.add_argument('--ms',type=int,default=200)
    p.add_argument('--cpu',type=int,default=2)
    p.add_argument('--seed',type=int,default=92143)
    a=p.parse_args();assert a.rounds>=3 and a.ms>0
    os.chdir(ROOT);os.sched_setaffinity(0,{a.cpu})
    fixtures=ROOT/'docs/evidence/one-pass-x86/results.json.gz'
    rows=[r for r in json.load(gzip.open(fixtures,'rt'))['records']
          if r['group']=='main' and ('lerc' in r['case']['name'] or 'fax' in r['case']['name'])
          and r['mode'] in ('native','rgba')]
    assert len(rows)==15
    if a.family!='all':rows=[r for r in rows if a.family in r['case']['name']]
    readers={'before':(a.reader,a.before_lib),'after':(a.reader,a.after_lib),'reference':(a.reference,None)}
    inputs={r['case']['file']:sha(r['case']['file']) for r in rows}
    assert all(inputs[r['case']['file']]==r['case']['sha256'] for r in rows)
    def invoke(r,e,ms,dump=None):
        exe,lib=readers[e];env=dict(os.environ);env.pop('LD_LIBRARY_PATH',None)
        if lib:env['LD_LIBRARY_PATH']=str(lib.resolve())
        cmd=[str(exe.resolve()),r['case']['file'],r['mode'],str(ms),'memory']
        if dump is not None:cmd.append(str(dump))
        j=json.loads(subprocess.check_output(cmd,env=env,cwd=ROOT))
        golden=r['correctness']['libtiff']
        assert all(j[k]==golden[k] for k in ('bytes','hash')),(r['case']['name'],r['mode'],e)
        if dump is not None:assert sha(dump)==golden['sha256']
        assert j['seconds']+1e-6>=ms/1000
        return j['ns_per_operation']/1e6
    with tempfile.TemporaryDirectory() as tmp:
        for r in rows:
            for e in readers:invoke(r,e,0,Path(tmp)/'pixels')
    samples={(r['case']['name'],r['mode']):{e:[] for e in readers} for r in rows}
    rng=random.Random(a.seed);orders=[]
    for i in range(a.rounds):
        order=[(j,e) for j in range(len(rows)) for e in readers];rng.shuffle(order);orders.append(order)
        for j,e in order:
            r=rows[j];samples[r['case']['name'],r['mode']][e].append(invoke(r,e,a.ms))
        print(f'Finished round {i+1}/{a.rounds}',flush=True)
    records=[dict(fixture=n,mode=m,median_ms={e:statistics.median(v) for e,v in d.items()},samples_ms=d)
             for (n,m),d in samples.items()]
    receipt=dict(rounds=a.rounds,batch_ms=a.ms,cpu=a.cpu,seed=a.seed,orders=orders,
        date=datetime.datetime.now(datetime.timezone.utc).isoformat(),
        cpu_model=next(s.split(':',1)[1].strip() for s in Path('/proc/cpuinfo').read_text().splitlines() if s.startswith('model name')),
        before_library_sha256=sha(a.before_lib/'libtiff.so.6'),after_library_sha256=sha(a.after_lib/'libtiff.so.6'),
        client_sha256=sha(a.reader),reference_sha256=sha(a.reference),driver_sha256=sha(__file__),
        fixtures_sha256=sha(fixtures),inputs_sha256=inputs,records=records)
    a.output.parent.mkdir(parents=True,exist_ok=True);a.output.write_text(json.dumps(receipt,indent=2)+'\n')
    ratios=[r['median_ms']['after']/r['median_ms']['reference'] for r in records]
    print('Geometric mean after/C:',statistics.geometric_mean(ratios),'maximum:',max(ratios))

if __name__=='__main__':main()
