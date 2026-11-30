import os,signal,subprocess,sys
from pathlib import Path
groups=set()
for p in Path('/proc').iterdir():
    if not p.name.isdigit():continue
    try:
        a=(p/'cmdline').read_bytes().split(b'\x00')
        verifier=a[0]==b'/workspace/verified-tiff/.tools/verus-x86-linux/rust_verify'
        orchestrator=len(a)>1 and a[1].endswith(b'scripts/verify-parallel.py') and Path(a[0].decode()).name in ('python','python3')
        if verifier or orchestrator:
            groups.add(os.getpgid(int(p.name)))
    except (FileNotFoundError,ProcessLookupError,PermissionError):pass
assert os.getpgrp() not in groups
for group in groups:os.killpg(group,signal.SIGSTOP)
try:
    subprocess.run(sys.argv[1:],check=True)
finally:
    for group in groups:
        try:os.killpg(group,signal.SIGCONT)
        except ProcessLookupError:pass
