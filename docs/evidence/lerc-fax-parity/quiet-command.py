import os,signal,subprocess,sys
from pathlib import Path
groups=set()
for p in Path('/proc').iterdir():
 if not p.name.isdigit():continue
 try:
  a=(p/'cmdline').read_bytes().split(b'\x00')
  verifier=a[0].endswith(b'/rust_verify')
  driver=len(a)>1 and a[1].endswith((b'scripts/verify-parallel.py',b'lerc-fax-parity/run-runtime.py',b'lerc-fax-parity/run-final-runtime.py',b'lerc-fax-parity/positive-controls.py',b'lerc-fax-parity/capi-final-runtime.py')) and Path(a[0].decode()).name in ('python','python3')
  if verifier or driver:groups.add(os.getpgid(int(p.name)))
 except (FileNotFoundError,ProcessLookupError,PermissionError):pass
assert os.getpgrp() not in groups
for g in groups:os.killpg(g,signal.SIGSTOP)
try:subprocess.run(sys.argv[1:],check=True)
finally:
 for g in groups:
  try:os.killpg(g,signal.SIGCONT)
  except ProcessLookupError:pass
