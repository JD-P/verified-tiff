import ast,gzip,hashlib,json,re,runpy,shutil,statistics,subprocess,tomllib
from pathlib import Path
root=Path.cwd();run=root/'target/webp-parity';out=root/'docs/evidence/webp-parity';out.mkdir(exist_ok=True)
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def load(p):return json.loads(Path(p).read_bytes())
def archive(p,data):p.write_bytes(gzip.compress(data,mtime=0))
def write(p,data):p.write_text(json.dumps(data,indent=2)+'\n')
def changes(text):
 return ast.literal_eval(next(n.value for n in ast.parse(text).body if isinstance(n,ast.Assign) and any(isinstance(t,ast.Name) and t.id=='CHANGES' for t in n.targets)))
assert subprocess.check_output(['git','-C',str(run/'baseline'),'rev-parse','HEAD'],text=True).strip()=='88b059341bf6fc0f2460952d4711da96c89cc0e7'
subprocess.run(['git','-C',str(run/'baseline'),'diff','--quiet','HEAD','--','src','compat','Cargo.toml','Cargo.lock','toolchain-lock.json','rust-toolchain.toml'],check=True)
verification=load(root/'target/verification-summary.json');receipt=load(root/'target/parallel-verification/receipt.json')
assert receipt['complete'] and len(receipt['results'])==27
assert verification['success'] and verification['errors']==0 and verification['is-verifying-entire-crate']
for manifest in (verification['core_sources_sha256'],receipt['inputs_sha256']):
 for n,h in manifest.items():assert sha(root/n)==h,n
for r in receipt['results']:assert r['exit_code']==0 and sha(root/r['log'])==r['log_sha256'],r['chunk']
raw=(root/'target/parallel-proof-gate.log').read_bytes()
gates=[s for s in raw.decode().splitlines() if re.search(r': (correctly )?rejected ',s,re.I)]
assert len(gates)==217,len(gates)
mutations=load(root/'target/run-optimization-gates.json');assert mutations['complete'] and len(mutations['results'])==85
for manifest in (mutations['core_sources_sha256'],mutations['inputs_sha256']):
 for n,h in manifest.items():assert sha(root/n)==h,n
gate_tools=runpy.run_path(str(root/'scripts/reject-run-optimization.py'),run_name='checkpoint_tools')
current_gate_code=(root/'scripts/reject-run-optimization.py').read_text();current_gate_sha=sha(root/'scripts/reject-run-optimization.py')
prior_generators={}
for digest,info in mutations.get('checkpoint_generators',{}).items():
 path=Path(info['path']);assert sha(path)==digest==info['sha256'];code=path.read_text();definitions,generator=gate_tools['mutation_generator'](code);assert definitions==gate_tools['CHANGES']
 prior_generators[digest]=(code,generator);shutil.copyfile(path,out/('checkpoint-generator-'+digest[:12]+'.py'))
for result in mutations['results']:
 change=next(c for c in gate_tools['CHANGES'] if c[0]==result['name']);source=gate_tools['mutated'](change)
 assert hashlib.sha256(source.encode()).hexdigest()==result['mutated_source_sha256']
 assert (root/'target'/('reject-run-'+result['name'])/change[1]).read_text()==source
 assert result['command_definition_sha256']==gate_tools['command_definition'](current_gate_code,result['name'])
 if result['generator_sha256']!=current_gate_sha:
  code,generator=prior_generators[result['generator_sha256']];assert generator(change)==source
  assert gate_tools['command_definition'](code,result['name'])==result['command_definition_sha256']
for name in ['webp-cache-run','webp-predict-chain','webp-alpha-prefix','vp8-direct-row-second']:
 log=run/('positive-'+name+'.log');assert '0 errors' in log.read_text() and 'Resource limit' not in log.read_text();archive(out/('positive-'+name+'.log.gz'),log.read_bytes())
