//! Forward VP8L cache updates with identical adjacent writes coalesced.
use super::*;
use crate::webp_pixels::Pixel;
use crate::webp as wp;
verus! {
#[verifier::opaque]
pub(super) open spec fn applied(cache:Seq<Pixel>,s:Seq<Pixel>,n:nat) -> Seq<Pixel> decreases n {
    if n==0 {cache}
    else {applied(cache,s,(n-1) as nat).update(wp::bucket(s[n-1],1),s[n-1])}
}
pub(super) proof fn empty(cache:Seq<Pixel>,s:Seq<Pixel>)
    ensures applied(cache,s,0)==cache,
{reveal_with_fuel(applied,1);}
pub(super) proof fn append(cache:Seq<Pixel>,s:Seq<Pixel>,n:nat)
    ensures applied(cache,s,n+1)==applied(cache,s,n).update(wp::bucket(s[n as int],1),s[n as int]),
{reveal_with_fuel(applied,1);}
pub(super) fn update(cache:&mut[Pixel;2048],values:&[Pixel])
    ensures final(cache)@==applied(old(cache)@,values@,values.len() as nat),
{
    let ghost before=cache@;
    let mut i=0usize;
    let mut previous=[0u8;4];let mut slot=0usize;
    proof{empty(before,values@);}
    while i<values.len()
        invariant i<=values.len(),slot<2,cache@==applied(before,values@,i as nat),
            i>0 ==> previous==values@[i-1] && slot as int==wp::bucket(previous,1) && cache@[slot as int]==previous,
        decreases values.len()-i,
    {
        let value=values[i];
        proof{append(before,values@,i as nat);}
        if i==0 || value!=previous {
            slot=wp::hash(value,1);cache[slot]=value;
        }else{
            assert(value==previous);
            assert(wp::bucket(value,1)==slot as int);
            assert(cache@[slot as int]==value);
            assert forall|j:int|0<=j<2048 implies cache@.update(slot as int,value)[j]==cache@[j] by {};
            assert(cache@.update(slot as int,value) =~= cache@);
        }
        previous=value;i+=1;
    }
}
}
