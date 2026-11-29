//! Lerc2 Fletcher32, including the big-endian word order and odd last byte.
use super::*;
verus! {
pub(super) open spec fn fold(v:int) -> int {v%65536+v/65536}
pub(super) open spec fn word(s:Seq<u8>,p:int) -> int {256*s[p] as int+if p+1<s.len(){s[p+1] as int}else{0int}}
#[verifier::opaque]
pub(super) open spec fn state(s:Seq<u8>,start:int,n:nat) -> (int,int) decreases n {
    if n==0{(65535,65535)}else{
        let old=state(s,start,(n-1) as nat);let a=fold(old.0+word(s,start+2*(n-1)));
        (a,fold(old.1+a))
    }
}
pub(super) closed spec fn checksum(s:Seq<u8>,start:usize) -> u32 {
    let r=state(s,start as int,((s.len()-start+1)/2) as nat);(r.1*65536+r.0) as u32
}
// Positive one's-complement sums use 65535 as their zero residue.
proof fn fold_residue(v:int)
    requires 0<v<=1048575,
    ensures 0<fold(v)<=65550,fold(v)%65535==v%65535,
        v<=131070 ==> fold(v)<=65535,
{
    quotient_remainder(v,65536);
    assert(v==(v/65536)*65535+fold(v)) by(nonlinear_arith)
        requires v==(v/65536)*65536+v%65536;
    vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(v/65536,fold(v),65535);
}
#[inline(always)]
fn reduce(v:u32) -> (r:u32)
    requires 0<v<=1048575,
    ensures 1<=r<=65535,r as int%65535==v as int%65535,
{
    let a=v%65536+v/65536;
    proof {fold_residue(v as int);fold_residue(a as int);}
    a%65536+a/65536
}
#[inline(always)]
fn read_pair(s:&[u8],p:usize) -> (r:u32)
    requires p as int+2<=s.len(),
    ensures r as int==word(s@,p as int),r<=65535,
{256*(s[p] as u32)+s[p+1] as u32}

proof fn next_word(s:Seq<u8>,start:int,i:nat,raw:int,total:int)
    requires 0<=start,start+2*i+2<=s.len(),
        1<=state(s,start,i).0<=65535,1<=state(s,start,i).1<=65535,
        state(s,start,i).0%65535==raw%65535,state(s,start,i).1%65535==total%65535,
    ensures ({
        let next=raw+word(s,start+2*i);
        let (a,b)=state(s,start,i+1);
        1<=a<=65535 && 1<=b<=65535 && a%65535==next%65535 && b%65535==(total+next)%65535
    }),
{
    let (a,b)=state(s,start,i);
    let v=word(s,start+2*i);
    fold_residue(a+v);fold_residue(b+fold(a+v));
    reveal_with_fuel(state,1);
}
proof fn four_words(s:Seq<u8>,start:int,i:nat,a:int,b:int)
    requires 0<=start,start+2*i+8<=s.len(),state(s,start,i)==(a,b),1<=a<=65535,1<=b<=65535,
    ensures ({
        let x=word(s,start+2*i);let y=word(s,start+2*i+2);
        let z=word(s,start+2*i+4);let t=word(s,start+2*i+6);
        let (aa,bb)=state(s,start,i+4);
        &&& 1<=aa<=65535 && 1<=bb<=65535
        &&& aa%65535==(a+x+y+z+t)%65535
        &&& bb%65535==(b+4*a+4*x+3*y+2*z+t)%65535
    }),
{
    let x=word(s,start+2*i);let y=word(s,start+2*i+2);let z=word(s,start+2*i+4);
    next_word(s,start,i,a,b);
    next_word(s,start,i+1,a+x,b+a+x);
    next_word(s,start,i+2,a+x+y,b+2*a+2*x+y);
    next_word(s,start,i+3,a+x+y+z,b+3*a+3*x+2*y+z);
}

pub(super) fn compute(s:&[u8],start:usize) -> (r:u32)
    requires start<=s.len(),s.len()<usize::MAX,
    ensures r==checksum(s@,start),
{
    let count=(s.len()-start+1)/2;let mut i=0usize;let mut a=65535u32;let mut b=65535u32;
    reveal_with_fuel(state,1);
    while (s.len()-start)/2-i>=4
        invariant start<=s.len(),s.len()<usize::MAX,i<=(s.len()-start)/2,count==(s.len()-start+1)/2,
            1<=a<=65535,1<=b<=65535,state(s@,start as int,i as nat)==(a as int,b as int),
        decreases count-i,
    {
        let p=start+2*i;
        let x=read_pair(s,p);let y=read_pair(s,p+2);let z=read_pair(s,p+4);let t=read_pair(s,p+6);
        proof {four_words(s@,start as int,i as nat,a as int,b as int);}
        let next=reduce(a+x+y+z+t);
        b=reduce(b+4*a+4*x+3*y+2*z+t);
        a=next;i=i+4;
    }
    while i<count
        invariant start<=s.len(),s.len()<usize::MAX,count==(s.len()-start+1)/2,i<=count,
            a<=65535,b<=65535,state(s@,start as int,i as nat)==(a as int,b as int),
        decreases count-i,
    {
        let p=start+2*i;let w=256*(s[p] as u32)+if p+1<s.len(){s[p+1] as u32}else{0u32};
        let sum=a+w;a=sum%65536+sum/65536;
        let sum=b+a;b=sum%65536+sum/65536;
        i=i+1;reveal_with_fuel(state,1);
    }
    reveal(checksum);b*65536+a
}
}