archive(out/'checkpoint-rejection.log.gz',(run/'provenance-rejection.log').read_bytes())
old={c[0] for c in changes(subprocess.check_output(['git','show','88b0593:scripts/reject-run-optimization.py'],text=True))}
new=[c[0] for c in changes((root/'scripts/reject-run-optimization.py').read_text()) if c[0] not in old];assert len(new)==26
logs=[]
for r in mutations['results']:
 log=root/'target'/('reject-run-'+r['name']+'.log');assert r['exit_code']!=0 and sha(log)==r['log_sha256']
 assert not re.search(r'error\[E[0-9]+\]|resource limit(?:\s+\(rlimit\))?\s+exceeded',log.read_text(),re.I),r['name']
 logs.append((r['name']+'\n').encode()+log.read_bytes()+b'\n')
archive(out/'run-mutation-diagnostics.log.gz',b''.join(logs))
assert '4 verified, 0 errors' in (run/'carry-positive.log').read_text()
assert 'assertion failed' in (root/'target/reject-webp-spans-carry.log').read_text()
archive(out/'carry-control.log.gz',b'$ original carry update with the same concrete preconditions and assertion\n'+(run/'carry-positive.log').read_bytes()+b'\n$ broken carry update\n'+(root/'target/reject-webp-spans-carry.log').read_bytes())
archive(out/'proof-gate.log.gz',raw);archive(out/'proof-receipt.json.gz',(root/'target/parallel-verification/receipt.json').read_bytes())
for name in ['verification-summary.json','run-optimization-gates.json']:shutil.copyfile(root/'target'/name,out/name)
initial=dict(s.split() for s in (run/'runtime-status').read_text().splitlines())
final=dict(s.split() for s in (run/'final-runtime-status').read_text().splitlines())
assert all(initial[n]=='0' for n in ['core','compat','sanitizer','fuzz','upstream','fallback'])
assert set(final)=={'native','trusted','capi-unit','compat-final','sanitizer-final','portable','restore'} and set(final.values())=={'0'},final
checks=[
 ('bash scripts/test.sh','core.log',['140 complete images matched','192 encoder/reference cases','50 independent transform/group']),
 ('bash scripts/fuzz-smoke.sh 20000','fuzz.log',['iterations=20000']),
 ('python3 scripts/upstream.py','upstream.log',['# PASS:  108']),
 ('bash scripts/test-webp-simd-scalar.sh','fallback.log',['140 complete images matched','192 encoder/reference cases','50 independent transform/group','Compatibility library:']),
 ('cargo test --locked --release --test vp8_primitives --test webp_simd','native.log',['rgb_output_matches_rgba_for_every_tail_length ... ok','paired_chroma_filters_match_original_wide_kernel ... ok','wide_yuv_matches_every_input_triplet ... ok']),
 ('cargo test --locked --release -p verified-tiff-simd --test lanes','trusted.log',['12 passed; 0 failed']),
 ('cargo test --locked -p verified-tiff-capi','capi-unit.log',['zeroed_bytes_keep_bounds_and_charge ... ok','zeroed_pixels_keep_the_allocation_charge ... ok']),
 ('bash scripts/test-compat.sh','compat-final.log',['C shim hardening assertions passed']),
 ('VTIFF_SANITIZE=1 bash scripts/test-compat.sh','sanitizer-final.log',['C shim hardening assertions passed']),
 ('bash target/webp-parity/portable/check.sh','portable.log',['CPUID SSE2 = false, decoder SSE2 dispatch = false','CPUID SSE2 = true, decoder SSE2 dispatch = true','AVX2 = false','24 public TIFF reads','140 complete images matched','192 encoder/reference cases','50 independent transform/group']),
 ('VTIFF_COMPAT_OUTPUT=target/webp-parity/lib bash scripts/build-compat.sh','restore.log',['198 symbols','Compatibility library:'])]
transcripts=[]
for command,name,markers in checks:
 data=(run/name).read_bytes()
 for marker in markers:assert marker.encode() in data,(name,marker)
 transcripts.append(('$ '+command+'\n').encode()+data+b'\n')
