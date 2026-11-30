from pathlib import Path
import json,os,subprocess,sys,time
root=Path.cwd();out=root/'target/webp-parity';env={**os.environ,'CARGO_BUILD_JOBS':'1','CMAKE_BUILD_PARALLEL_LEVEL':'2','MAKEFLAGS':'-j2'}
for name in ['LD_LIBRARY_PATH','VTIFF_COMPAT_OUTPUT','CARGO_PROFILE_RELEASE_LTO','CARGO_PROFILE_RELEASE_CODEGEN_UNITS']:env.pop(name,None)
commands=[('native',['bash','-c','source scripts/env.sh; cargo test --locked --release --test vp8_primitives --test webp_simd'],{}),('trusted',['bash','-c','source scripts/env.sh; cargo test --locked --release -p verified-tiff-simd --test lanes'],{}),('capi-unit',['bash','-c','source scripts/env.sh; cargo test --locked -p verified-tiff-capi'],{}),('compat-final',['bash','scripts/test-compat.sh'],{}),('sanitizer-final',['bash','scripts/test-compat.sh'],{'VTIFF_SANITIZE':'1'}),('portable',['bash','target/webp-parity/portable/check.sh'],{}),('restore',['bash','scripts/build-compat.sh'],{'VTIFF_COMPAT_OUTPUT':str(out/'lib')})]
statuses={};timings={}
for name,cmd,extra in commands:
 print('Starting',name,flush=True);start=time.monotonic()
 with (out/(name+'.log')).open('w') as f:
  rc=subprocess.run(['taskset','-c','0,1',*cmd],cwd=root,env={**env,**extra},stdout=f,stderr=subprocess.STDOUT).returncode
 statuses[name]=rc;timings[name]=time.monotonic()-start
 (out/'final-runtime-status').write_text(''.join(f'{n} {v}\n' for n,v in statuses.items()));(out/'final-runtime-timings.json').write_text(json.dumps(timings,indent=2)+'\n')
 print('Finished',name,'status',rc,flush=True)
 if rc:sys.exit(rc)
