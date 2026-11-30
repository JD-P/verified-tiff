#!/usr/bin/env python3
"""Semantic rejection gates for independently implemented run optimizations."""
import argparse, concurrent.futures, hashlib, json, os, pathlib, re, shutil, subprocess
ROOT=pathlib.Path(__file__).resolve().parents[1]
# name, file, exact production operation, deliberate defect, module, function,
# optional anchor limiting a repeated operation to its owning implementation.
CHANGES=[
('stored-stream-output','native_stream.rs','output[written]=value;written=written+1;left=left-1;i=i+1;','output[written]=value^1u8;written=written+1;left=left-1;i=i+1;','native_stream','Inflater::pull'),
('stored-stream-work','native_stream.rs','// Reserve stored bytes once.\n                spend(budget,2*n)?;','// Reserve stored bytes once.\n                spend(budget,n)?;','native_stream','Inflater::pull','if c.mode==1 && c.left>0'),
('match-segment-output','deflate.rs','copy_byte_run(&self.ring,src,out,base,n,false);','copy_byte_run(&self.ring,src,out,base,n,true);','deflate','Cursor::copy_run'),
('stored-segment-output','deflate.rs','copy_byte_run(s,self.bits.at,out,base,n,false);','copy_byte_run(s,self.bits.at,out,base,n,true);','deflate','Cursor::copy_run'),
('stored-byte','deflate.rs','let byte=s[self.bits.at];self.bits.at=self.bits.at+1;self.left=self.left-1;','let byte=s[self.bits.at]^1u8;self.bits.at=self.bits.at+1;self.left=self.left-1;','deflate','Cursor::stored_byte'),
('ring-destination','deflate.rs','copy_byte_run(bytes,0,&mut self.ring,dst,n,false);','copy_byte_run(bytes,0,&mut self.ring,0,n,false);','deflate','Cursor::append_block'),
('adler-fold','deflate.rs','b += 4*a + 4*x + 3*y + 2*z + t;','b += 4*a + 4*x + 3*y + z + t;','deflate','checksum_span'),
('stored-source','deflate.rs','copy_byte_run(s,self.bits.at,out,base,n,false);','copy_byte_run(s,if self.bits.at>0{self.bits.at-1}else{0},out,base,n,false);','deflate','Cursor::copy_run'),
('stored-advance','deflate.rs','if self.mode==1{self.bits.at=self.bits.at+n;}','if self.mode==1{self.bits.at=self.bits.at;}','deflate','Cursor::copy_run'),
('fax-inversion','fax_tiff.rs','copy_strip(g,k,pixels,output,f.photo==0);','copy_strip(g,k,pixels,output,f.photo!=0);','fax_tiff','scatter_segment'),
('fax-capture-charge','reader.rs','spend(budget,fax.decode_work_limit())?;','spend(budget,0)?;','reader','read_native_fax_strip'),
('fax-capture-pixels','fax_segment.rs','let capture=p.pixels<=pixels.len();','let capture=false;','fax_segment','validate'),
('fax-vertical-mode','fax_row.rs','if v==1 {return Ok((0,p));}','if v==1 {return Ok((1,p));}','fax_row','read_mode'),
('lerc-packed-nine','lerc_bits.rs','data[k+j]=value;','data[k+j]=value^1u32;','lerc_bits','unpack_bytes'),
('lerc-fletcher-weight','lerc_checksum.rs','b=reduce(b+4*a+4*x+3*y+2*z+t);','b=reduce(b+4*a+4*x+3*y+z+t);','lerc_checksum','compute'),
('jpeg-strip-inversion','jpeg_tiff.rs','copy_strip(g,k,pixels,output,false);','copy_strip(g,k,pixels,output,true);','jpeg_tiff','scatter_segment'),
('fax-bit-order','fax_bits.rs','let n=if b.lsb!=0 {b.pos%8} else {7-b.pos%8};','let n=if b.lsb==0 {b.pos%8} else {7-b.pos%8};','fax_bits','bit'),
('webp-plan-budget','native_webp.rs','let fee=prepare_cost(self.input.len(),w,h)?;spend(budget,fee)?;','let fee=prepare_cost(self.input.len(),w,h)?;spend(budget,0)?;','native_webp','LosslessPlan::decode'),
('webp-order','huffman_prefix.rs','symbols[slot] = i as u16;','symbols[slot] = 0;','huffman_prefix','order'),
('webp-unused-count','webp_huffman.rs','counts[0]=counts[0]+2328-alphabet;','counts[0]=counts[0];','webp_huffman','Huff::build'),
('webp-lookahead','webp_huffman.rs','let key=ranges::key(look);','let key=ranges::key(look)^1;','webp_huffman','Huff::lookup'),
('webp-cache-run','webp_cache.rs','if i==0 || value!=previous {','if i==0 {','webp_cache','update'),
('webp-predict-chain','webp_simd.rs','let l=packed(left);let b=packed(tl);','let l=packed(left);let b=packed(left);','webp_simd','predict12x4'),
('vp8-block-mode','vp8_predict.rs','3=>pattern(e,3)','3=>pattern(e,4)','vp8_predict','block4'),
('vp8-block-store','vp8_render.rs','let b=[delta[k],delta[k+1],delta[k+2],delta[k+3]];','let b=[delta[k+1],delta[k+1],delta[k+2],delta[k+3]];','vp8_render','write'),
('vp8-chroma-rows','vp8_color.rs','upsample8(upper,lower,odd)','upsample8(lower,upper,odd)','vp8_color','interior8'),
('vp8-filter-input','vp8_filter_bytes.rs','prefix.copy_from_slice(&taps[k]);','prefix.copy_from_slice(&taps[0]);','vp8_filter_bytes','rows'),
('vp8-block-reset','vp8_residual.rs','m.blocks=[[0i32;16];24];','m.blocks=[[1i32;16];24];','vp8_residual','reset'),
('vp8-main-mode','vp8_modes.rs','if side{if leaf{1u8}else{3}}else{if leaf{2}else{0}}','if side{if leaf{1u8}else{2}}else{if leaf{2}else{0}}','vp8_modes','main_mode'),
('vp8-zero-scratch','native_vp8.rs','if !ZEROED {zero(area);}','if ZEROED {zero(area);}','native_vp8','decode_yuv_impl'),
('webp-wide-rgb','native_webp.rs','{verified_tiff_simd::compact_rgb64(a)}','{let mut b=a;b[0]=b[0]^1;verified_tiff_simd::compact_rgb64(b)}','native_webp','compact_rgb64'),
('vp8-uv-second-half','vp8_filter_lanes.rs','paint(vp,base,stride,pitch,tb,hi,simple,edge,limit,inner,threshold);','paint(vp,base,stride,pitch,tb,lo,simple,edge,limit,inner,threshold);','vp8_filter_lanes','run_pair'),
('vp8-packed-color','vp8_color.rs','let r=verified_tiff_simd::yuv32_rgb(y,u,v);','let r=verified_tiff_simd::yuv32_rgb(y,v,u);','vp8_color','rgb32_packed'),
('vp8-rgb-pair-second','vp8_rgb.rs','crate::vp8_pairs::render_rgb(p,pw,ph,w,h,x,y,first,second);','crate::vp8_pairs::render_rgb(p,pw,ph,w,h,x,y,second,first);','vp8_rgb','group32'),
('vp8-rgb-work','native_vp8.rs','let fee=mul(n,1000)?;spend(budget,fee)?;','let fee=mul(n,1000)?;spend(budget,0)?;','native_vp8','render_rgb','pub fn render_rgb('),
('vp8-rgb-write','vp8_rgb.rs','out[3*x+2]=p[2];','out[3*x+2]=p[1];','vp8_rgb','write_pixel'),
('vp8-rgb-tail','vp8_pairs.rs','let mut upper=[p[base+top*stride+last];17];','let mut upper=[p[base+top*stride+center];17];','vp8_pairs','chroma_tail'),
('vp8-horizontal-store','vp8_filter_lanes.rs','store(p,base,delta,&filtered,first,end);','store(p,base,delta,&taps,first,end);','vp8_filter_lanes','horizontal16'),
('vp8-filter-second-half','vp8_filter_lanes.rs','paint(p,next,stride,pitch,tb,hi,simple,edge,limit,inner,threshold);','paint(p,base,stride,pitch,tb,hi,simple,edge,limit,inner,threshold);','vp8_filter_lanes','run16'),
('vp8-wide-color','vp8_color.rs','let r=verified_tiff_simd::yuv32(y,u,v);','let r=verified_tiff_simd::yuv32(y,v,u);','vp8_color','rgb32'),
('vp8-quant-cache','vp8_residual.rs','let scales=[q::scale(h,segment,0,false),','let scales=[q::scale(h,segment,0,true),','vp8_residual','decode'),
('vp8-dc-groups','vp8_plane.rs','dc_value(c[at+1][0])','dc_value(c[at][0])','vp8_plane','prediction_dc_row'),
('vp8-shape','vp8_residual.rs','m.shapes[i]=if n<=1','m.shapes[i]=if n<=2','vp8_residual','block'),
('webp-alpha-packed','webp_green.rs','let code=out[source];let values=table[code as usize];','let code=out[source];let values=table[(code^1) as usize];','webp_green','palette_group4'),
('webp-alpha-prefix','webp_alpha.rs','prefix_bytes16(a,seed)','prefix_bytes16(a,seed^1)','webp_alpha','horizontal16'),
('vp8-direct-row-second','native_vp8.rs','crate::vp8_pairs::render(p,pw,ph,w,h,x,y,first,second);','crate::vp8_pairs::render(p,pw,ph,w,h,x,y,second,first);','native_vp8','render_pair'),
('rgba4-opaque-alpha','native_rgba.rs','let at=4*i;let p=[raw[at],raw[at+1],raw[at+2],255u8];','let at=4*i;let p=[raw[at],raw[at+1],raw[at+2],raw[at+3]];','native_rgba','opaque_rgba_row','fn opaque_rgba_row('),
('vp8-window-refill','vp8_window.rs','(word[6] as u64)<<8 | word[7] as u64','(word[6] as u64)<<8 | word[6] as u64','vp8_window','refill'),
('vp8-window-shift','vp8_bool.rs','t.value=((t.value<<7)|look)>>(7-shift);','t.value=((t.value<<7)|look)>>(7-shift)^1;','vp8_bool','bit_mut'),
('webp-range-rank','webp_huffman.rs','let rank=((key>>shift)-(lo>>shift)) as usize;','let rank=(((key>>shift)-(lo>>shift)) as usize)^1;','webp_huffman','Huff::lookup'),
('webp-channel-window','webp_literal.rs','let look=((w>>j)&65535) as usize;','let look=(((w>>j)&65535) as usize)^1;','webp_literal','read'),
('webp-hash-shift','webp.rs','(mixed>>shift) as usize','(mixed>>(shift+1)) as usize','webp','hash'),
('webp-prefix-length','webp_huffman.rs','let length=(entry/4096) as usize;','let length=(entry/4096) as usize+1;','webp_huffman','Huff::lookup'),
('webp-prefix-symbol','webp_huffman.rs','let found=(entry%4096) as usize;','let found=(entry%4096) as usize+1;','webp_huffman','Huff::lookup'),
('rgba-last-byte','native_rgba.rs','dest[d+3]=if le {a} else {r};','dest[d+3]=0;','native_rgba','row'),
('rgba-exact-fit','native_rgba.rs','if n>raw.len()/stride||n>out.len()/4','if n>=raw.len()/stride||n>out.len()/4','native_rgba','row'),
('span-mirror','adapter_geometry.rs','let p=if fx {n-1-i} else {i};','let p=if fx {i} else {i};','adapter_geometry','span_pixel'),
('packbits-repeat','native.rs','fill_byte_run(out, written, n, s[packet.data]);','fill_byte_run(out, written, n, 0);','native','unpack'),
('packbits-literal','native.rs','copy_byte_run(s, packet.data, out, written, n, false);','copy_byte_run(s, packet.data, out, written, n, true);','native','unpack'),
('packbits-advance','native.rs','written += n;','written += 0;','native','unpack'),
('fill-value','lib.rs','out[base+i]=value;i=i+1;','out[base+i]=0;i=i+1;','','fill_byte_run'),
('lzw-tail-reject','lib.rs','if produced==needed && previous!=256 && bits.at_tail(){return Ok(());}','if produced==needed && previous!=256 && bits.at_tail(){return Err(Error::Invalid);}','','lz_decode_once'),
('lzw-tail-premature','lib.rs','if produced==needed && previous!=256 && bits.at_tail(){return Ok(());}','if previous!=256 && bits.at_tail(){return Ok(());}','','lz_decode_once'),
('lzw-literal','lib.rs','if code<256{output[produced]=code as u8;}','if code<256{output[produced]=0;}','','LzwOutput::append'),
('lzw-position','lib.rs','positions[next+1]=produced as u32;','positions[next+1]=previous_start as u32;','','LzwOutput::append'),
('lzw-special-tail','lib.rs','output[produced+old_len]=output[previous_start];','output[produced+old_len]=0;','','LzwOutput::append'),
('lzw-copy','lib.rs','dest.copy_from_slice(source);','dest.copy_from_slice(source);if n>0{dest[0]=dest[0]^1u8;}','','copy_from_prefix','fn copy_from_prefix('),
('lzw-skip-length','native_stream.rs','else{self.table.data(c,self.legacy)}','else{let n=self.table.data(c,self.legacy)?;Ok(n-1)}','native_stream','Lzw::skip'),
('lzw-copy-prefix','lib.rs','dest.copy_from_slice(source);','dest.copy_from_slice(source);if dst>0{prefix[dst-1]=0;}','','copy_from_prefix','fn copy_from_prefix('),
('lzw-needed-frame','lib.rs','if n>needed-produced{return Err(Error::Invalid);}','if n>needed-produced{if needed<output.len(){output[needed]=0;}return Err(Error::Invalid);}','','LzwOutput::append'),
('jpeg-prefix-length','jpeg_huffman.rs','let entry=n*256+value;','let entry=(n+1)*256+value;','jpeg_huffman','prefix_entry'),
('jpeg-prefix-symbol','jpeg_huffman.rs','let symbol=(entry%256) as u8;','let symbol=((entry%256) as u8)^1u8;','jpeg_huffman','decode_fast'),
('jpeg-equal-buffer','jpeg_bits.rs','if n<=b.left{','if n<b.left{','jpeg_bits','read_fast'),
('jpeg-huffman-stuffing','jpeg_huffman.rs','return Ok((symbol,next));','return Ok((symbol,Bits{at:if next.byte==255 && next.at>0{next.at-1}else{next.at},..next}));','jpeg_huffman','decode_fast'),
('jpeg-amplitude','jpeg_bits.rs','return Ok((value,Bits{left:b.left-n,..b}));','return Ok((value^1usize,Bits{left:b.left-n,..b}));','jpeg_bits','read_fast'),
('jpeg-amplitude-stuffing','jpeg_bits.rs','return Ok((prefix*factor+tail,Bits{at:b.at+advance,byte,left:8-take,..b}));','return Ok((prefix*factor+tail,Bits{at:b.at+1,byte,left:8-take,..b}));','jpeg_bits','read_fast'),
('jpeg-captured-sample','jpeg_scan.rs','output[i*64+j]=values[j];j=j+1;','output[i*64+j]=values[j]^1u8;j=j+1;','jpeg_scan','decode_checked','fn decode_checked('),
('jpeg-captured-ending','jpeg_scan.rs','if c.end(s,legacy){Ok(())}else{Err(Error::Invalid)}','Ok(())','jpeg_scan','decode_checked','fn decode_checked('),
('jpeg-captured-reject','jpeg.rs','if capture{js::decode_checked(s,v,bits,count,legacy,scratch)?;}','if capture{return Err(Error::Invalid);}','jpeg','prepare_into'),
('float-plane','native_fp.rs','let plane=if out_le{bytes-1-r}else{r};','let plane=r;','native_fp','unshuffle'),
('gray-tail','gray_rows.rs','table[src[x / 8] as usize][x % 8]','table[src[x / 8] as usize][7 - x % 8]','gray_rows','bilevel'),
('gray-polarity','gray_rows.rs','if set != invert','if set == invert','gray_rows','bilevel_table'),
('gray-alpha','gray_rows.rs','MaybeUninit::new(0xff000000u32 | (v * 65793))','MaybeUninit::new(v * 65793)','gray_rows','gray8'),
('jpeg-prefix-cursor','jpeg_bits.rs','Bits { left: 8 - (n - b.left), ..lookahead }','lookahead','jpeg_bits','prefix_cursor'),
('word-byte-store','native_samples.rs','if bytes==1 {out[at]=(v%256) as u8;return;}','if bytes==1 {out[at]=0;return;}','native_samples','store'),
]

