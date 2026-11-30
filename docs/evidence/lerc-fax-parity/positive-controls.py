from pathlib import Path
import hashlib,json,os,re,runpy,shutil,subprocess
root=Path.cwd();out=root/'target/lerc-fax-parity';scope=runpy.run_path(str(root/'scripts/reject-run-optimization.py'),run_name='positive_tools')
names=['webp-cache-run','webp-predict-chain','webp-alpha-prefix','vp8-direct-row-second'];jobs=[]
for name in names:
 c=next(c for c in scope['CHANGES'] if c[0]==name);_,file,before,after,module,function,*_=c
 text=scope['mutated'](c);assert text.count(after)==1
 jobs.append((name,file,module,function,text.replace(after,before,1)))
s=(root/'src/webp_spans.rs').read_text();s=s.replace('pub(super) fn predict(', '#[verifier::spinoff_prover]\npub(super) fn predict(')
marker='    requires t.valid(),t.kind==0,1<=n,';assert s.count(marker)==1
s=s.replace(marker,'    requires t.width==3,t.height==2,t.bits==2,t.offset==0,mode==4,n==2,x==1,y==1,start==4,\n        old(out).len()==6,old(out)@[0]@[0]==0u8,old(out)@[1]@[0]==1u8,\n        t.valid(),t.kind==0,1<=n,')
before='out[k]=v;left=v;tl=top;k=k+1;';assert s.count(before)==1
s=s.replace(before,before+'\n        assert(tl[0]==top[0]);',1)
jobs.append(('carry','webp_spans.rs','webp_spans','predict',s));jobs.append(('fax-prefix','fax_pair.rs','fax_pair','one',(root/'src/fax_pair.rs').read_text()));
for name,file,module,function in [('deflate-range','deflate_bits.rs','deflate_bits','Huff::read_window'),('deflate-short-header','huffman_prefix.rs','huffman_prefix','build_four'),('deflate-header','deflate_header.rs','deflate_header','dynamic')]:
 jobs.append((name,file,module,function,(root/'src'/file).read_text()))
records=[]
for name,file,module,function,source in jobs:
 dest=out/'positive-controls'/name;shutil.copytree(root/'src',dest,dirs_exist_ok=True);(dest/file).write_text(source);log=out/('positive-'+name+'.log')
 cmd=[os.environ.get('VERUS',str(root/'scripts/verus-core.py')),'--crate-type','lib','--triggers-mode','silent','--rlimit','100','--multiple-errors','0','--verify-only-module',module,'--verify-function',function,str(dest/'lib.rs')]
 with log.open('w') as f:rc=subprocess.run(cmd,cwd=root,stdout=f,stderr=subprocess.STDOUT).returncode
 text=log.read_text();m=re.search(r'(\d+) verified, 0 errors',text);assert rc==0 and m and int(m[1])>=1 and 'Resource limit' not in text,(name,rc,text)
 records.append(dict(name=name,command=cmd,exit_code=rc,verified=int(m[1]),positive_source_sha256=hashlib.sha256(source.encode()).hexdigest(),log=str(log.relative_to(root)),log_sha256=hashlib.sha256(log.read_bytes()).hexdigest()))
 (out/'positive-controls.json').write_text(json.dumps(dict(generator_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),core_sources_sha256={str(p.relative_to(root)):hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted((root/'src').glob('*.rs'))},records=records),indent=2)+'\n');print('Correct body passed its control:',name,flush=True)
