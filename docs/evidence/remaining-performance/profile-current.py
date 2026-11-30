import datetime,gzip,hashlib,json,os,pathlib,subprocess
root=pathlib.Path.cwd();out=root/'target/remaining-performance';data=json.load(gzip.open(root/'docs/evidence/webp-parity/release.json.gz','rt'))
cases=[('lerc-uint16-tiled','native'),('jpeg-texture','native'),('webp-lossy-texture','native'),('original-lzw-single-strip.tiff','native'),('original-testfax4.tiff','rgba'),('float32-deflate-p3','native'),('noise-zstd','native'),('jpeg-smooth','native')]
records=[]
for name,mode in cases:
 row=next(r for r in data['records'] if r['name']==name and r['mode']==mode and r['group']=='main');item=dict(name=name,mode=mode,file=row['file'],benchmark_ms={e:row['ms'][e]['median'] for e in ['after','reference']},profiles={})
 for e in ['after','reference']:
  env=dict(os.environ);env.pop('LD_LIBRARY_PATH',None);env.pop('LD_PRELOAD',None)
  if e=='after':env['LD_LIBRARY_PATH']=str(root/'target/webp-parity/lib')
  exe=root/('target/webp-entropy/reader-after' if e=='after' else 'target/reader-benchmark/reference');dest=out/(name+'-'+mode+'-'+e+'.json')
  cmd=['taskset','-c','2','python3','benchmarks/profile.py','--output',str(dest),str(exe),row['file'],mode,'2500','memory']
  with dest.with_suffix('.log').open('w') as log:subprocess.run(cmd,env=env,check=True,stdout=log,stderr=subprocess.STDOUT)
  p=json.loads(dest.read_text());assert p['diagnostic_run']['hash']==row['samples'][e][0]['hash'];item['profiles'][e]=p
  print(name,mode,e,[(round(x['percent'],1),x['function']) for x in p['functions'][:5]],flush=True)
 records.append(item)
 receipt=dict(implementation_commit=subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),date=datetime.datetime.now(datetime.timezone.utc).isoformat(),cpu_model=next(s.split(':',1)[1].strip() for s in pathlib.Path('/proc/cpuinfo').read_text().splitlines() if s.startswith('model name')),cpu=2,method='Flat self CPU samples of unchanged release binaries; diagnostic timings are not used as benchmarks.',benchmark_sha256=hashlib.sha256((root/'docs/evidence/webp-parity/release.json.gz').read_bytes()).hexdigest(),library_sha256=hashlib.sha256((root/'target/webp-parity/lib/libtiff.so.6').read_bytes()).hexdigest(),records=records)
 (out/'profiles.json.gz').write_bytes(gzip.compress(json.dumps(receipt,separators=(',',':')).encode(),mtime=0))
