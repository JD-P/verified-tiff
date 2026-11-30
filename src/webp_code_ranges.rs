//! Shared fixed second-level lookup for Deflate and VP8L canonical codes. Each endpoint is in
//! the 15-bit code space, so all code lengths share the same ordering.
use super::*;
use crate::deflate_bits::*;
verus! {

pub(super) open spec fn bucket(edges:Seq<u16>,counts:Seq<usize>,n:int) -> bool {
    let shift=(15-n) as u32;
    let lo=edges[n-1] as u32;
    let hi=edges[n] as u32;
    &&& lo<=hi<=32768
    &&& (lo>>shift)<<shift==lo && (hi>>shift)<<shift==hi
    &&& (hi>>shift) as int==(lo>>shift) as int+counts[n] as int
}

pub(super) open spec fn valid(edges:Seq<u16>,counts:Seq<usize>) -> bool {
    edges.len()==16 && edges[0]==0 &&
    forall|n:int| 1<=n<=15 ==> #[trigger] bucket(edges,counts,n)
}

// The active codes before this depth occupy 'used' slots at the previous
// depth. Extending the prefix doubles that count before adding this bucket.
pub(super) proof fn endpoints(used:u32,count:u32,shift:u32)
    requires shift<15,used<=32768,count<=2328,
        2*used+count<=1u32<<((15-shift) as u32),
    ensures ({
        let lo=used<<((shift+1) as u32);
        let hi=((2*used+count) as u32)<<shift;
        &&& lo<=hi<=32768
        &&& (lo>>shift)<<shift==lo && (hi>>shift)<<shift==hi
        &&& (hi>>shift) as int==(lo>>shift) as int+count
    }),
{
    assert(2*used+count<=32768) by(bit_vector) requires shift<15,used<=32768,count<=2328,
        2*used+count<=1u32<<((15-shift) as u32);
    assert({
        let lo=used<<((shift+1) as u32);
        let hi=((2*used+count) as u32)<<shift;
        lo<=hi && hi<=32768 && (lo>>shift)<<shift==lo && (hi>>shift)<<shift==hi &&
            (hi>>shift)==(lo>>shift)+count
    }) by(bit_vector) requires shift<15,used<=32768,count<=2328,
        2*used+count<=1u32<<((15-shift) as u32);
}

#[verifier::inline]
pub(super) open spec fn reversed(x:u16) -> u32 {
    let a=((x>>1)&0x5555)|((x&0x5555)<<1);
    let b=((a>>2)&0x3333)|((a&0x3333)<<2);
    let c=((b>>4)&0x0f0f)|((b&0x0f0f)<<4);
    (((c>>8)|(c<<8))>>1) as u32
}

#[inline(always)]
pub(super) fn key(look:usize) -> (v:u32)
    requires look<65536,
    ensures v==reversed(look as u16),v<32768,
{
    let x=look as u16;
    let a=((x>>1)&0x5555)|((x&0x5555)<<1);
    let b=((a>>2)&0x3333)|((a&0x3333)<<2);
    let c=((b>>4)&0x0f0f)|((b&0x0f0f)<<4);
    assert(reversed(x)<32768) by(bit_vector);
    (((c>>8)|(c<<8))>>1) as u32
}

proof fn ordered(edges:Seq<u16>,counts:Seq<usize>,a:int,b:int)
    requires valid(edges,counts),0<=a<=b<=15,
    ensures edges[a]<=edges[b],
    decreases b-a,
{
    if a<b {ordered(edges,counts,a,b-1);assert(bucket(edges,counts,b));}
}

/// Bound the code length with four comparisons, then index its ranked symbols.
#[inline(always)]
pub(super) fn length(edges:&[u16;16],key:u32) -> (len:usize)
    requires edges@[0]==0,
    ensures 1<=len<=16,edges@[len-1]<=key,len<16 ==> key<edges@[len as int],
{
    let mut lo=0usize;let ghost mut hi=16usize;
    if key<(edges[8] as u32){proof{hi=8;}}else{lo=8;}
    assert(lo<hi<=16 && hi==lo+8 && edges@[lo as int]<=key && (hi<16 ==> key<edges@[hi as int]));
    let mid=lo+4;
    if key<(edges[mid] as u32){proof{hi=mid;}}else{lo=mid;}
    assert(lo<hi<=16 && hi==lo+4 && edges@[lo as int]<=key && (hi<16 ==> key<edges@[hi as int]));
    let mid=lo+2;
    if key<(edges[mid] as u32){proof{hi=mid;}}else{lo=mid;}
    assert(lo<hi<=16 && hi==lo+2 && edges@[lo as int]<=key && (hi<16 ==> key<edges@[hi as int]));
    let mid=lo+1;
    if key<(edges[mid] as u32){proof{hi=mid;}}else{lo=mid;}
    assert(lo<hi<=16 && hi==lo+1 && edges@[lo as int]<=key && (hi<16 ==> key<edges@[hi as int]));
    lo+1
}

// Walk only in the proof. At depth n, the high n bits of the reversed word
// are precisely the canonical code accumulated by the bit-at-a-time model.
pub(super) proof fn matches(s:Seq<u8>,at:usize,skip:usize,end:usize,h:HModel,
    edges:Seq<u16>,look:u32,len:usize,n:usize)
    requires at as int+3<=end<=s.len(),skip<8,valid(edges,h.counts),
        look==crate::bit_window::extract(crate::bit_window::word(s[at as int],s[at as int+1],s[at as int+2],false),skip as u32,16,false),
        1<=n<=len<=16,edges[len-1]<=reversed(look as u16),
        len<16 ==> reversed(look as u16)<edges[len as int],
    ensures ({
        let key=reversed(look as u16);
        let pos=8*at+skip;
        let bitpos=pos+n-1;
        let code=key>>((16-n) as u32);
        let first=if n==16 {0u32} else {(edges[n-1] as u32)>>((15-n) as u32)};
        let expected=if len==16 {None} else {
            let rank=((key>>((15-len) as u32)) as int)-((edges[len-1] as u32)>>((15-len) as u32));
            let k=ranked(h.lens,len as int,rank,0);
            if k<0 {None} else {Some((k,pos+len))}
        };
        n<16 ==> symbol(s,bitpos,end as int,h,n as nat,code as int,first as int)==expected
    }),
    decreases 16-n,
{
    if n<16 {
        assert(bucket(edges,h.counts,n as int));
        let key=reversed(look as u16);
        let shift=(15-n) as u32;
        let lo=edges[n-1] as u32;
        let hi=edges[n as int] as u32;
        ordered(edges,h.counts,n-1,len-1);
        let bit=(look>>((n-1) as u32))&1;
        crate::bit_window::digit(s,at as int,skip as u32,16,(n-1) as u32);
        assert((key>>shift) as int==2*((key>>((shift+1) as u32)) as int)+bit as int)
            by(bit_vector) requires 1<=n<=15,shift==(15-n) as u32,
                key==reversed(look as u16),bit==(look>>((n-1) as u32))&1;
        assert(lo>>shift<=key>>shift && (key<hi)==(key>>shift<hi>>shift)) by(bit_vector)
            requires shift<15,lo<=key,(hi>>shift)<<shift==hi;
        reveal_with_fuel(symbol,1);
        if n<len {
            ordered(edges,h.counts,n as int,len-1);
            if n<15 {
                assert(hi>>((shift-1) as u32)==2*(hi>>shift)) by(bit_vector)
                    requires 0<shift<15,hi<=32768,(hi>>shift)<<shift==hi;
                matches(s,at,skip,end,h,edges,look,len,(n+1) as usize);
            } else { reveal_with_fuel(symbol,2); }
        }
    }
}
}
