#!/usr/bin/env python3
"""Validate and archive the final LERC/fax performance, proof and execution receipts."""
import argparse,gzip,hashlib,json,re,runpy,shutil,statistics,subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
RUN=ROOT/'target/lerc-fax-parity';OUT=ROOT/'docs/evidence/lerc-fax-parity'
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def load(p):return json.loads(Path(p).read_bytes())
def write(p,j):p.write_text(json.dumps(j,indent=2)+'\n')
def archive(p,b):p.write_bytes(gzip.compress(b,mtime=0))
def check_hashes(d):
 for n,h in d.items():assert sha(ROOT/n)==h,n
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--partial-mutations',action='store_true',help='Record an interrupted local mutation run; the whole proof and runtime checks remain required.')
args=parser.parse_args()
OUT.mkdir(exist_ok=True,parents=True)
recorded_input_changes=[]
def check_recorded_inputs(d):
 for n,h in d.items():
  if sha(ROOT/n)==h:continue
  assert args.partial_mutations and n in ['scripts/verify.sh','scripts/reject-run-optimization.py'],n
  executed=RUN/('executed-'+Path(n).name);assert sha(executed)==h,n
  destination='executed-'+Path(n).name;shutil.copyfile(executed,OUT/destination)
  recorded_input_changes.append(dict(path=n,executed_source=destination,executed_sha256=h,current_sha256=sha(ROOT/n),reason='Post-run policy/reporting edit; decoder and proof command unchanged.'))
proof=load(ROOT/'target/verification-summary.json');receipt=load(ROOT/'target/parallel-verification/receipt.json')
assert proof['success'] and proof['verified']==2598 and proof['errors']==0 and proof['is-verifying-entire-crate']
if not args.partial_mutations:assert receipt['complete'] and len(receipt['results'])==27
assert any(r['chunk']==0 and r['exit_code']==0 for r in receipt['results'])
check_hashes(proof['core_sources_sha256']);check_recorded_inputs(receipt['inputs_sha256'])
for r in receipt['results']:
 assert sha(ROOT/r['log'])==r['log_sha256']
 if not args.partial_mutations:assert r['exit_code']==0
raw=(ROOT/'target/parallel-proof-gate.log').read_bytes();gates=[s for s in raw.decode().splitlines() if re.search(r': (correctly )?rejected ',s,re.I)]
if not args.partial_mutations:assert len(gates)==278,len(gates)
mutations=load(ROOT/'target/run-optimization-gates.json')
if not args.partial_mutations:assert mutations['complete'] and len(mutations['results'])==146
check_hashes(mutations['core_sources_sha256']);check_recorded_inputs(mutations['inputs_sha256'])
checkpoint_sources=[]
for key,metadata in mutations.get('checkpoint_generators',{}).items():
 source=Path(metadata['path']);assert sha(source)==key==metadata['sha256']
 name='checkpoint-generator-'+key[:16]+'.py';shutil.copyfile(source,OUT/name)
 checkpoint_sources.append(dict(source=name,sha256=key,validation=metadata['validation']))
write(OUT/'checkpoint-generators.json',checkpoint_sources)
tools=runpy.run_path(str(ROOT/'scripts/reject-run-optimization.py'),run_name='record_tools');diagnostics=[]
for r in mutations['results']:
 c=next(c for c in tools['CHANGES'] if c[0]==r['name']);source=tools['mutated'](c)
 assert hashlib.sha256(source.encode()).hexdigest()==r['mutated_source_sha256']
 assert (ROOT/'target'/('reject-run-'+r['name'])/c[1]).read_text()==source
 log=ROOT/'target'/('reject-run-'+r['name']+'.log');assert r['exit_code']!=0 and sha(log)==r['log_sha256']
 assert not re.search(r'error\[E[0-9]+\]|resource limit(?:\s+\(rlimit\))?\s+exceeded',log.read_text(),re.I),r['name']
 diagnostics.append((r['name']+'\n').encode()+log.read_bytes()+b'\n')
archive(OUT/'proof-gate.log.gz',raw);archive(OUT/'proof-receipt.json.gz',(ROOT/'target/parallel-verification/receipt.json').read_bytes())
archive(OUT/'run-mutation-diagnostics.log.gz',b''.join(diagnostics))
interruption=load(RUN/'mutation-interruption.json') if args.partial_mutations else None
follow_up=[];follow_up_logs=[]
for name in (interruption['follow_up_cases'] if interruption else []):
 log=ROOT/'target'/('reject-run-'+name+'.log');report=log.read_text()
 category='solver_limit' if re.search(r'resource limit(?:\s+\(rlimit\))?\s+exceeded',report,re.I) else 'unrecognized_semantic_diagnostic'
 follow_up.append(dict(name=name,category=category,log_sha256=sha(log)))
 follow_up_logs.append((name+'\n').encode()+log.read_bytes()+b'\n')
