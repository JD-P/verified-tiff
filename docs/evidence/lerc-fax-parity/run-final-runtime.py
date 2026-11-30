from pathlib import Path
import json,os,subprocess,sys,time
root=Path.cwd();out=root/'target/lerc-fax-parity';env={**os.environ,'CARGO_BUILD_JOBS':'1','CMAKE_BUILD_PARALLEL_LEVEL':'2','MAKEFLAGS':'-j2'}
for n in ['LD_LIBRARY_PATH','LD_PRELOAD','VTIFF_COMPAT_OUTPUT','CARGO_TARGET_DIR','RUSTFLAGS']:env.pop(n,None)
commands=[
 ('core-final',['bash','scripts/test.sh'],{}),
 ('capi-unit-final',['bash','-c','source scripts/env.sh; cargo test --locked -p verified-tiff-capi'],{}),
 ('compat-final',['bash','scripts/test-compat.sh'],{'VTIFF_COMPAT_OUTPUT':str(out/'lib')}),
 ('sanitizer-final',['bash','scripts/test-compat.sh'],{'VTIFF_COMPAT_OUTPUT':str(out/'sanitizer'),'VTIFF_SANITIZE':'1','ASAN_OPTIONS':'detect_leaks=0:abort_on_error=1'}),
 ('webp-scalar-final',['bash','scripts/test-webp-simd-scalar.sh'],{}),
 ('lerc-fax-scalar-final',['bash','-c','source scripts/env.sh; cargo test --locked --release --features force-scalar --test lerc_numeric --test lerc_packed --test lerc_checksum --test native_fax --test deflate_lookup; cargo test --locked --release -p verified-tiff-simd --features force-scalar --test lanes'],{}),
 ('portable-final',['bash','target/lerc-fax-parity/portable/check.sh'],{}),
 ('fuzz-final',['bash','scripts/fuzz-smoke.sh','20000'],{}),
 ('c-coverage-final',['bash','scripts/test-c-coverage.sh'],{'VTIFF_COVERAGE_OUTPUT':str(out/'c-coverage')}),
 ('restore-final',['bash','scripts/build-compat.sh'],{'VTIFF_COMPAT_OUTPUT':str(out/'lib')})]

records=[]
for name,cmd,extra in commands:
 print('Starting',name,flush=True);start=time.monotonic();log=out/('runtime-'+name+'.log')
 with log.open('w') as f:rc=subprocess.run(['taskset','-c','0,1',*cmd],cwd=root,env={**env,**extra},stdout=f,stderr=subprocess.STDOUT).returncode
 records.append(dict(name=name,command=cmd,env=extra,exit_code=rc,seconds=time.monotonic()-start,log=str(log.relative_to(root))))
 (out/'final-runtime-status.json').write_text(json.dumps(records,indent=2)+'\n');print('Finished',name,'status',rc,flush=True)
 if rc:sys.exit(rc)
