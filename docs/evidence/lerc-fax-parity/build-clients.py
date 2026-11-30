from pathlib import Path
import hashlib,json,subprocess,gzip
root=Path.cwd();out=root/'target/lerc-fax-parity';source=root/'benchmarks/reader.c'
original=source.read_text();needle='?"rmOc":"rmc"';assert original.count(needle)==1
derived=out/'reader-defaults.c';derived.write_text(original.replace(needle,'?"rmOc":"rm"'))
commands=[]
for e,lib in [('before',out/'before-lib'),('after',out/'lib')]:
 for defaults,src in [(False,source),(True,derived)]:
  exe=out/(e+('-defaults' if defaults else ''));cmd=['cc','-std=c11','-O3','-g','-Wall','-Wextra','-Werror','-DVERIFIED_ADAPTER','-I'+str(root/'compat/include'),str(src),'-L'+str(lib),'-Wl,-rpath,'+str(lib),'-ltiff','-o',str(exe)];subprocess.run(cmd,check=True);commands.append(cmd)
release=json.load(gzip.open(root/'docs/evidence/one-pass-x86/results.json.gz','rt'))
for path,key in [(root/'target/reader-benchmark/reference','libtiff'),(root/'target/run-optimization/libtiff-defaults','libtiff-defaults')]:
 assert hashlib.sha256(path.read_bytes()).hexdigest()==release['metadata']['binary_sha256'][key]
(out/'clients.json').write_text(json.dumps(dict(commands=commands,common_source_sha256=hashlib.sha256(source.read_bytes()).hexdigest(),defaults_source_sha256=hashlib.sha256(derived.read_bytes()).hexdigest()),indent=2)+'\n')