archive(OUT/'mutation-follow-up.log.gz',b''.join(follow_up_logs))
write(OUT/'mutation-status.json',dict(complete=bool(receipt['complete'] and mutations['complete']),planned_rejections=278,recorded_rejections=len(gates),run_cases_completed=len(mutations['results']),run_cases_planned=146,follow_up=follow_up,interruption=interruption,recorded_input_changes=recorded_input_changes,policy='Full mutation suite runs nightly and on manual dispatch; routine pushes require the whole proof and relevant runtime checks.'))
for n in ['verification-summary.json','run-optimization-gates.json']:shutil.copyfile(ROOT/'target'/n,OUT/n)
controls=load(RUN/'positive-controls.json');assert len(controls['records'])==9;check_hashes(controls['core_sources_sha256'])
positive=[]
for r in controls['records']:
 log=ROOT/r['log'];assert r['exit_code']==0 and r['verified']>0 and sha(log)==r['log_sha256'];positive.append((r['name']+'\n').encode()+log.read_bytes()+b'\n')
archive(OUT/'positive-controls.log.gz',b''.join(positive));shutil.copyfile(RUN/'positive-controls.json',OUT/'positive-controls.json')
# All final execution checks share one frozen source snapshot.
native_inputs=load(RUN/'final-runtime-inputs.json');check_hashes(native_inputs['inputs_sha256'])
final={r['name']:r for r in load(RUN/'final-runtime-status.json')};initial={r['name']:r for r in load(RUN/'runtime-status.json')}
assert len(final)==10 and all(r['exit_code']==0 for r in final.values())
assert initial['upstream']['exit_code']==0
selected=[*final.values(),initial['upstream']]
transcripts=[]
for r in selected:
 log=ROOT/r['log'];r['log_sha256']=sha(log);transcripts.append(('$ '+' '.join(r['command'])+'\n').encode()+log.read_bytes()+b'\n')
assert '# PASS:  108' in (ROOT/initial['upstream']['log']).read_text()
assert 'iterations=20000' in (ROOT/final['fuzz-final']['log']).read_text()
for n in ['compat-final','sanitizer-final']:
 text=(ROOT/final[n]['log']).read_text()
 for marker in ['C shim hardening assertions passed','288 dense typed layouts','test_fax_budget_failure_bounds_lazy_metadata_callbacks','test_packed_fax_publication_callback_retry_and_late_failure']:assert marker in text,(n,marker)
portable=(ROOT/final['portable-final']['log']).read_text()
assert portable.count('IEEE hardware capability = false')==1 and portable.count('IEEE hardware capability = true')==2
assert portable.count('13 passed; 0 failed')==3
archive(OUT/'runtime.log.gz',b''.join(transcripts));write(OUT/'runtime-receipts.json',dict(checks=selected,inputs=native_inputs,reference_suite_scope='Pinned upstream libtiff reference tests ran once against the unchanged external dependency; all ten final implementation checks use the frozen current snapshot.',portable_scope='QEMU Pentium III without SSE2, Core 2 with SSE2 and without AVX2, and Cortex-A53 execution; no new physical ARM execution claim.',pentium3_hardware_only_checks_inapplicable=6))
coverage=load(RUN/'c-coverage/coverage.json');t=coverage['total'];assert t[0]==t[1] and t[2]==t[3] and t[4]==t[5]
shutil.copyfile(RUN/'c-coverage/coverage.json',OUT/'c-coverage.json');archive(OUT/'c-coverage-raw.json.gz',(RUN/'c-coverage/coverage-raw.json').read_bytes())
# Baseline binaries are freshly built; the old proof is reused only because
# every baseline core and imported numerical source hash is identical.
old=load(ROOT/'docs/evidence/webp-parity/verification-summary.json');base=RUN/'baseline-src'
for d in [old['core_sources_sha256'],old['trusted_float']['source_sha256'],old['trusted_simd']['source_sha256']]:
 for n,h in d.items():assert sha(base/n)==h,n
