#!/usr/bin/env python3
"""Balanced adjacent C/verified pairs for every LERC/fax target, retaining all samples."""
import argparse,datetime,gzip,hashlib,json,os,random,statistics,subprocess,tempfile
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def main():
 p=argparse.ArgumentParser(description=__doc__)
 for n in ['results','reader','reference','lib','output']:p.add_argument('--'+n,type=Path,required=True)
 p.add_argument('--pairs',type=int,default=12);p.add_argument('--ms',type=int,default=300)
 p.add_argument('--cpu',type=int,default=2);p.add_argument('--seed',type=int,default=97214)
 a=p.parse_args();assert a.pairs>=4 and a.pairs%2==0 and a.ms>0
 os.chdir(ROOT);os.sched_setaffinity(0,{a.cpu});data=json.load(gzip.open(a.results,'rt'))
 rows=[r for r in data['records'] if r['group']=='main' and ('lerc' in r['name'] or 'fax' in r['name']) and r['mode'] in ['native','rgba']];assert len(rows)==15
 assert sha(a.lib/'libtiff.so.6')==data['libraries_sha256']['after']
 rng=random.Random(a.seed);rng.shuffle(rows);records=[]
 def run(r,e,ms,dump=None):
  env=dict(os.environ);env.pop('LD_LIBRARY_PATH',None);env.pop('LD_PRELOAD',None)
  if e=='after':env['LD_LIBRARY_PATH']=str(a.lib.resolve())
  cmd=[str((a.reader if e=='after' else a.reference).resolve()),r['file'],r['mode'],str(ms),'memory']
  if dump is not None:cmd.append(str(dump))
  j=json.loads(subprocess.check_output(cmd,env=env));assert j['hash']==r['samples'][e][0]['hash'] and j['bytes']==r['samples'][e][0]['bytes']
  if dump is not None:assert sha(dump)==r['output_sha256'][e]
  assert j['seconds']+1e-6>=ms/1000
  return j['ns_per_operation']/1e6
 with tempfile.TemporaryDirectory() as td:
  for r in rows:
   for e in ['after','reference']:run(r,e,0,Path(td)/'pixels')
 for r in rows:
  samples={'after':[],'reference':[]};orders=[['after','reference'] for _ in range(a.pairs//2)]+[['reference','after'] for _ in range(a.pairs//2)];rng.shuffle(orders)
  for order in orders:
   for e in order:samples[e].append(run(r,e,a.ms))
  ratios=[x/y for x,y in zip(samples['after'],samples['reference'])];q=statistics.quantiles(ratios,n=4,method='inclusive')
  records.append(dict(name=r['name'],mode=r['mode'],file=r['file'],output_sha256=r['output_sha256']['after'],orders=orders,samples_ms=samples,median_ms={e:statistics.median(v) for e,v in samples.items()},paired_ratios=ratios,median_paired_ratio=statistics.median(ratios),q1_paired_ratio=q[0],q3_paired_ratio=q[2]))
  receipt=dict(date=datetime.datetime.now(datetime.timezone.utc).isoformat(),method='Balanced adjacent pairs; shuffled cases; all original measurements retained.',pairs=a.pairs,batch_ms=a.ms,cpu=a.cpu,seed=a.seed,after_library_sha256=sha(a.lib/'libtiff.so.6'),client_sha256=sha(a.reader),reference_sha256=sha(a.reference),main_results_sha256=sha(a.results),driver_sha256=sha(__file__),records=records)
  a.output.parent.mkdir(parents=True,exist_ok=True);a.output.write_text(json.dumps(receipt,indent=2)+'\n');print(r['name'],r['mode'],'paired ratio',round(statistics.median(ratios),3),flush=True)
 print('Geometric mean paired ratio',statistics.geometric_mean(r['median_paired_ratio'] for r in records),'maximum',max(r['median_paired_ratio'] for r in records))
if __name__=='__main__':main()
