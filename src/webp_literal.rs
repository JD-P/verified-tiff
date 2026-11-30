//! Share a little-endian input window across the channel codes of one VP8L token.
use super::*;
use crate::webp_huffman as wh;
use crate::deflate_bits::Bits;
verus! {
#[verifier::inline]
spec fn pack(a:u8,b:u8,c:u8,d:u8,e:u8,f:u8,g:u8,h:u8) -> u64 {
    a as u64 | (b as u64)<<8 | (c as u64)<<16 | (d as u64)<<24 |
    (e as u64)<<32 | (f as u64)<<40 | (g as u64)<<48 | (h as u64)<<56
}
pub(super) closed spec fn word(s:Seq<u8>,i:int) -> u64 {
    pack(s[i],s[i+1],s[i+2],s[i+3],s[i+4],s[i+5],s[i+6],s[i+7])
}
#[inline(always)]
pub(super) fn load(s:&[u8],i:usize) -> (v:u64)
    requires i as int+8<=s.len(),ensures v==word(s@,i as int),
{
    s[i] as u64 | (s[i+1] as u64)<<8 | (s[i+2] as u64)<<16 | (s[i+3] as u64)<<24 |
    (s[i+4] as u64)<<32 | (s[i+5] as u64)<<40 | (s[i+6] as u64)<<48 | (s[i+7] as u64)<<56
}

proof fn slice(a:u8,b:u8,c:u8,d:u8,e:u8,f:u8,g:u8,h:u8,j:u32)
    requires j<48,
    ensures ((pack(a,b,c,d,e,f,g,h)>>j)&65535) as u32==crate::bit_window::extract(
        crate::bit_window::word(if j<8{a}else if j<16{b}else if j<24{c}else if j<32{d}else if j<40{e}else{f},
            if j<8{b}else if j<16{c}else if j<24{d}else if j<32{e}else if j<40{f}else{g},
            if j<8{c}else if j<16{d}else if j<24{e}else if j<32{f}else if j<40{g}else{h},false),j%8,16,false),
{
    assert(((pack(a,b,c,d,e,f,g,h)>>j)&65535) as u32==crate::bit_window::extract(
        crate::bit_window::word(if j<8{a}else if j<16{b}else if j<24{c}else if j<32{d}else if j<40{e}else{f},
            if j<8{b}else if j<16{c}else if j<24{d}else if j<32{e}else if j<40{f}else{g},
            if j<8{c}else if j<16{d}else if j<24{e}else if j<32{f}else if j<40{g}else{h},false),j%8,16,false))
        by(bit_vector) requires j<48;
}

#[inline(always)]
pub(super) fn read(h:&wh::Huff,w:u64,used:&mut u32,Ghost(input):Ghost<(Seq<u8>,usize,usize)>)
    -> (r:Result<usize,Error>)
    requires h.valid(),input.1 as int+8<=input.2<=input.0.len(),*old(used)<48,w==word(input.0,input.1 as int),
    ensures *old(used)<=*final(used)<=*old(used)+15,
        r.is_ok()==wh::decode(input.0,8*input.1+*old(used),input.2 as int,h.model()).is_some(),
        r.is_ok() ==> (r.unwrap() as int,8*input.1+*final(used))==
            wh::decode(input.0,8*input.1+*old(used),input.2 as int,h.model()).unwrap() && r.unwrap()<2328,
{
    proof {reveal(wh::decode);}
    if h.offsets[0]!=0 {return Ok(h.offsets[0] as usize-1);}
    let j=*used;
    let look=((w>>j)&65535) as usize;
    let ghost (s,base,end)=input;
    let ghost i=base as int;
    let ghost at=(base+j/8) as usize;
    let ghost skip=(j%8) as usize;
    proof {
        slice(s[i],s[i+1],s[i+2],s[i+3],s[i+4],s[i+5],s[i+6],s[i+7],j);
        quotient_remainder(j as int,8);
        assert(look<65536) by(bit_vector) requires look==((w>>j)&65535) as usize;
    }
    let (found,len)=h.lookup(look,Ghost((s,at,skip,end)))?;
    *used+=len as u32;
    Ok(found)
}

#[inline(always)]
pub(super) fn advance(bits:&mut Bits,base:usize,used:u32,Ghost(s):Ghost<Seq<u8>>)
    requires old(bits).valid(s),base as int+8<=old(bits).end,used<=64,
    ensures final(bits).valid(s),final(bits).end==old(bits).end,final(bits).pos()==8*base+used,
{
    proof {quotient_remainder(used as int,8);}
    bits.at=base+(used/8) as usize;
    bits.bit=(used%8) as usize;
}
}
