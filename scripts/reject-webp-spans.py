#!/usr/bin/env python3
"""Reject incorrect WebP filter arithmetic, SIMD composition, projection and span selection."""
import argparse,os,pathlib,shutil,subprocess
root=pathlib.Path(__file__).resolve().parents[1]
changes={
 'alpha-literal':('webp_green','decode','token.rgba[1]','token.rgba[0]'),
 'alpha-index':('webp_green','palette_entry','    entry\n}', '    entry ^ 1\n}'),
 'wide-edge':('vp8_filter_bytes','rows','edge16(input,simple,edge,limit,inner,threshold)','edge16(input,simple,!edge,limit,inner,threshold)'),
 'flat-edge':('vp8_filter_lanes','flat','    taps[2]==taps[5] && taps[3]==taps[4]\n}', '    taps[2]!=taps[5] && taps[3]==taps[4]\n}'),
 'tile-end':('webp_spans','select','let n=if rem<t.width-x{rem}else{t.width-x};','let n=t.width-x;'),
 'carry':('webp_spans','predict','out[k]=v;left=v;tl=top;k=k+1;','out[k]=v;left=v;k=k+1;'),
 'store':('webp_spans','write4','out[k+j]=v[j];','out[k+j]=v[0];'),
 'green':('webp_simd','green4','let v=verified_tiff_simd::add_second_byte(a);','let v=verified_tiff_simd::add_second_byte([a[1],a[0],a[2],a[3]]);'),
 'cross-color':('webp_simd','color4','signed_product_shift5([m[0];4],red)','signed_product_shift5([m[1];4],red)'),
 'predictor':('webp_simd','predict12','clamp_add_sub(left,top,top_left)','clamp_add_sub(left,top_left,top)'),
 'tail':('webp_spans','colors','while k<end','while k+1<end'),
}
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--only',choices=changes,help='run one mutation during development')
args=parser.parse_args()
for name,(module,function,before,after) in changes.items():
 if args.only and name!=args.only:continue
 dest=root/'target'/('reject-webp-spans-'+name);shutil.copytree(root/'src',dest,dirs_exist_ok=True)
 p=dest/(module+'.rs');s=p.read_text()
 # The colors and predictor functions both have this loop spelling.
 if name=='tail':
  start=s.index('pub(super) fn colors');end=s.index('pub(super) fn predict',start)
  body=s[start:end];assert body.count(before)==1;s=s[:start]+body.replace(before,after)+s[end:]
 else:assert s.count(before)==1;s=s.replace(before,after)
 if name=='wide-edge':
  marker='    requires limit<255,N==8 || N==16,'
  assert s.count(marker)==1
  s=s.replace(marker,'    requires N==16,!simple,edge,limit==20,inner==16,threshold==2,\n        forall|r:int,j:int|0<=r<8 && 0<=j<N ==> #[trigger] taps@[r]@[j]==if r<4{100u8}else{104u8},\n        limit<255,N==8 || N==16,')
 if name=='carry':
  # A two-pixel mode-4 span must carry the first top pixel into the next
  # top-left value. Keep a concrete, satisfiable instance so the enlarged
  # optimized predictor is rejected semantically at the standard rlimit.
  s=s.replace('pub(super) fn predict(', '#[verifier::spinoff_prover]\npub(super) fn predict(')
  marker='    requires t.valid(),t.kind==0,1<=n,'
  assert s.count(marker)==1
  s=s.replace(marker,'    requires t.width==3,t.height==2,t.bits==2,t.offset==0,mode==4,n==2,x==1,y==1,start==4,\n        old(out).len()==6,old(out)@[0]@[0]==0u8,old(out)@[1]@[0]==1u8,\n        t.valid(),t.kind==0,1<=n,')
  # Expose the existing carry invariant at the update itself, before the
  # larger whole-span equality query. This assertion also holds unchanged
  # when the original tl=top update is present.
  s=s.replace(after,after+'\n        assert(tl[0]==top[0]);',1)
 p.write_text(s);log=root/'target'/('reject-webp-spans-'+name+'.log')
 with log.open('w') as f:
  command=[os.environ['VERUS'],'--crate-type','lib','--triggers-mode','silent','--rlimit','100']
  if name=='carry':command+=['--multiple-errors','0']
  r=subprocess.run([*command,'--verify-only-module',module,'--verify-function',function,str(dest/'lib.rs')],cwd=root,stdout=f,stderr=subprocess.STDOUT)
 text=log.read_text()
 expected=['precondition not satisfied'] if name=='tile-end' else ['postcondition not satisfied','invariant not satisfied','assertion failed']
 assert r.returncode!=0 and 'Resource limit' not in text and any(x in text for x in expected),(name,text)
 print('WebP span gate: rejected broken '+name,flush=True)