def mutated(change):
 name,file,before,after,module,function,*anchor=change
 source=(ROOT/'src'/file).read_text();start=source.index(anchor[0]) if anchor else 0
 tail=source[start:]
 assert tail.count(before)==1,(name,'mutation target count',tail.count(before))
 source=source[:start]+tail.replace(before,after,1)
 if name=='float-plane':
  # Prove the corrupted plane is still in bounds, so rejection reaches the
  # original source-index equality rather than failing index arithmetic first.
  marker='let at=base+plane*samples+j;assert(at as int==source_index(row,bytes,out_le,k as int));'
  assert source.count(marker)==1
  source=source.replace(marker, '''assert(plane as int*samples+j<row) by(nonlinear_arith)
                    requires plane<bytes,j<samples,row as int==bytes*samples;
                assert(base as int+plane as int*samples+j<len) by(nonlinear_arith)
                    requires base as int+row<=len,plane as int*samples+j<row;
                '''+marker)
 if name=='word-byte-store':
  # The incorrect one-byte value already has a counterexample at v=1.
  # Preserve both byte and suffix contracts; avoid a generic 64-bit search.
  marker='fn store(out:&mut [u8],at:usize,bytes:usize,le:bool,v:u64)\n    requires '
  assert source.count(marker)==1
  source=source.replace(marker, '#[verifier::spinoff_prover]\n'+marker+'bytes==1,at==0,v==1,')
 if name in ['vp8-wide-color','vp8-packed-color']:
  function='rgb32' if name=='vp8-wide-color' else 'rgb32_packed'
  source=source.replace('pub(super) fn '+function+'(', '#[verifier::spinoff_prover]\n'+'pub(super) fn '+function+'(',1) if name=='vp8-wide-color' else source
  at=source.index('\n    ensures',source.index('pub(super) fn '+function+'('))
  source=source[:at]+'\n    requires forall|j:int|0<=j<32 ==> #[trigger] y@[j]==27u8 && u@[j]==128u8 && v@[j]==156u8,'+source[at:]
 if name=='vp8-rgb-pair-second':
  at=source.index('\n    requires',source.index('fn group32('))
  source=source[:at]+'\n    requires p.len()==216,pw==36,ph==4,w==35,h==3,x==1,y==1,\n        forall|j:int|0<=j<216 ==> #[trigger] p@[j]==if j>=144{128u8}else if 72<=j<108{235u8}else{16u8},'+source[at:].replace('\n    requires','',1)
 if name=='vp8-rgb-tail':
  at=source.index('\n    requires',source.index('fn chroma_tail('))
  source=source[:at]+'\n    requires p.len()==4,base==0,stride==2,height==2,w==4,h==3,x==1,y==1,\n        forall|j:int|0<=j<4 ==> #[trigger] p@[j]==if j%2==0{0u8}else{100u8},'+source[at:].replace('\n    requires','',1)
 return source