write(OUT/'baseline.json',dict(commit='d4395c5d6ddaf8dd97f468592e9ef72ea4e453ee',library_sha256=sha(RUN/'before-lib/libtiff.so.6'),fresh_build_log_sha256=sha(RUN/'build-before.log'),reused_proof='docs/evidence/webp-parity/verification-summary.json',reused_proof_sha256=sha(ROOT/'docs/evidence/webp-parity/verification-summary.json'),scope='Only the baseline proof is reused, after matching every baseline core and numerical-boundary source hash. Final proof and runtime checks are fresh.'))
archive(OUT/'baseline-build.log.gz',(RUN/'build-before.log').read_bytes())
# All 116 complete outputs, including the existing JPEG differences from C,
# must match the rebuilt baseline byte for byte.
perf=load(RUN/'performance.json');data=json.load(gzip.open(RUN/'release.json.gz','rt'))
assert perf['raw_sha256']==sha(RUN/'release.json.gz') and perf['byte_equal_before_after']==116 and perf['targeted_byte_equal_c']==15
assert all(data['reference_matches_release_binary'].values())
for e,p in [('before','before-lib'),('after','lib')]:assert sha(RUN/p/'libtiff.so.6')==data['libraries_sha256'][e]
primary=load(RUN/'targeted-15.json');adjacent=load(RUN/'adjacent-15.json')
assert len(primary['records'])==len(adjacent['records'])==15
assert primary['after_library_sha256']==adjacent['after_library_sha256']==data['libraries_sha256']['after']
assert primary['before_library_sha256']==data['libraries_sha256']['before'] and adjacent['main_results_sha256']==sha(RUN/'release.json.gz')
assert all(len(r['paired_ratios'])==12 and sum(order[0]=='after' for order in r['orders'])==6 for r in adjacent['records'])
recheck=load(RUN/'regressions-recheck.json')
assert recheck['main_results_sha256']==sha(RUN/'release.json.gz')
assert recheck['library_sha256']==data['libraries_sha256']
suspects={(r['name'],r['mode']) for r in data['records'] if r['group']=='main' and r['mode'] in ['native','scan','rgba','crop'] and r['ms']['after']['median']>1.10*r['ms']['before']['median']}
assert {(r['name'],r['mode']) for r in recheck['records']}==suspects
assert all(len(r['paired_after_over_before'])==12 and sum(order.index('after')<order.index('before') for order in r['orders'])==6 for r in recheck['records'])
for n in ['release.json.gz','performance.json','workloads.csv','targeted-15.json','adjacent-15.json','regressions-recheck.json','ranked.csv','remaining-summary.json','independent-hand-cases.json']:shutil.copyfile(RUN/n,OUT/n)
archive(OUT/'benchmark-run.log.gz',(RUN/'benchmark-final.log').read_bytes()+b'\n'+b'\n'.join((RUN/('benchmark-'+n+'.log')).read_bytes() for n in ['release','targeted','adjacent','report']))
write(OUT/'benchmark-receipts.json',load(RUN/'benchmark-status.json'))
paired=dict(count=15,pairs=12,batch_ms=300,geomean_paired_ratio=statistics.geometric_mean(r['median_paired_ratio'] for r in adjacent['records']),max_paired_ratio=max(r['median_paired_ratio'] for r in adjacent['records']))
write(OUT/'adjacent-summary.json',paired)
geo={e:statistics.geometric_mean(r['median_ms'][e] for r in primary['records']) for e in ['before','after','reference']}
write(OUT/'targeted-summary.json',dict(count=15,rounds=9,batch_ms=200,geomean_ms=geo,before_over_c=geo['before']/geo['reference'],after_over_c=geo['after']/geo['reference'],speedup=geo['before']/geo['after']))
lines=['# Fifteen targeted public reads','','Nine shuffled rounds, 200 ms per engine and case, on CPU 2. Each iteration opens a fresh handle and completes the public API operation. All complete outputs match C exactly.','','| Fixture | Operation | Before ms | After ms | C ms | After/C |','| --- | --- | ---: | ---: | ---: | ---: |']
for r in sorted(primary['records'],key=lambda r:(r['fixture'],r['mode'])):
 m=r['median_ms'];lines.append(f"| {r['fixture']} | {r['mode']} | {m['before']:.3f} | {m['after']:.3f} | {m['reference']:.3f} | {m['after']/m['reference']:.3f}× |")
lines+=['',f"Geometric mean: {geo['after']/geo['reference']:.3f}× C, from {geo['before']/geo['reference']:.3f}×. The separate twelve-pair check gives {paired['geomean_paired_ratio']:.3f}× C, with a slowest paired ratio of {paired['max_paired_ratio']:.3f}×."]
(OUT/'targeted.md').write_text('\n'.join(lines)+'\n')
for n in ['build-clients.py','run-final-runtime.py','portable/check.sh','quiet-command.py','benchmark-final.py','positive-controls.py','recheck.py']:
 shutil.copyfile(RUN/n,OUT/('portable-check.sh' if n=='portable/check.sh' else n))
for n in ['clients.json']:shutil.copyfile(RUN/n,OUT/n)
write(OUT/'validation.json',dict(verified=proof['verified'],negative_cases=len(gates),negative_cases_planned=278,mutation_run_complete=bool(receipt['complete'] and mutations['complete']),run_mutations=len(mutations['results']),run_mutations_planned=146,positive_controls=9,c_coverage=dict(lines=t[:2],functions=t[2:4],branches=t[4:]),runtime=[r['name'] for r in selected],byte_equal_before_after=116,targeted_byte_equal_c=15,baseline_commit='d4395c5d6ddaf8dd97f468592e9ef72ea4e453ee',trusted_float='Nine numerical contracts and an opaque platform capability; bodies trusted, not proved.',trusted_simd='Thirty fixed-value integer operations and feature dispatch; bodies trusted, not proved.',paired=paired,performance=perf['groups'],source_sha256={str(p.relative_to(ROOT)):sha(p) for folder in ['src','compat','trusted-float','trusted-simd'] for p in sorted((ROOT/folder).rglob('*')) if p.is_file() and p.suffix in ['.rs','.c','.h','.inc','.toml','.json']}))
print('Validated current proof, recorded mutation status, all runtime checks, C coverage and final measurements.')