archive(out/'runtime.log.gz',b''.join(transcripts))
for name in ['release.json.gz','performance.json','workloads.csv','final-18.json','portable/aarch64.json']:
 dest={'final-18.json':'paired-18.json','portable/aarch64.json':'aarch64.json'}.get(name,name);shutil.copyfile(run/name,out/dest)
pair=load(out/'paired-18.json');assert len(pair['records'])==18
geo={e:statistics.geometric_mean(r['median_ms'][e] for r in pair['records']) for e in ['before','after','reference']}
sum18=dict(count=18,rounds=pair['rounds'],batch_ms=pair['batch_ms'],geomean_ms=geo,before_over_c=geo['before']/geo['reference'],after_over_c=geo['after']/geo['reference'],speedup=geo['before']/geo['after'],max_after_over_c=max(r['median_ms']['after']/r['median_ms']['reference'] for r in pair['records']),raw_sha256=sha(out/'paired-18.json'),before_library_sha256=pair['before_library_sha256'],after_library_sha256=pair['after_library_sha256'])
write(out/'paired-18-summary.json',sum18)
lines=['# Eighteen targeted public reads','',f"{pair['rounds']} shuffled rounds, {pair['batch_ms']} ms per engine and case, pinned to CPU {pair['cpu']}. A fresh",'handle and the complete operation are included. Every output matches C exactly.','','| Fixture | Operation | Before ms | After ms | C ms | After/C |','| --- | --- | ---: | ---: | ---: | ---: |']
for r in sorted(pair['records'],key=lambda r:(r['fixture'],r['mode'])):
 v=r['median_ms'];lines.append(f"| {r['fixture']} | {r['mode']} | {v['before']:.3f} | {v['after']:.3f} | {v['reference']:.3f} | {v['after']/v['reference']:.3f}× |")
