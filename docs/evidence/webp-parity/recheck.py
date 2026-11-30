from pathlib import Path
import datetime,gzip,hashlib,json,os,random,statistics,subprocess,tempfile
root=Path.cwd();out=Path('target/webp-parity');os.sched_setaffinity(0,{2});original=json.load(gzip.open(out/'release.json.gz','rt'))
rows=[r for r in original['records'] if r['group']=='main' and r['mode'] in ['native','scan','rgba','crop'] and r['ms']['after']['median']>1.10*r['ms']['before']['median']]
keys={(r['name'],r['mode']) for r in rows}
for r in original['records']:
 if (r['name'],r['mode']) in [('webp-lossy-opaque','native'),('webp-lossless','rgba')] and (r['name'],r['mode']) not in keys:rows.append(r)
exe=root/'target/webp-entropy/reader-after';libs={n:out/p for n,p in [('before','fresh-before-lib'),('after','lib'),('thin16','thin16-lib')]};engines={n:(exe,{'LD_LIBRARY_PATH':str(p.resolve())}) for n,p in libs.items()};engines['reference']=(root/'target/reader-benchmark/reference',{})
rng=random.Random(88144);results=[]
for r in rows:
 samples={e:[] for e in engines}
 with tempfile.TemporaryDirectory() as td:
  for e,(path,env) in engines.items():
   pixels=Path(td)/'pixels';subprocess.run([path,r['file'],r['mode'],'0','memory',pixels],env={**os.environ,**env},check=True,stdout=subprocess.DEVNULL)
   assert hashlib.sha256(pixels.read_bytes()).hexdigest()==r['output_sha256']['reference' if e=='reference' else 'after']
 for i in range(9):
  order=list(engines);rng.shuffle(order)
  for e in order:
   path,env=engines[e];v=json.loads(subprocess.check_output([path,r['file'],r['mode'],'500','memory'],env={**os.environ,**env}));assert v['hash']==r['samples']['reference' if e=='reference' else 'after'][0]['hash'];samples[e].append(v['ns_per_operation']/1e6)
 med={e:statistics.median(v) for e,v in samples.items()};results.append(dict(name=r['name'],mode=r['mode'],file=r['file'],original_ms={e:r['ms'][e]['median'] for e in ['before','after','reference']},samples_ms=samples,median_ms=med))
 receipt=dict(date=datetime.datetime.now(datetime.timezone.utc).isoformat(),selection='Every original >10% main-workload slowdown, plus two WebP parity controls.',rounds=9,batch_ms=500,cpu=2,library_sha256={e:hashlib.sha256((p/'libtiff.so.6').read_bytes()).hexdigest() for e,p in libs.items()},main_results_sha256=hashlib.sha256((out/'release.json.gz').read_bytes()).hexdigest(),records=results)
 (out/'regressions-recheck.json').write_text(json.dumps(receipt,indent=2)+'\n');print(r['name'],r['mode'],{e:round(v,3) for e,v in med.items()},'after/before',round(med['after']/med['before'],3),flush=True)
