from pathlib import Path
import datetime,gzip,hashlib,json,os,random,statistics,subprocess,tempfile
root=Path.cwd();out=root/'target/lerc-fax-parity';raw=out/'release.json.gz';data=json.load(gzip.open(raw,'rt'));os.sched_setaffinity(0,{2})
rows=[r for r in data['records'] if r['group']=='main' and r['mode'] in ['native','scan','rgba','crop'] and r['ms']['after']['median']>1.10*r['ms']['before']['median']]
reader=root/'target/webp-entropy/reader-after';reference=root/'target/reader-benchmark/reference';libs={'before':out/'before-lib','after':out/'lib'};rng=random.Random(88144);rng.shuffle(rows);records=[]
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
assert all(sha(p/'libtiff.so.6')==data['libraries_sha256'][e] for e,p in libs.items())
def run(r,e,ms,dump=None):
 env=dict(os.environ);env.pop('LD_LIBRARY_PATH',None);env.pop('LD_PRELOAD',None)
 if e in libs:env['LD_LIBRARY_PATH']=str(libs[e])
 cmd=[reader if e in libs else reference,r['file'],r['mode'],str(ms),'memory']
 if dump is not None:cmd.append(dump)
 j=json.loads(subprocess.check_output(cmd,env=env));assert j['hash']==r['samples'][e][0]['hash']
 if dump is not None:assert sha(dump)==r['output_sha256'][e]
 return j['ns_per_operation']/1e6
with tempfile.TemporaryDirectory() as td:
 for r in rows:
  for e in ['before','after','reference']:run(r,e,0,Path(td)/'pixels')
for r in rows:
 samples={e:[] for e in ['before','after','reference']};pairs=[['before','after'] for _ in range(6)]+[['after','before'] for _ in range(6)];rng.shuffle(pairs);orders=[]
 for i,pair in enumerate(pairs):
  order=['reference',*pair] if i%2==0 else [*pair,'reference'];orders.append(order)
  for e in order:samples[e].append(run(r,e,300))
 ratios=[a/b for a,b in zip(samples['after'],samples['before'])];med={e:statistics.median(v) for e,v in samples.items()}
 records.append(dict(name=r['name'],mode=r['mode'],file=r['file'],orders=orders,samples_ms=samples,median_ms=med,paired_after_over_before=ratios,median_paired_after_over_before=statistics.median(ratios)))
 receipt=dict(date=datetime.datetime.now(datetime.timezone.utc).isoformat(),selection='Every original main-workload apparent before/after slowdown above 10%; twelve balanced adjacent before/after pairs with alternating C controls; all measurements retained.',pairs=12,batch_ms=300,cpu=2,library_sha256={e:sha(p/'libtiff.so.6') for e,p in libs.items()},main_results_sha256=sha(raw),driver_sha256=sha(__file__),records=records)
 (out/'regressions-recheck.json').write_text(json.dumps(receipt,indent=2)+'\n');print(r['name'],r['mode'],{e:round(v,3) for e,v in med.items()},'after/before',round(statistics.median(ratios),3),flush=True)
if not rows:(out/'regressions-recheck.json').write_text(json.dumps(dict(records=[],selection='No main-workload before/after slowdowns above 10%.',pairs=12,batch_ms=300,cpu=2,library_sha256={e:sha(p/'libtiff.so.6') for e,p in libs.items()},main_results_sha256=sha(raw),driver_sha256=sha(__file__)))+'\n')
