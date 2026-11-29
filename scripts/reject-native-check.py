#!/usr/bin/env python3
"""Negative semantic/acceptance checks for the native and BigTIFF primitives."""
import argparse,hashlib,json,pathlib,re,shutil,subprocess,os
root=pathlib.Path(__file__).resolve().parents[1]
changes={
 'component-swap':('native_samples.rs','out[k]=raw[at+bytes-1-k%bytes];','out[k]=raw[k];','native_samples','swap_components','assertion failed'),
 'stream-step':('native_stream.rs','let byte=c.step(s,self.cap)?;','let byte=None;','native_stream','Inflater::step','postcondition not satisfied'),
 'stream-phrase':('native_stream.rs','Ok(self.table.expand(c,out))','Ok(0usize)','native_stream','Lzw::code','postcondition not satisfied'),
 'stream-packet':('native_stream.rs','Ok((p.next,p.data,p.len,p.repeat))','Ok((p.next,p.data,0usize,p.repeat))','native_stream','packet','postcondition not satisfied'),

 'float-shuffle':('native_fp.rs','out[k]=scratch[at];','out[k]=0;','native_fp','unshuffle','invariant not satisfied'),
 'rle-alignment':('fax_frame.rs','let n=if c.aligned{(8-b.pos%8)%8}else{0};','let n=0usize;','fax_frame','begin_line','postcondition not satisfied'),
 'predictor':('native_samples.rs','let b=if first {0u64} else {previous[c]};','let b=0u64;','native_samples','convert','assertion failed'),
 'bigoffset':('container.rs','Ok(Header {little_endian:le,big,first_ifd})','Ok(Header {little_endian:le,big,first_ifd:0})','container','header','postcondition not satisfied'),
 'sos-selector':('native.rs','s[9]=2;s[10]=34;','s[9]=2;s[10]=17;','native','renumber_ojpeg_scan','postcondition not satisfied'),
}
def mutation(name):
 if name=='acceptance':
  s=(root/'src/native.rs').read_text();a=s.index('pub fn decode(');a=s.index('\n{',a);depth=0
  for b in range(a+1,len(s)):
   if s[b]=='{':depth+=1
   elif s[b]=='}':
    depth-=1
    if depth==0:break
  return 'native.rs',s[:a]+'\n{reveal(accepted); Err(Error::Invalid)}'+s[b+1:],'native','decode','postcondition not satisfied'
 file,before,after,module,function,reason=changes[name]
 s=(root/'src'/file).read_text();assert s.count(before)==1,name;s=s.replace(before,after)
 if name=='predictor':
  # A valid two-sample row must expand [1,1] to [1,2]. Keep the original
  # acceptance, pixel and suffix contracts, with a concrete counterexample.
  start=s.index('pub fn convert(');end=s.index('\npub open spec fn reversed',start)
  body=s[start:end];marker='\n    ensures '
  assert body.count(marker)==1
  concrete='ch==1,bytes==1,row_bytes==2,predict,le,out_le,raw@==seq![1u8,1],'
  body=body.replace(marker,'\n    requires '+concrete+'old(out).len()==2,\n    ensures ')
  body=body.replace('invariant valid(raw@,row_bytes,ch,bytes),','invariant '+concrete+'out.len()==2,valid(raw@,row_bytes,ch,bytes),')
  # The explicit nonlinear query has its own requires list and does not inherit
  # ch==1. In this test the branch is impossible: n <= j < n. Prove that fact
  # directly instead of repeating the generic modular arithmetic query.
  old='''assert(j%(ch as int)!=c) by(nonlinear_arith)
                    requires j<n,n as int-ch<j,ch>0,j==ch*(j/(ch as int))+j%(ch as int),n==ch*((n as int)/(ch as int))+c;'''
  assert body.count(old)==1
  body=body.replace(old,'assert(j>=n as int);assert(false);')
  s=s[:start]+'#[verifier::spinoff_prover]\n'+body+s[end:]
 return file,s,module,function,reason

def sha(path):return hashlib.sha256(path.read_bytes()).hexdigest()
def case_inputs(name):
 file,source,module,function,reason=mutation(name)
 sources={str(p.relative_to(root)):sha(p) for p in sorted((root/'src').glob('*.rs'))}
 sources['src/'+file]=hashlib.sha256(source.encode()).hexdigest()
 paths=[root/n for n in ['toolchain-lock.json','scripts/verus-core.py','scripts/env.sh']]
 for boundary in ['trusted-float','trusted-simd']:
  paths.extend(sorted((root/boundary/'src').glob('*.rs')));paths.append(root/boundary/'audit.json')
 return dict(mutated_sources_sha256=sources,tool_inputs_sha256={str(p.relative_to(root)):sha(p) for p in paths},
             module=module,function=function,reason=reason,rlimit=100,random_seed=1 if name=='predictor' else 0)

def diagnostic_ok(text,reason):
 return reason in text and not re.search(r'resource limit(?:\s+\(rlimit\))?\s+exceeded',text,re.I)

def save(receipt,records):
 temporary=receipt.with_suffix('.tmp')
 with temporary.open('w') as out:
  out.write(json.dumps(dict(results=records),indent=2)+'\n');out.flush();os.fsync(out.fileno())
 temporary.replace(receipt)
 fd=os.open(receipt.parent,os.O_RDONLY)
 try:os.fsync(fd)
 finally:os.close(fd)

def check(name,records,receipt):
 file,source,module,function,reason=mutation(name);inputs=case_inputs(name)
 log=root/'target'/('reject-native-'+name+'.log');cached=records.get(name)
 if cached and cached['inputs']==inputs and cached['rejected']:
  assert log.exists() and sha(log)==cached['log_sha256'],name
  assert diagnostic_ok(log.read_text(),reason),name
  reused=True
 else:
  dest=root/'target'/('reject-native-'+name);shutil.copytree(root/'src',dest,dirs_exist_ok=True)
  (dest/file).write_text(source)
  options=['--smt-option','smt.random_seed=1'] if name=='predictor' else []
  with log.open('w') as out:
   r=subprocess.run([os.environ['VERUS'],*options,'--crate-type','lib','--triggers-mode','silent','--rlimit','100','--verify-only-module',module,'--verify-function',function,str(dest/'lib.rs')],cwd=root,stdout=out,stderr=subprocess.STDOUT)
   out.flush();os.fsync(out.fileno())
  assert r.returncode!=0 and diagnostic_ok(log.read_text(),reason),(name,log.read_text())
  assert inputs==case_inputs(name),'Verification inputs changed during the check.'
  records[name]=dict(inputs=inputs,rejected=True,exit_code=r.returncode,log_sha256=sha(log));save(receipt,records);reused=False
 text='Native acceptance gate: rejected always-error native decoder' if name=='acceptance' else 'Native semantic gate: rejected broken '+name
 print(text+(' (reused matching checkpoint)' if reused else ''),flush=True)

def main():
 parser=argparse.ArgumentParser();parser.add_argument('--only',action='append',default=[]);args=parser.parse_args()
 names=[*changes,'acceptance'];assert all(n in names for n in args.only)
 receipt=root/'target/native-gates.json';records=json.loads(receipt.read_text())['results'] if receipt.exists() else {}
 for name in names:
  if not args.only or name in args.only:check(name,records,receipt)

if __name__=='__main__':main()
