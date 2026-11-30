#!/usr/bin/env python3
"""Summarize the unchanged full public-reader benchmark and its 18 target reads."""
import argparse,csv,gzip,hashlib,json,statistics
from pathlib import Path

p=argparse.ArgumentParser(description=__doc__)
p.add_argument('results',type=Path)
p.add_argument('--output',type=Path,required=True)
p.add_argument('--csv',type=Path,required=True)
a=p.parse_args()
j=json.load(gzip.open(a.results,'rt'));rows=j['records'];engines=('before','after','reference')
main=[r for r in rows if r['group']=='main' and r['mode'] in ('native','scan','rgba','crop')]
webp=[r for r in main if r['name'].startswith('webp-')]
target=[r for r in webp if 'texture' not in r['name'] and r['mode'] in ('native','rgba','crop')]
assert (len(rows),len(main),len(webp),len(target))==(116,95,24,18)
def ms(r,e):return r['ms'][e]['median']
def summary(pop):
 return dict(count=len(pop),geomean_ms={e:statistics.geometric_mean(ms(r,e) for r in pop) for e in engines},before_over_c=statistics.geometric_mean(ms(r,'before')/ms(r,'reference') for r in pop),after_over_c=statistics.geometric_mean(ms(r,'after')/ms(r,'reference') for r in pop),speedup=statistics.geometric_mean(ms(r,'before')/ms(r,'after') for r in pop))
assert all(r['output_sha256']['before']==r['output_sha256']['after'] for r in rows)
assert all(len(set(r['output_sha256'].values()))==1 for r in webp)
records=[dict(name=r['name'],mode=r['mode'],ms={e:ms(r,e) for e in engines},after_over_c=ms(r,'after')/ms(r,'reference'),speedup=ms(r,'before')/ms(r,'after')) for r in target]
report=dict(raw_sha256=hashlib.sha256(a.results.read_bytes()).hexdigest(),groups={k:summary(v) for k,v in [('main',main),('webp',webp),('targeted',target),('other_main',[r for r in main if r not in webp]),('all',rows)]},byte_equal_before_after=len(rows),webp_byte_equal_c=len(webp),targeted=records,max_target_ratio=max(r['after_over_c'] for r in records),libraries_sha256=j['libraries_sha256'],binaries_sha256=j['binaries_sha256'],rounds=j['rounds'],batch_ms=j['batch_ms'],cpu=j['cpu'],cpu_model=j['cpu_model'])
a.output.parent.mkdir(parents=True,exist_ok=True);a.output.write_text(json.dumps(report,indent=2)+'\n')
with a.csv.open('w') as f:
 w=csv.writer(f,lineterminator='\n');w.writerow(['group','fixture','operation','before_ms','after_ms','c_ms','after_over_c','speedup'])
 for r in rows:w.writerow([r['group'],r['name'],r['mode'],*[f'{ms(r,e):.9f}' for e in engines],f"{ms(r,'after')/ms(r,'reference'):.6f}",f"{ms(r,'before')/ms(r,'after'):.6f}"])
print(json.dumps(report['groups'],indent=2));print('Slowest targeted median/C:',report['max_target_ratio'])
