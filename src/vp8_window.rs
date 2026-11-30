//! Big-endian VP8 lookahead. Seven bytes are consumed per eight-byte load.
use super::*;
verus! {
#[verifier::inline]
spec fn byte(s: Seq<u8>, at: int, end: int) -> u8 {
    if at < end { s[at] } else { 0 }
}

#[verifier::inline]
spec fn pack(a:u8,b:u8,c:u8,d:u8,e:u8,f:u8,g:u8,h:u8) -> u64 {
    (a as u64)<<56 | (b as u64)<<48 | (c as u64)<<40 | (d as u64)<<32 |
    (e as u64)<<24 | (f as u64)<<16 | (g as u64)<<8 | h as u64
}

pub(super) closed spec fn word(s: Seq<u8>, at: int, end: int) -> u64 {
    pack(byte(s,at,end),byte(s,at+1,end),byte(s,at+2,end),byte(s,at+3,end),
         byte(s,at+4,end),byte(s,at+5,end),byte(s,at+6,end),byte(s,at+7,end))
}

#[inline(always)]
fn padded(s: &[u8], at: usize, end: usize) -> (v: u8)
    requires end <= s.len(),
    ensures v == byte(s@,at as int,end as int),
{
    if at < end { s[at] } else { 0 }
}

#[cold]
#[inline(never)]
fn tail(s:&[u8],at:usize,end:usize) -> (v:u64)
    requires at<=end<=s.len(),end<=usize::MAX/8,
    ensures v==word(s@,at as int,end as int),
{
    (padded(s,at,end) as u64)<<56 | (padded(s,at+1,end) as u64)<<48 |
    (padded(s,at+2,end) as u64)<<40 | (padded(s,at+3,end) as u64)<<32 |
    (padded(s,at+4,end) as u64)<<24 | (padded(s,at+5,end) as u64)<<16 |
    (padded(s,at+6,end) as u64)<<8 | padded(s,at+7,end) as u64
}

#[inline(always)]
pub(super) fn refill(s:&[u8],at:usize,end:usize) -> (v:u64)
    requires at<=end<=s.len(),end<=usize::MAX/8,
    ensures v==word(s@,at as int,end as int),
{
    if end-at<8 {return tail(s,at,end);}
    let (_,rest)=s.split_at(at);let (word,_)=rest.split_at(8);
    (word[0] as u64)<<56 | (word[1] as u64)<<48 | (word[2] as u64)<<40 |
    (word[3] as u64)<<32 | (word[4] as u64)<<24 | (word[5] as u64)<<16 |
    (word[6] as u64)<<8 | word[7] as u64
}

proof fn packed_bit(a:u8,b:u8,c:u8,d:u8,e:u8,f:u8,g:u8,h:u8,j:u64)
    requires j < 64,
    ensures ((pack(a,b,c,d,e,f,g,h) >> ((63-j) as u64)) & 1) as int ==
        ((if j<8 {a as int} else if j<16 {b as int} else if j<24 {c as int}
          else if j<32 {d as int} else if j<40 {e as int} else if j<48 {f as int}
          else if j<56 {g as int} else {h as int}) / power2(7-j%8)) % 2,
{
    let k=(7-j%8) as u32;
    crate::bit_window::powers(k);
    assert(crate::deflate_bits::pow(k as int)==power2(k as int));
    assert(((pack(a,b,c,d,e,f,g,h) >> ((63-j) as u64)) & 1) ==
        ((if j<8 {a as u64} else if j<16 {b as u64} else if j<24 {c as u64}
          else if j<32 {d as u64} else if j<40 {e as u64} else if j<48 {f as u64}
          else if j<56 {g as u64} else {h as u64}) / ((1u32<<k) as u64)) % 2)
        by(bit_vector) requires j<64,k==(7-j%8) as u32;
}

pub(super) proof fn digit(s:Seq<u8>,base:usize,end:usize,skip:u32,k:u32)
    requires base<=end<=s.len(),skip<56,k<7,8*base+skip+k<8*end,
    ensures (((((word(s,base as int,end as int) >> ((57-skip) as u32)) as u32)&127)
        >> ((6-k) as u32))&1) as int ==
        (s[(8*base+skip+k)/8] as int/power2(7-(8*base+skip+k)%8))%2,
{
    let at=base as int;
    let j=(skip+k) as u64;
    packed_bit(byte(s,at,end as int),byte(s,at+1,end as int),byte(s,at+2,end as int),
        byte(s,at+3,end as int),byte(s,at+4,end as int),byte(s,at+5,end as int),
        byte(s,at+6,end as int),byte(s,at+7,end as int),j);
    let w=word(s,at,end as int);
    assert((((((w >> ((57-skip) as u32)) as u32)&127) >> ((6-k) as u32))&1) as u64
        == ((w >> ((63-j) as u64))&1)) by(bit_vector) requires skip<56,k<7,j==(skip+k) as u64;
    quotient_remainder(j as int,8);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(8*at+j,8,at+j as int/8,j as int%8);
}
}