lines+=['',f"Geometric mean: {sum18['after_over_c']:.3f}× C time, from {sum18['before_over_c']:.3f}×. The speedup over the rebuilt baseline is {sum18['speedup']:.2f}×. The slowest ratio is {sum18['max_after_over_c']:.3f}×."]
(out/'targeted.md').write_text('\n'.join(lines)+'\n')
perf=load(out/'performance.json');data=json.load(gzip.open(out/'release.json.gz','rt'));assert perf['raw_sha256']==sha(out/'release.json.gz')
assert perf['byte_equal_before_after']==116 and perf['webp_byte_equal_c']==24
assert all(data['reference_matches_release_binary'].values())
for e,d in [('before','fresh-before-lib'),('after','lib')]:assert sha(run/d/'libtiff.so.6')==data['libraries_sha256'][e]==pair[e+'_library_sha256']
arm=load(out/'aarch64.json');expected={(r['name'],r['mode']):r['output_sha256']['reference'] for r in data['records'] if r['name'].startswith('webp-')}
assert len(expected)==len(arm['cases'])==24
assert all(r['sha256']==expected[r['fixture'],r['mode']] for r in arm['cases'])
# C-only coverage is reused for identical production C and all local includes.
coverage_commit=subprocess.check_output(['git','log','-1','--format=%H','--','docs/evidence/full-image-reader-x86/summary.json'],text=True).strip()
c_inputs=['compat/tiff_compat.c','compat/bridge.h',*subprocess.check_output(['git','ls-files','compat/*.inc','compat/include','compat/generate_fields.py','compat/generate_stubs.py'],text=True).splitlines()]
c_hashes={n:sha(root/n) for n in c_inputs}
for n,h in c_hashes.items():assert hashlib.sha256(subprocess.check_output(['git','show',coverage_commit+':'+n])).hexdigest()==h,n
coverage=load(root/'docs/evidence/full-image-reader-x86/summary.json')
write(out/'c-coverage-reuse.json',dict(scope='C-only function, line and branch coverage; Rust evidence is fresh and separate.',evidence='docs/evidence/full-image-reader-x86/summary.json',evidence_sha256=sha(root/'docs/evidence/full-image-reader-x86/summary.json'),record_commit=coverage_commit,coverage=coverage['c_coverage'],identical_c_compile_inputs_sha256=c_hashes))
adjacent=load(run/'adjacent-18.json');assert len(adjacent['records'])==18
assert adjacent['after_library_sha256']==data['libraries_sha256']['after'] and adjacent['main_results_sha256']==sha(out/'release.json.gz')
assert all(r['output_sha256']==expected[r['name'],r['mode']] and len(r['paired_ratios'])==12 and sum(order[0]=='after' for order in r['orders'])==6 for r in adjacent['records'])
adjacent_summary=dict(count=18,pairs_per_case=12,batch_ms=300,geomean_paired_ratio=statistics.geometric_mean(r['median_paired_ratio'] for r in adjacent['records']),max_paired_ratio=max(r['median_paired_ratio'] for r in adjacent['records']))
write(out/'adjacent-18-summary.json',adjacent_summary)
recheck=load(run/'regressions-recheck.json');assert recheck['main_results_sha256']==sha(out/'release.json.gz')
assert recheck['library_sha256']['after']==data['libraries_sha256']['after'] and recheck['library_sha256']['before']==data['libraries_sha256']['before']
slows={(r['name'],r['mode']) for r in data['records'] if r['group']=='main' and r['mode'] in ['native','scan','rgba','crop'] and r['ms']['after']['median']>1.10*r['ms']['before']['median']}
assert slows=={(r['name'],r['mode']) for r in recheck['records'] if (r['name'],r['mode']) in slows}
for name in ['adjacent-18.json','regressions-recheck.json']:shutil.copyfile(run/name,out/name)
with (out/'targeted.md').open('a') as f:
 f.write('\n## Independent adjacent-pair check\n\nTwelve balanced adjacent C/verified pairs per case, 300 ms per engine. These results retain the original nine-round and full-suite measurements.\n\n| Fixture | Operation | Median paired after/C | Pair Q1 | Pair Q3 |\n| --- | --- | ---: | ---: | ---: |\n')
 for r in sorted(adjacent['records'],key=lambda r:(r['name'],r['mode'])):f.write(f"| {r['name']} | {r['mode']} | {r['median_paired_ratio']:.3f}× | {r['q1_paired_ratio']:.3f}× | {r['q3_paired_ratio']:.3f}× |\n")
 f.write(f"\nGeometric mean paired ratio: {adjacent_summary['geomean_paired_ratio']:.3f}×; slowest median pair: {adjacent_summary['max_paired_ratio']:.3f}×.\n")
