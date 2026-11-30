#!/usr/bin/env python3
"""Summarize the fresh 116-workload before/after/C performance receipt."""
import argparse,csv,gzip,hashlib,json,statistics
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--results',type=Path,required=True);p.add_argument('--output',type=Path,required=True)
a=p.parse_args();data=json.load(gzip.open(a.results,'rt'));rows=data['records'];assert len(rows)==116
main=[r for r in rows if r['group']=='main' and r['mode'] in ['native','scan','rgba','crop']];assert len(main)==95
target=[r for r in main if ('lerc' in r['name'] or 'fax' in r['name']) and r['mode'] in ['native','rgba']];assert len(target)==15
assert all(r['output_sha256']['before']==r['output_sha256']['after'] for r in rows)
def summary(group):
 ms={e:statistics.geometric_mean(r['ms'][e]['median'] for r in group) for e in ['before','after','reference']}
 return dict(count=len(group),geomean_ms=ms,before_over_c=ms['before']/ms['reference'],after_over_c=ms['after']/ms['reference'],speedup=ms['before']/ms['after'])
report=dict(raw_sha256=hashlib.sha256(a.results.read_bytes()).hexdigest(),groups={k:summary(v) for k,v in [('main',main),('targeted',target),('other_main',[r for r in main if r not in target]),('all',rows)]},byte_equal_before_after=len(rows),targeted_byte_equal_c=sum(r['output_sha256']['after']==r['output_sha256']['reference'] for r in target),libraries_sha256=data['libraries_sha256'],binaries_sha256=data['binaries_sha256'],rounds=data['rounds'],batch_ms=data['batch_ms'],cpu=data['cpu'],cpu_model=data['cpu_model'])
a.output.mkdir(exist_ok=True,parents=True);(a.output/'performance.json').write_text(json.dumps(report,indent=2)+'\n')
with (a.output/'workloads.csv').open('w',newline='') as f:
 w=csv.writer(f,lineterminator='\n');w.writerow(['group','fixture','operation','before_ms','after_ms','C_ms','after/C','before/after'])
 for r in rows:
  m={e:r['ms'][e]['median'] for e in ['before','after','reference']}
  w.writerow([r['group'],r['name'],r['mode'],m['before'],m['after'],m['reference'],m['after']/m['reference'],m['before']/m['after']])
print(json.dumps(report['groups'],indent=2))
