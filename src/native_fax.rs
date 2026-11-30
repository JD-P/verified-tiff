//! Native packed CCITT output using the original run/framing model.
use super::*;
use crate::{fax as fc,fax_bits::Bits,fax_frame::{self as ff,Config},fax_packed as packed};
verus! {
pub open spec fn work(n:int,pixels:int,rows:int) -> int {64*n+4*pixels+64*rows+1}
pub open spec fn packed_at(s:Seq<u8>,base:int,x:int) -> bool {((s[base+x/8]>>((7-x%8) as u8))&1u8)==1u8}
pub(super) open spec fn config(s:Seq<u8>,codec:usize,options:usize,lsb:bool) -> Config {
    let b=Bits{pos:0,end:(8*s.len()) as usize,lsb:if lsb{1usize}else{0usize}};
    Config{group4:codec==4,mixed:codec==3 && options%2==1,aligned:codec==2 || codec==3 && options>=4,
        missing:codec==2 || codec==3 && options==0 && !ff::zero_bits(s,b,11)}
}
pub closed spec fn accepted(s:Seq<u8>,w:usize,h:usize,codec:usize,options:usize,lsb:bool) -> bool {
    0<w<=65536 && h>0 && w as int*h<=usize::MAX && 8*s.len()<usize::MAX &&
    (((codec==2 || codec==4) && options==0) || (codec==3 && (options==0 || options==1 || options==4 || options==5)))
}
pub closed spec fn decoded(s:Seq<u8>,w:usize,h:usize,codec:usize,options:usize,lsb:bool) -> bool {
    accepted(s,w,h,codec,options,lsb) &&
    fc::finish(s,config(s,codec,options,lsb),w,fc::initial(Bits{pos:0,end:(8*s.len()) as usize,lsb:if lsb{1usize}else{0usize}},w),h as nat).is_some()
}
pub closed spec fn pixel(s:Seq<u8>,w:usize,h:usize,codec:usize,options:usize,lsb:bool,k:int) -> bool {
    fc::output_byte(s,config(s,codec,options,lsb),w,Bits{pos:0,end:(8*s.len()) as usize,lsb:if lsb{1usize}else{0usize}},h,k)==255
}
/// Native white=0/black=1 bits, MSB first, independently padded rows. The
/// output is private staging; only its suffix is preserved on an error.
/// Group 3/4 retain both conservative inspection/decode charges.
pub fn decode_packed(s:&[u8],w:usize,h:usize,codec:usize,options:usize,lsb:bool,out:&mut[u8],budget:&mut Budget) -> (r:Result<(),Error>)
    ensures final(out).len()==old(out).len(),final(budget).remaining<=old(budget).remaining,
        r.is_ok()==(decoded(s@,w,h,codec,options,lsb) && old(out).len()>=((w as int+7)/8)*h &&
            work(s.len() as int,w as int*h,h as int)*(if codec==2{1int}else{2int})<=usize::MAX &&
            old(budget).remaining as int>=work(s.len() as int,w as int*h,h as int)*(if codec==2{1int}else{2int})),
        r.is_ok() ==> final(budget).remaining as int+work(s.len() as int,w as int*h,h as int)*(if codec==2{1int}else{2int})==old(budget).remaining,
        r.is_ok() ==> forall|row:int,x:int|0<=row<h && w<=x<8*((w as int+7)/8) ==> !#[trigger] packed_at(final(out)@,((w as int+7)/8)*row,x),
        r.is_ok() ==> forall|k:int|0<=k<w as int*h ==> packed_at(final(out)@,((w as int+7)/8)*(k/(w as int)),k%(w as int))==pixel(s@,w,h,codec,options,lsb,k),
        forall|k:int|((w as int+7)/8)*h<=k<old(out).len() ==> final(out)@[k]==old(out)@[k],
{
    reveal(accepted);reveal(decoded);reveal(pixel);
    if w==0 || w>65536 || h==0 || !(codec==2 || codec==3 || codec==4) ||
        (codec!=3 && options!=0) || (codec==3 && !(options==0 || options==1 || options==4 || options==5)) {return Err(Error::Unsupported);}
    let pixels=mul(w,h)?;let end=mul(s.len(),8)?;if end==usize::MAX{return Err(Error::Limit);}
    let stride=(w+7)/8;let count=mul(stride,h)?;
    let quota=add(add(add(mul(s.len(),64)?,mul(pixels,4)?)?,mul(h,64)?)?,1)?;
    let both=mul(quota,if codec==2{1}else{2})?;
    if out.len()<count{return Err(Error::OutputTooSmall);}
    spend(budget,both)?;
    let b=Bits{pos:0,end,lsb:if lsb{1usize}else{0usize}};
    let missing=codec==2 || codec==3 && options==0 && !ff::zeros(s,b,11);
    let c=Config{group4:codec==4,mixed:codec==3 && options%2==1,aligned:codec==2 || codec==3 && options>=4,missing};
    let result=packed::process(s,c,w,h,b,out);
    if result.is_ok() {
        assert forall|row:int,x:int|0<=row<h && w<=x<8*((w as int+7)/8) implies !#[trigger] packed_at(out@,((w as int+7)/8)*row,x) by {
            assert(!packed::at(out@,((w as int+7)/8)*row,x));
        }
    }
    result
}
}