for src,dest in [('portable/check.sh','portable-check.sh'),('portable/probe.rs','cpu-probe.rs'),('run-final-runtime.py','run-runtime.py'),('finish-runtime.py','finish-runtime.py'),('run-final-measurements.sh','run-measurements.sh'),('quiet-command.py','quiet-command.py'),('production-library.json','production-library.json'),('recheck.py','recheck.py'),('adjacent.py','adjacent.py')]:shutil.copyfile(run/src,out/dest)
archive(out/'build.log.gz',b'$ fresh baseline\n'+(run/'fresh-before-build.log').read_bytes()+b'\n$ final benchmark library\n'+(run/'restore.log').read_bytes()+b'\n$ final default library\n'+(run/'restore-default.log').read_bytes())
production=[*sorted((root/'src').glob('*.rs')),*sorted((root/'compat/src').glob('*.rs')),*sorted((root/'trusted-simd/src').glob('*.rs')),*sorted((root/'trusted-float/src').glob('*.rs'))]
other=['Cargo.toml','Cargo.lock','rust-toolchain.toml','toolchain-lock.json','AGENTS.md','tests/vp8_primitives.rs','tests/webp_simd.rs','compat/tests/webp_compat.py','benchmarks/webp-parity.py','benchmarks/webp-parity-report.py','benchmarks/full-image-gap.py','benchmarks/reader.c','scripts/verify.sh','scripts/verify-parallel.py','scripts/verus-core.py','scripts/reject-run-optimization.py','scripts/audit.py','trusted-simd/audit.json']
manifest={str(p.relative_to(root)):sha(p) for p in production};manifest.update({n:sha(root/n) for n in other});manifest.update(receipt['inputs_sha256']);write(out/'sources.json',manifest)
shutil.copyfile(Path(__file__),out/'record-evidence.py')
portable_paths=['portable/arm-reader','portable/probe','portable/build/i586-unknown-linux-musl/release/examples/vp8-native','portable/build/i586-unknown-linux-musl/release/examples/webp-native','portable/build/aarch64-unknown-linux-musl/release/libverified_tiff_capi.a','portable/arm-c/tiff_compat.o','portable/arm-c/stubs.o','portable/arm-c/reader.o']
write(out/'portable-binaries.json',{n:sha(run/n) for n in portable_paths})
summary=dict(baseline='88b059341bf6fc0f2460952d4711da96c89cc0e7',fresh_baseline=True,reference='libtiff 4.7.1 with libwebp 1.6.0',platform=perf['cpu_model'],whole_crate_verified=verification['verified'],verification_errors=verification['errors'],rlimit=100,rejected_mutations=len(gates),all_proof_gate_chunks=27,new_negative_checks=new,run_optimization_gates=85,carry_gate_control=dict(original_verified=4,original_errors=0,mutant='assertion failed',rlimit=100),checkpoint_reuse=dict(generator_hashes=list(prior_generators),validation='Identical current generated sources and per-case command definitions; all production and trusted inputs unchanged.'),trusted_simd_numerical_operations=29,trusted_simd_availability_queries=1,trusted_simd_bodies='Assumed numerical contracts, not verified intrinsic bodies.',trusted_float=verification['trusted_float'],trusted_simd=verification['trusted_simd'],adjacent_targeted=adjacent_summary,regression_rechecks=[dict(name=r['name'],mode=r['mode'],after_over_before=r['median_ms']['after']/r['median_ms']['before']) for r in recheck['records'] if (r['name'],r['mode']) in slows],runtime_checks=[c for c,_,_ in checks],initial_runtime_status={n:initial[n] for n in ['core','compat','sanitizer','fuzz','upstream','fallback']},final_runtime_status=final,byte_equal_to_baseline=116,webp_reads_matching_c=24,pentium_iii=dict(sse2=False,avx2=False,lossy_images=140,lossless_cases=242),core2=dict(sse2=True,avx2=False,lossy_images=140,lossless_cases=242),aarch64=dict(cpu=arm['cpu'],public_webp_reads_matching_c=24,reader_sha256=arm['reader_sha256']),release_profile=tomllib.loads((root/'Cargo.toml').read_text())['profile']['release'],emulators={n:subprocess.check_output([root/'target/webp-fixes/usr/bin'/exe,'--version'],text=True).splitlines()[0] for n,exe in [('i586','qemu-i386'),('aarch64','qemu-aarch64')]},tools=dict(rustc=subprocess.check_output([root/'.tools/rustup/toolchains/1.98.1-x86_64-unknown-linux-gnu/bin/rustc','--version'],text=True).strip(),cc=subprocess.check_output(['cc','--version'],text=True).splitlines()[0],zig_version=subprocess.check_output([root/'target/webp-fixes/zig/ziglang/zig','version'],text=True).strip(),zig_sha256=sha(root/'target/webp-fixes/zig/ziglang/zig'),verus=verification['verus']),evidence_sha256={p.name:sha(p) for p in sorted(out.iterdir()) if p.name!='validation.json'})
write(out/'validation.json',summary)
print('Validated:',verification['verified'],'obligations;',len(gates),'rejected mutations;',len(pair['records']),'targeted reads;',perf['groups']['main']['count'],'main decode workloads.')
