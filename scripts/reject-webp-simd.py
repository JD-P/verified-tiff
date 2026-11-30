#!/usr/bin/env python3
"""Trusted lane semantics do not excuse wrong composition or preconditions."""
import argparse,os,pathlib,re,shutil,subprocess
root=pathlib.Path(__file__).resolve().parents[1]
changes={
 'butterfly':('vp8_transform','pass4','[add(ac,v),add(amc,u),sub(amc,u),sub(ac,v)]','[sub(ac,v),add(amc,u),sub(amc,u),sub(ac,v)]'),
 'transpose':('vp8_transform','transpose','[t[0][0],t[1][0],t[2][0],t[3][0]]','[t[0][0],t[2][0],t[1][0],t[3][0]]'),
 'rounding':('vp8_transform','rounded_rows','verified_tiff_simd::shift3(h[0])','verified_tiff_simd::shift3(h[1])'),
 'color-rounding':('vp8_color','rgb8','let r=verified_tiff_simd::yuv8(y,u,v);','let mut wrong=y;wrong[0]^=1;let r=verified_tiff_simd::yuv8(wrong,u,v);'),
 'color-order':('vp8_color','rgb8','let r=verified_tiff_simd::yuv8(y,u,v);','let r=verified_tiff_simd::yuv8(y,v,u);'),
 'color-position':('vp8_color','pixels8','let r=rgb8(yy,u,v);','yy[1]=yy[0];let r=rgb8(yy,u,v);'),
 'color-tail':('native_vp8','render_row','&& w-x>=8','&& true'),
 'lane-range':('vp8_transform','pass4','0<=limit<=200000,0<=bias<=4','0<=limit<=4000000,0<=bias<=4'),
}
parser=argparse.ArgumentParser();parser.add_argument('--only',action='append',default=[]);args=parser.parse_args()
assert all(name in changes for name in args.only)
for name,(module,function,before,after) in changes.items():
 if args.only and name not in args.only:continue
 dest=root/'target'/('reject-webp-simd-'+name);shutil.copytree(root/'src',dest,dirs_exist_ok=True)
 p=dest/(module+'.rs');s=p.read_text();assert s.count(before)==1;s=s.replace(before,after)
 # Concrete YUV lanes expose the one-unit rounding error without an expensive
 # unconstrained counterexample search. The original contract is unchanged.
 if function=='rgb8':
  signature='pub(super) fn rgb8(y:[u8;8],u:[u8;8],v:[u8;8]) -> (r:[[u8;4];8])'
  s=s.replace(signature, '#[verifier::spinoff_prover]\n'+signature+'\n    requires y==[27u8,27,27,27,27,27,27,27],u==[128u8,128,128,128,128,128,128,128],v==[156u8,156,156,156,156,156,156,156],')
 if name=='color-position':
  s=s.replace('pub(super) fn pixels8(', '#[verifier::spinoff_prover]\npub(super) fn pixels8(')
  # A valid 8x2 YUV420 image with distinct Y samples supplies a concrete
  # counterexample. Keep the original sample postcondition and coordinate
  # mutation and constrain the entry geometry.
  concrete='w==8,h==2,pw==8,ph==2,k==0,x==0,y==0,p@==seq![16u8,32,48,64,80,96,112,128,16,32,48,64,80,96,112,128,128,128,128,128,128,128,128,128],'
  entry='    requires 1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,\n'
  assert s.count(entry)==1
  s=s.replace(entry, '    requires '+concrete+'\n        '+entry.strip().removeprefix('requires ')+'\n')
 p.write_text(s)
 log=root/'target'/('reject-webp-simd-'+name+'.log')
 with log.open('w') as f:
  r=subprocess.run([os.environ['VERUS'],'--crate-type','lib','--triggers-mode','silent','--rlimit','100','--verify-only-module',module,'--verify-function',function,str(dest/'lib.rs')],cwd=root,stdout=f,stderr=subprocess.STDOUT)
 diagnostic=log.read_text()
 expected=['precondition not satisfied'] if name=='lane-range' else ['postcondition not satisfied','invariant not satisfied','assertion failed']
 if name=='color-tail':expected+=['precondition not satisfied']
 assert r.returncode!=0 and not re.search(r'resource limit(?:\s+\(rlimit\))?\s+exceeded',diagnostic,re.I) and any(x in diagnostic for x in expected),(name,diagnostic)
 print('WebP SIMD gate: rejected broken '+name,flush=True)
