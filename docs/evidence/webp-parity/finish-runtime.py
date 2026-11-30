from pathlib import Path
import json,os,subprocess,sys,time
out=Path('target/webp-parity');env={**os.environ,'CARGO_BUILD_JOBS':'1','CMAKE_BUILD_PARALLEL_LEVEL':'2','MAKEFLAGS':'-j2'}
for n in ['LD_LIBRARY_PATH','VTIFF_COMPAT_OUTPUT']:env.pop(n,None)
status=dict(s.split() for s in (out/'final-runtime-status').read_text().splitlines());timings=json.loads((out/'final-runtime-timings.json').read_text())
for name,extra,cmd in [('portable',{},['bash',str(out/'portable/check.sh')]),('restore',{'VTIFF_COMPAT_OUTPUT':str(out.resolve()/'lib')},['bash','scripts/build-compat.sh'])]:
 print('Starting',name,flush=True);start=time.monotonic()
 with (out/(name+'.log')).open('w') as f:rc=subprocess.run(['taskset','-c','0,1',*cmd],env={**env,**extra},stdout=f,stderr=subprocess.STDOUT).returncode
 status[name]=str(rc);timings[name]=time.monotonic()-start
 (out/'final-runtime-status').write_text(''.join(f'{n} {v}\n' for n,v in status.items()));(out/'final-runtime-timings.json').write_text(json.dumps(timings,indent=2)+'\n')
 print('Finished',name,'status',rc,flush=True)
 if rc:sys.exit(rc)
