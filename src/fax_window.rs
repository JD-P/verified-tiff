//! One physically bounded eight-byte window for consecutive fax symbols.
use super::*;
use crate::{fax_bits::Bits,bit_window as bw};
verus! {
pub(super) open spec fn wide(a:[u8;8]) -> u64 {
    ((a@[0] as u64)<<56)|((a@[1] as u64)<<48)|((a@[2] as u64)<<40)|((a@[3] as u64)<<32)|
    ((a@[4] as u64)<<24)|((a@[5] as u64)<<16)|((a@[6] as u64)<<8)|a@[7] as u64
}
pub(super) proof fn extracted(a:[u8;8],offset:u32)
    requires offset<=46,
    ensures ((wide(a)>>((51-offset) as u32))&8191) as u32==bw::extract(bw::word(a@[(offset/8) as int],a@[(offset/8+1) as int],a@[(offset/8+2) as int],true),offset%8,13,true),
{
    let x0=a[0];let x1=a[1];let x2=a[2];let x3=a[3];let x4=a[4];let x5=a[5];let x6=a[6];let x7=a[7];
    let w=wide(a);
    let y0=a[(offset/8) as int];let y1=a[(offset/8+1) as int];let y2=a[(offset/8+2) as int];
    assert((((w>>((51-offset) as u32))&8191) as u32)==bw::extract(bw::word(y0,y1,y2,true),offset%8,13,true)) by(bit_vector)
        requires offset<=46,w==((x0 as u64)<<56)|((x1 as u64)<<48)|((x2 as u64)<<40)|((x3 as u64)<<32)|((x4 as u64)<<24)|((x5 as u64)<<16)|((x6 as u64)<<8)|x7 as u64,
            y0==if offset<8{x0}else if offset<16{x1}else if offset<24{x2}else if offset<32{x3}else if offset<40{x4}else{x5},
            y1==if offset<8{x1}else if offset<16{x2}else if offset<24{x3}else if offset<32{x4}else if offset<40{x5}else{x6},
            y2==if offset<8{x2}else if offset<16{x3}else if offset<24{x4}else if offset<32{x5}else if offset<40{x6}else{x7};
}
#[inline(always)]
pub(super) fn load(s:&[u8],at:usize) -> (r:([u8;8],u64))
    requires at as int+8<=s.len(),
    ensures r.1==wide(r.0),forall|j:int|0<=j<8 ==> r.0@[j]==s@[at as int+j],
{
    let mut a=[0u8;8];a.copy_from_slice(&s[at..at+8]);
    let w=((a[0] as u64)<<56)|((a[1] as u64)<<48)|((a[2] as u64)<<40)|((a[3] as u64)<<32)|((a[4] as u64)<<24)|((a[5] as u64)<<16)|((a[6] as u64)<<8)|a[7] as u64;
    (a,w)
}
pub(super) proof fn corresponds(s:Seq<u8>,b:Bits,origin:usize,a:[u8;8],offset:u32)
    requires b.valid(s),b.lsb==0,origin as int+8<=s.len(),offset<=46,b.pos as int==8*origin+offset,
        forall|j:int|0<=j<8 ==> a@[j]==s[origin as int+j],
    ensures b.pos as int/8+3<=s.len(),((wide(a)>>((51-offset) as u32))&8191) as u32==
        bw::extract(bw::word(s[b.pos as int/8],s[b.pos as int/8+1],s[b.pos as int/8+2],true),(b.pos%8) as u32,13,true),
{
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(b.pos as int,8,origin as int+offset/8,(offset%8) as int);
    extracted(a,offset);
    assert(a@[(offset/8) as int]==s[b.pos as int/8]);
    assert(a@[(offset/8+1) as int]==s[b.pos as int/8+1]);
    assert(a@[(offset/8+2) as int]==s[b.pos as int/8+2]);
}
}
