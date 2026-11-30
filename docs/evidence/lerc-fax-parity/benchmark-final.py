from pathlib import Path
import hashlib,json,subprocess,time
root=Path.cwd();out=root/'target/lerc-fax-parity'
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
libraries={e:sha(out/p/'libtiff.so.6') for e,p in [('before','before-lib'),('after','lib')]}
commands=[
 ('release',['python3','benchmarks/full-image-gap.py','--all','--before',str(out/'before'),'--after',str(out/'after'),'--reference','target/reader-benchmark/reference','--before-defaults',str(out/'before-defaults'),'--after-defaults',str(out/'after-defaults'),'--reference-defaults','target/run-optimization/libtiff-defaults','--output',str(out/'release.json.gz'),'--cpu','2','--rounds','7','--ms','100']),
 ('targeted',['python3','benchmarks/lerc-fax-parity.py','--reader','target/webp-entropy/reader-after','--reference','target/reader-benchmark/reference','--before-lib',str(out/'before-lib'),'--after-lib',str(out/'lib'),'--output',str(out/'targeted-15.json'),'--rounds','9','--ms','200']),
 ('adjacent',['python3','benchmarks/lerc-fax-pairs.py','--results',str(out/'release.json.gz'),'--reader','target/webp-entropy/reader-after','--reference','target/reader-benchmark/reference','--lib',str(out/'lib'),'--output',str(out/'adjacent-15.json')]),
 ('report',['python3','benchmarks/lerc-fax-report.py','--results',str(out/'release.json.gz'),'--output',str(out)])]
records=[]
for name,cmd in commands:
 print('Starting',name,flush=True);start=time.monotonic();log=out/('benchmark-'+name+'.log')
 with log.open('w') as f:rc=subprocess.run(cmd,cwd=root,stdout=f,stderr=subprocess.STDOUT).returncode
 assert libraries=={e:sha(out/p/'libtiff.so.6') for e,p in [('before','before-lib'),('after','lib')]},'Library changed during timing'
 records.append(dict(name=name,command=cmd,exit_code=rc,seconds=time.monotonic()-start,log=str(log.relative_to(root))))
 (out/'benchmark-status.json').write_text(json.dumps(dict(libraries_sha256=libraries,method='Serial batches on CPU 2, with build/proof groups suspended.',records=records),indent=2)+'\n');print('Finished',name,'status',rc,flush=True)
 if rc:raise SystemExit(rc)