def hashes():
 return {str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted((ROOT/'src').glob('*.rs'))}

def main():
 parser=argparse.ArgumentParser();parser.add_argument('--only',action='append',default=[]);parser.add_argument('--check-targets',action='store_true')
 parser.add_argument('--resume',action='store_true',default=os.environ.get('VTIFF_REJECT_RESUME')=='1');parser.add_argument('--jobs',type=int,default=int(os.environ.get('VTIFF_REJECT_JOBS','1')));args=parser.parse_args()
 assert 1<=args.jobs<=4
 assert len(CHANGES)==85
 selected=[c for c in CHANGES if not args.only or c[0] in args.only]
 assert len(selected)==len(args.only) if args.only else len(selected)==len(CHANGES)
 for c in selected:mutated(c)
 if args.check_targets:print(f'{len(selected)} unique semantic mutation targets');return
 initial=hashes();results=[];receipt=ROOT/'target/run-optimization-gates.json'
 inputs={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in
  [ROOT/'toolchain-lock.json',pathlib.Path(__file__),ROOT/'scripts/verus-core.py',
   *sorted((ROOT/'trusted-float/src').glob('*.rs')),*sorted((ROOT/'trusted-simd/src').glob('*.rs'))]}
 if args.resume and receipt.exists():
  saved=json.loads(receipt.read_text())
  assert saved['core_sources_sha256']==initial and saved['inputs_sha256']==inputs,'Resume sources changed; rerun without --resume.'
  for result in saved['results']:
   log=ROOT/'target'/('reject-run-'+result['name']+'.log')
   assert hashlib.sha256(log.read_bytes()).hexdigest()==result['log_sha256'],result['name']
   if result['name'] in {c[0] for c in selected}:results.append(result)
 def save():
  assert initial==hashes(),'Sources changed during the rejection run; rerun on the final source.'
  ordered=sorted(results,key=lambda r:next(i for i,c in enumerate(CHANGES) if c[0]==r['name']))
  temp=receipt.with_suffix('.tmp')
  with temp.open('w') as out:
   out.write(json.dumps({'core_sources_sha256':initial,'inputs_sha256':inputs,'results':ordered,'complete':len(ordered)==len(CHANGES)},indent=2)+'\n');out.flush();os.fsync(out.fileno())
  temp.replace(receipt)
  fd=os.open(receipt.parent,os.O_RDONLY)
  try:os.fsync(fd)
  finally:os.close(fd)
 def run(c):
  name,file,_,_,module,function,*_=c;dest=ROOT/'target'/('reject-run-'+name)
  shutil.copytree(ROOT/'src',dest,dirs_exist_ok=True);(dest/file).write_text(mutated(c))
  log=ROOT/'target'/('reject-run-'+name+'.log')
  command=[os.environ['VERUS'],'--crate-type','lib','--triggers-mode','silent','--rlimit','100']
  if name=='lzw-tail-reject':
   # One failed acceptance postcondition proves the mutation was rejected.
   # Searching the same loop for a second error can exhaust the solver.
   command += ['--multiple-errors', '0']
  command+=['--verify-only-module',module] if module else ['--verify-root']
  command+=['--verify-function',function,str(dest/'lib.rs')]
  with log.open('w') as out:
   result=subprocess.run(command,cwd=ROOT,stdout=out,stderr=subprocess.STDOUT)
   out.flush();os.fsync(out.fileno())
  report=log.read_text()
  reasons=['postcondition not satisfied','invariant not satisfied','assertion failed']
  # These mutations break explicit equivalence-lemma premises before the
  # enclosing postcondition. They are solver-checked semantic obligations.
  if name in ['webp-lookahead','jpeg-equal-buffer']:reasons+=['requires not satisfied']
  if name in ['jpeg-prefix-length','jpeg-equal-buffer','webp-lookahead','webp-channel-window','vp8-filter-input','vp8-filter-second-half','vp8-uv-second-half','vp8-rgb-pair-second']:reasons+=['precondition not satisfied']
  if name=='lzw-tail-reject':
   assert 'postcondition not satisfied' in report and 'r.is_ok()==lzw_valid' in report,report
  assert result.returncode!=0 and not re.search(r'resource limit(?:\s+\(rlimit\))?\s+exceeded',report,re.I) and any(reason in report for reason in reasons),(name,report)
  return {'name':name,'exit_code':result.returncode,'log_sha256':hashlib.sha256(log.read_bytes()).hexdigest()}
 done={r['name'] for r in results}
 for result in results:
  print('Run optimization gate: rejected broken '+result['name']+' (reused matching checkpoint)',flush=True)
 failures=[]
 with concurrent.futures.ThreadPoolExecutor(max_workers=args.jobs) as pool:
  pending=[pool.submit(run,c) for c in selected if c[0] not in done]
  for future in concurrent.futures.as_completed(pending):
   try:result=future.result()
   except Exception as error:
    failures.append(str(error));print('Run optimization gate failed: '+str(error),flush=True);continue
   results.append(result);save()
   print('Run optimization gate: rejected broken '+result['name'],flush=True)
 save()
 if failures:raise SystemExit(str(len(failures))+' run optimization gates failed; successful cases were checkpointed.')
if __name__=='__main__':main()
