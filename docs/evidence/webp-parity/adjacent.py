from pathlib import Path
import datetime,gzip,hashlib,json,os,random,statistics,subprocess,tempfile
root=Path.cwd();out=Path('target/webp-parity');os.sched_setaffinity(0,{2});raw=out/'release.json.gz';data=json.load(gzip.open(raw,'rt'));primary=json.load(open(out/'final-18.json'))
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
rows=[r for r in data['records'] if r['group']=='main' and r['name'].startswith('webp-') and 'texture' not in r['name'] and r['mode'] in ['native','rgba','crop']];assert len(rows)==18
exe=root/'target/webp-entropy/reader-after';reference=root/'target/reader-benchmark/reference';lib=out/'lib';assert sha(exe)==primary['client_sha256'] and sha(lib/'libtiff.so.6')==data['libraries_sha256']['after']==primary['after_library_sha256']
engines={'after':(exe,{'LD_LIBRARY_PATH':str(lib.resolve())}),'reference':(reference,{})};rng=random.Random(97214);rng.shuffle(rows);records=[]
with tempfile.TemporaryDirectory() as td:
 for r in rows:
  for e,(path,env) in engines.items():
   pixels=Path(td)/'pixels';subprocess.run([path,r['file'],r['mode'],'0','memory',pixels],env={**os.environ,**env},check=True,stdout=subprocess.DEVNULL);assert sha(pixels)==r['output_sha256'][e]
for r in rows:
 samples={e:[] for e in engines};orders=[['after','reference'] for _ in range(6)]+[['reference','after'] for _ in range(6)];rng.shuffle(orders)
 for order in orders:
  for e in order:
   path,env=engines[e];v=json.loads(subprocess.check_output([path,r['file'],r['mode'],'300','memory'],env={**os.environ,**env}));assert v['hash']==r['samples'][e][0]['hash'];samples[e].append(v['ns_per_operation']/1e6)
 med={e:statistics.median(v) for e,v in samples.items()};ratios=[a/c for a,c in zip(samples['after'],samples['reference'])];q=statistics.quantiles(ratios,n=4,method='inclusive');records.append(dict(name=r['name'],mode=r['mode'],file=r['file'],output_sha256=r['output_sha256']['after'],orders=orders,samples_ms=samples,median_ms=med,paired_ratios=ratios,median_paired_ratio=statistics.median(ratios),q1_paired_ratio=q[0],q3_paired_ratio=q[2]))
 receipt=dict(date=datetime.datetime.now(datetime.timezone.utc).isoformat(),method='12 adjacent C/verified pairs per case, balanced order, shuffled cases; all original measurements retained.',rounds=12,batch_ms=300,cpu=2,after_library_sha256=sha(lib/'libtiff.so.6'),client_sha256=sha(exe),reference_sha256=sha(reference),main_results_sha256=sha(raw),driver_sha256=sha(__file__),records=records)
 (out/'adjacent-18.json').write_text(json.dumps(receipt,indent=2)+'\n');print(r['name'],r['mode'],'paired ratio',round(statistics.median(ratios),3),flush=True)
print('Geometric mean paired ratio',statistics.geometric_mean(r['median_paired_ratio'] for r in records),'maximum',max(r['median_paired_ratio'] for r in records),flush=True)
