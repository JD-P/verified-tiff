//! ALPH header validation and byte-exact inverse filtering.
use super::*;
verus! {
#[derive(Clone,Copy,Debug)]
pub struct Header {pub compressed:bool,pub filter:usize,pub preprocessed:bool}
pub closed spec fn header(s:Seq<u8>) -> Option<Header> {
    if s.len()<=1 || s[0]%4>1 || s[0]>=32{None}else{Some(Header {compressed:s[0]%4==1,filter:((s[0] as int/4)%4) as usize,preprocessed:s[0]>=16})}
}
pub fn inspect(s:&[u8]) -> (res:Result<Header,Error>)
    ensures res.is_ok()==header(s@).is_some(),res.is_ok() ==> res.unwrap()==header(s@).unwrap() && res.unwrap().filter<4,
{
    reveal(header);if s.len()<=1 || s[0]%4>1 || s[0]>=32{return Err(Error::Invalid);}
    Ok(Header {compressed:s[0]%4==1,filter:(s[0]/4%4) as usize,preprocessed:s[0]>=16})
}
pub(super) open spec fn predictor(p:Seq<u8>,w:usize,filter:usize,i:usize) -> u8 {
    if filter==0 || i==0{0u8}else if i<w{p[(i as int)-1]}else if i%w==0{p[(i as int)-w]}
    else if filter==1{p[(i as int)-1]}else if filter==2{p[(i as int)-w]}
    else{crate::vp8_predict::clipped(p[(i as int)-1] as int+p[(i as int)-w] as int-p[(i as int)-w-1] as int)}
}
#[inline(always)]
fn predict(p:&[u8],w:usize,filter:usize,i:usize,x:usize) -> (r:u8)
    requires w>0,filter<4,i<p.len(),x==i%w,
    ensures r==predictor(p@,w,filter,i),
{
    if filter==0 || i==0{0}else if i<w{p[i-1]}else if x==0{p[i-w]}
    else if filter==1{p[i-1]}else if filter==2{p[i-w]}
    else{proof{if i==w{vstd::arithmetic::div_mod::lemma_mod_self_0(w as int);}}assert(i>w);crate::vp8_predict::clip(p[i-1] as i32+p[i-w] as i32-p[i-w-1] as i32)}
}
#[verifier::opaque]
pub closed spec fn finish(p:Seq<u8>,w:usize,filter:usize,i:usize,fuel:nat) -> Seq<u8> decreases fuel {
    if fuel==0{p}else{
        let v=((p[i as int] as int+predictor(p,w,filter,i) as int)%256) as u8;
        finish(p.update(i as int,v),w,filter,(i+1) as usize,(fuel-1) as nat)
    }
}
proof fn no_filter(p:Seq<u8>,w:usize,i:usize,n:nat)
    requires w>0,i as int+n<=p.len()<=usize::MAX,
    ensures finish(p,w,0,i,n)==p,
    decreases n,
{
    reveal_with_fuel(finish,1);
    if n>0 {
        assert(p.update(i as int,p[i as int]) =~= p);
        no_filter(p,w,(i+1) as usize,(n-1) as nat);
    }
}
#[inline(always)]
#[verifier::loop_isolation(false)]
fn horizontal16(p:&mut[u8],w:usize,total:usize,i:usize,x:usize)
    requires 1<=w<=16384,total<=old(p).len(),i as int+16<=total,x==i%w,x+16<=w,
    ensures final(p).len()==old(p).len(),
        finish(old(p)@,w,1,i,(total-i) as nat)==finish(final(p)@,w,1,(i+16) as usize,(total-i-16) as nat),
        forall|j:int|0<=j<old(p).len() && !(i<=j<i+16) ==> final(p)@[j]==old(p)@[j],
{
    let ghost before=p@;let mut a=[0u8;16];
    let (_,tail)=p.split_at(i);let (span,_)=tail.split_at(16);a.copy_from_slice(span);
    let seed=predict(p,w,1,i,x);let values=verified_tiff_simd::prefix_bytes16(a,seed);
    let ghost goal=finish(p@,w,1,i,(total-i) as nat);let mut j=0usize;
    while j<16
        invariant j<=16,p.len()==before.len(),
            goal==finish(p@,w,1,(i+j) as usize,(total-i-j) as nat),
            forall|k:int|0<=k<p.len() && !(i<=k<i+j) ==> #[trigger] p@[k]==before[k],
            forall|k:int|0<=k<j ==> #[trigger] p@[i+k]==values@[k],
        decreases 16-j,
    {
        let at=i+j;
        proof {
            reveal_with_fuel(finish,1);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(i as int,w as int);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(at as int,w as int,(i as int)/(w as int),x as int+j);
            if j==0 {assert(predictor(p@,w,1,at)==seed);}
            else{assert(p@[i as int+(j as int-1)]==values@[j as int-1]);assert(predictor(p@,w,1,at)==values@[j as int-1]);}
            assert(p@[at as int]==a@[j as int]);
            assert(values@[j as int]==((p@[at as int] as int+predictor(p@,w,1,at) as int)%256) as u8);
        }
        p[at]=values[j];j+=1;
    }
}
pub fn unfilter(p:&mut[u8],w:usize,h:usize,filter:usize,budget:&mut Budget) -> (res:Result<(),Error>)
    ensures final(p).len()==old(p).len(),final(budget).remaining<=old(budget).remaining,
        res.is_ok()==(1<=w<=16384 && 1<=h<=16384 && filter<4 && old(p).len()>=w as int*h && 10*w*h<=old(budget).remaining),
        res.is_ok() ==> final(p)@==finish(old(p)@,w,filter,0,(w*h) as nat) && final(budget).remaining as int+10*w*h==old(budget).remaining,
        forall|i:int|w as int*h<=i<old(p).len() ==> final(p)@[i]==old(p)@[i],
{
    if w==0 || w>16384 || h==0 || h>16384 || filter>=4{return Err(Error::Invalid);}
    assert(w*h<=268435456) by(nonlinear_arith) requires w<=16384,h<=16384;
    let total=w*h;if p.len()<total{return Err(Error::OutputTooSmall);}
    assert(total*10==10*w*h) by(nonlinear_arith) requires total==w*h;
    let fee=mul(total,10)?;spend(budget,fee)?;
    if filter==0 {proof{no_filter(p@,w,0,total as nat);}return Ok(());}
    let ghost goal=finish(p@,w,filter,0,total as nat);let mut i=0usize;let mut x=0usize;
    loop
        invariant 1<=w<=16384,1<=h<=16384,filter<4,i<=total,x==i%w,total==w*h,p.len()>=total,p.len()==old(p).len(),
            budget.remaining as int+10*w*h==old(budget).remaining,
            goal==finish(old(p)@,w,filter,0,total as nat),goal==finish(p@,w,filter,i,(total-i) as nat),
            forall|j:int|total<=j<p.len() ==> p@[j]==old(p)@[j],
        decreases total-i,
    {
        reveal_with_fuel(finish,1);if i==total{return Ok(());}
        if filter==1 && w-x>=16 {
            let ghost q=(i as int)/(w as int);
            proof {
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod(i as int,w as int);
                assert(q<h) by(nonlinear_arith) requires i==q*w+x,0<=x<w,i<total,total==w*h,w>0;
                assert(i+16<=total) by(nonlinear_arith) requires i==q*w+x,x+16<=w,q<h,total==w*h,w>0;
            }
            horizontal16(p,w,total,i,x);
            proof {
                use vstd::arithmetic::div_mod::*;
                if x+16==w {
                    assert(i+16==(q+1)*w) by(nonlinear_arith) requires i==q*w+x,x+16==w;
                    lemma_fundamental_div_mod_converse(i as int+16,w as int,q+1,0);
                }else{
                    assert(i+16==q*w+x+16) by(nonlinear_arith) requires i==q*w+x;
                    lemma_fundamental_div_mod_converse(i as int+16,w as int,q,x as int+16);
                }
            }
            i+=16;x=if x+16==w{0}else{x+16};continue;
        }
        let pred=predict(p,w,filter,i,x);p[i]=((p[i] as u16+pred as u16)%256) as u8;
        proof{
            use vstd::arithmetic::div_mod::*;
            lemma_fundamental_div_mod(i as int,w as int);
            if x+1==w {
                assert(i+1==((i as int)/(w as int)+1)*w) by(nonlinear_arith)
                    requires i==w*((i as int)/(w as int))+x,x+1==w;
                lemma_fundamental_div_mod_converse(i+1,w as int,(i as int)/(w as int)+1,0);}
            else {
                assert(i+1==((i as int)/(w as int))*w+(x+1)) by(nonlinear_arith)
                    requires i==w*((i as int)/(w as int))+x;
                lemma_fundamental_div_mod_converse(i+1,w as int,(i as int)/(w as int),x+1);
            }
        }
        x=if x+1==w{0}else{x+1};i+=1;
    }
}
}
