#!/usr/bin/env python3
"""Import the explicitly trusted FP crate, then verify the decoder normally.

This does not remove/replace any verifier flags. --no-cheating is incompatible
with these imported assumptions and is not claimed. The dependency's nine numerical contracts
and platform capability are trusted; its build log is NOT a proof of their bodies.
"""
import fcntl,hashlib,json,os,pathlib,platform,subprocess,sys
from bootstrap import LOCK, host_target
root=pathlib.Path(__file__).resolve().parents[1]
host=host_target()
package=root/'.tools'/('verus-'+host)
native=(package/'version.json').is_file()
if platform.system()!='Linux':
 sys.exit('This project pins Linux verification tools.')
if native:
 info=json.loads((package/'version.json').read_text())
 if (info.get('verus',{}).get('commit')!=LOCK['verus_commit'] or
     info.get('native_build',{}).get('host')!=host or
     info.get('native_build',{}).get('vstd_verified') is not True):
  sys.exit('Native Verus receipt does not match this host and pinned commit. Rebuild with python3 scripts/build-verus.py.')
elif host==LOCK['platform']:
 package=root/'.tools/verus-x86-linux'
else:
 sys.exit('Native Verus is not installed for this host. Run python3 scripts/build-verus.py. No proofs were run here.')
real=package/'verus'
if not real.is_file():
 sys.exit('Pinned Verus not installed. Run python3 scripts/bootstrap.py or python3 scripts/build-verus.py.')
if any(a in sys.argv for a in ['--version','--help','-h']):os.execv(real,[str(real),*sys.argv[1:]])
# Limit native proof workers on small ARM hosts. All contracts and solver
# limits are unchanged; an explicit caller thread count takes precedence.
worker_count=int(os.environ.get('VTIFF_VERUS_THREADS','1'))
if not 1<=worker_count<=4:sys.exit('VTIFF_VERUS_THREADS must be between 1 and 4.')
workers=['--num-threads',str(worker_count)] if native and host.startswith('aarch64-') and not any(a=='--num-threads' or a.startswith('--num-threads=') for a in sys.argv) else []
imports=[]
for name,modules,trust in [
 ('float',['lib.rs','model.rs','cpu.rs'],'Nine numerical contracts and a platform capability are trusted; bodies are not verified.'),
 ('simd',['lib.rs','cpu.rs'],'Thirty-three fixed-size SIMD numerical operation contracts and CPU dispatch are trusted; bodies are not verified.')]:
 folder=root/('target/trusted-'+name);folder.mkdir(parents=True,exist_ok=True)
 sources=[root/('trusted-'+name)/'src'/m for m in modules]
 paths=sources+[root/'toolchain-lock.json',pathlib.Path(__file__),package/'version.json']
 key=hashlib.sha256(b''.join(p.read_bytes() for p in paths)).hexdigest()
 rlib=folder/('libverified_tiff_'+name+'.rlib');vir=folder/(name+'.vir');receipt=folder/'build.json'
 with (folder/'build.lock').open('w') as lock:
  fcntl.flock(lock,fcntl.LOCK_EX)
  old=json.loads(receipt.read_text()) if receipt.exists() else {}
  if old.get('key')!=key or not rlib.exists() or not vir.exists():
   args=[str(real),*workers,'--crate-type','lib','--crate-name','verified_tiff_'+name,'--compile','--export',str(vir),str(sources[0]),'-o',str(rlib)]
   with (folder/'build.log').open('w') as log:
    result=subprocess.run(args,cwd=root,stdout=log,stderr=subprocess.STDOUT)
   if result.returncode:
    sys.stderr.write((folder/'build.log').read_text());sys.exit(result.returncode)
   receipt.write_text(json.dumps(dict(key=key,trust=trust,source_sha256={str(p.relative_to(root)):hashlib.sha256(p.read_bytes()).hexdigest() for p in sources},rlib_sha256=hashlib.sha256(rlib.read_bytes()).hexdigest(),vir_sha256=hashlib.sha256(vir.read_bytes()).hexdigest()),indent=2)+'\n')
 imports+=['--extern','verified_tiff_'+name+'='+str(rlib),'--import','verified_tiff_'+name+'='+str(vir)]
os.execv(real,[str(real),*workers,*imports,*sys.argv[1:]])
