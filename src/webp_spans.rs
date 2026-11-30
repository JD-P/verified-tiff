//! VP8L kernels selected once per row/tile span, refining the scalar model.
use super::*;
use crate::webp_pixels::{self as pix,Pixel};
use crate::webp_transforms::Transform;
use crate::webp_inverse as inv;
use crate::webp_predict as pred;
use crate::webp_simd as simd;
verus! {
#[verifier::spinoff_prover]
pub(super) fn select(t:Transform,data:&[Pixel],k:usize,x:usize,y:usize) -> (r:Result<(usize,Pixel),Error>)
    requires t.valid(),t.kind<2,k<t.width*t.height,x==k%t.width,y==k/t.width,
    ensures r.is_ok()==inv::coefficient(t,data@,k).is_some(),
        r.is_ok() ==> 1<=r.unwrap().0<=t.width-x && k+r.unwrap().0<=t.width*t.height,
        r.is_ok() ==> forall|j:usize|k<=j<k+r.unwrap().0 ==> #[trigger] inv::coefficient(t,data@,j)==Some(r.unwrap().1),
{
    reveal(inv::coefficient);
    let m=inv::matrix(t,data,k,x,y)?;let side=pix::size(t.bits);
    let rem=side-x%side;let n=if rem<t.width-x{rem}else{t.width-x};
    proof{
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(k as int,t.width as int);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(x as int,side as int);
    }
    assert(y<t.height) by(nonlinear_arith) requires k==y*t.width+x,x>=0,k<t.width*t.height,t.width>0;
    assert(k+n<=t.width*t.height) by(nonlinear_arith) requires k==y*t.width+x,y<t.height,n<=t.width-x,t.width>0;
    assert(inv::coefficient(t,data@,k)==Some(m));
    assert forall|p:usize|k<=p<k+n implies #[trigger] inv::coefficient(t,data@,p)==Some(m) by {
        let j=p as int-k as int;let q=x as int/side as int;let r=x as int%side as int;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(x as int+j,side as int,q,r+j);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(p as int,t.width as int,y as int,x as int+j);
        assert(p/t.width==y && p%t.width==x+j);
        assert((p%t.width)/side==x/side);
        assert(k/t.width==y && k%t.width==x);
    }
    Ok((n,m))
}
proof fn independent(t:Transform,data:Seq<Pixel>,a:Seq<Pixel>,b:Seq<Pixel>,k:usize)
    requires t.valid(),t.kind==1 || t.kind==2,k<a.len(),k<b.len(),a[k as int]==b[k as int],
    ensures inv::value(t,data,a,k)==inv::value(t,data,b,k),
{reveal(inv::value);}
#[inline(always)]
fn write4(t:Transform,data:&[Pixel],out:&mut[Pixel],k:usize,v:[Pixel;4])
    requires t.valid(),t.kind==1 || t.kind==2,k+4<=t.width*t.height,t.width*t.height<=old(out).len(),
        forall|j:int|0<=j<4 ==> #[trigger] inv::value(t,data@,old(out)@,(k+j) as usize)==Some(v@[j]),
    ensures final(out).len()==old(out).len(),
        inv::finish(t,data@,old(out)@,k,(t.width*t.height-k) as nat)==inv::finish(t,data@,final(out)@,(k+4) as usize,(t.width*t.height-k-4) as nat),
        forall|i:int|0<=i<old(out).len() && (i<k || i>=k+4) ==> final(out)@[i]==old(out)@[i],
{
    let ghost before=out@;let ghost goal=inv::finish(t,data@,out@,k,(t.width*t.height-k) as nat);
    let mut j=0usize;
    while j<4
        invariant j<=4,t.valid(),t.kind==1 || t.kind==2,k+4<=t.width*t.height,t.width*t.height<=out.len(),out.len()==before.len(),
            goal==inv::finish(t,data@,before,k,(t.width*t.height-k) as nat),
            goal==inv::finish(t,data@,out@,(k+j) as usize,(t.width*t.height-k-j) as nat),
            forall|n:int|j<=n<4 ==> #[trigger] inv::value(t,data@,out@,(k+n) as usize)==Some(v@[n]),
            forall|i:int|0<=i<out.len() && (i<k || i>=k+j) ==> out@[i]==before[i],
        decreases 4-j,
    {
        reveal_with_fuel(inv::finish,1);reveal(inv::value);
        let ghost previous=out@;
        assert(inv::value(t,data@,previous,(k+j) as usize)==Some(v@[j as int]));
        out[k+j]=v[j];
        assert forall|n:int|j+1<=n<4 implies #[trigger] inv::value(t,data@,out@,(k+n) as usize)==Some(v@[n]) by {
            assert(inv::value(t,data@,previous,(k+n) as usize)==Some(v@[n]));
            independent(t,data@,previous,out@,(k+n) as usize);
        }
        j=j+1;
    }
}
fn greens(t:Transform,data:&[Pixel],out:&mut[Pixel],start:usize,n:usize)
    requires t.valid(),t.kind==2,start+n<=t.width*t.height,t.width*t.height<=old(out).len(),
    ensures final(out).len()==old(out).len(),
        inv::finish(t,data@,old(out)@,start,(t.width*t.height-start) as nat)==inv::finish(t,data@,final(out)@,(start+n) as usize,(t.width*t.height-start-n) as nat),
        forall|i:int|0<=i<old(out).len() && (i<start || i>=start+n) ==> final(out)@[i]==old(out)@[i],
{
    let end=start+n;let mut k=start;let ghost before=out@;
    let ghost goal=inv::finish(t,data@,out@,start,(t.width*t.height-start) as nat);
    while k<end
        invariant t.valid(),t.kind==2,start<=k<=end,end==start+n,end<=t.width*t.height,t.width*t.height<=out.len(),out.len()==before.len(),
            goal==inv::finish(t,data@,before,start,(t.width*t.height-start) as nat),
            goal==inv::finish(t,data@,out@,k,(t.width*t.height-k) as nat),
            forall|i:int|0<=i<out.len() && (i<start || i>=k) ==> out@[i]==before[i],
        decreases end-k,
    {
        reveal(inv::value);reveal_with_fuel(inv::finish,1);
        if end-k>=4 {
            let mut p=[[0u8;4];4];let (_,tail)=out.split_at(k);let (span,_)=tail.split_at(4);p.copy_from_slice(span);
            let v=simd::green4(p);
            assert forall|j:int|0<=j<4 implies #[trigger] inv::value(t,data@,out@,(k+j) as usize)==Some(v@[j]) by {};
            write4(t,data,out,k,v);k=k+4;
        }else{out[k]=pred::add_green(out[k]);k=k+1;}
    }
}
pub(super) fn colors(t:Transform,data:&[Pixel],out:&mut[Pixel],start:usize,n:usize,m:Pixel)
    requires t.valid(),t.kind==1 || t.kind==2,1<=n,start+n<=t.width*t.height,t.width*t.height<=old(out).len(),
        t.kind==1 ==> forall|j:usize|start<=j<start+n ==> #[trigger] inv::coefficient(t,data@,j)==Some(m),
    ensures final(out).len()==old(out).len(),
        inv::finish(t,data@,old(out)@,start,(t.width*t.height-start) as nat)==inv::finish(t,data@,final(out)@,(start+n) as usize,(t.width*t.height-start-n) as nat),
        forall|i:int|0<=i<old(out).len() && (i<start || i>=start+n) ==> final(out)@[i]==old(out)@[i],
{
    if t.kind==2 {greens(t,data,out,start,n);return;}
    let end=start+n;let mut k=start;let ghost before=out@;
    let ghost goal=inv::finish(t,data@,out@,start,(t.width*t.height-start) as nat);
    while k<end
        invariant t.valid(),t.kind==1 || t.kind==2,start<=k<=end,end==start+n,end<=t.width*t.height,t.width*t.height<=out.len(),out.len()==before.len(),
            t.kind==1 ==> forall|j:usize|start<=j<end ==> #[trigger] inv::coefficient(t,data@,j)==Some(m),
            goal==inv::finish(t,data@,before,start,(t.width*t.height-start) as nat),
            goal==inv::finish(t,data@,out@,k,(t.width*t.height-k) as nat),
            forall|i:int|0<=i<out.len() && (i<start || i>=k) ==> out@[i]==before[i],
        decreases end-k,
    {
        reveal(inv::value);
        if end-k>=4 {
            let mut p=[[0u8;4];4];let (_,tail)=out.split_at(k);let (span,_)=tail.split_at(4);p.copy_from_slice(span);
            let v=if t.kind==2{simd::green4(p)}else{simd::color4(p,m)};
            assert forall|j:int|0<=j<4 implies #[trigger] inv::value(t,data@,out@,(k+j) as usize)==Some(v@[j]) by {
                if t.kind==1{assert(inv::coefficient(t,data@,(k+j) as usize)==Some(m));}
            }
            write4(t,data,out,k,v);k=k+4;
        }else{
            reveal_with_fuel(inv::finish,1);
            let v=if t.kind==2{pred::add_green(out[k])}else{pred::inverse_color(out[k],m)};
            if t.kind==1{assert(inv::coefficient(t,data@,k)==Some(m));}
            assert(inv::value(t,data@,out@,k)==Some(v));
            out[k]=v;k=k+1;
        }
    }
}

spec fn chain_prefix(s:Seq<Pixel>,start:usize,v:Seq<Pixel>,n:int) -> Seq<Pixel> {
    Seq::new(s.len(),|i:int|if start<=i<start+n {v[i-start]}else{s[i]})
}
proof fn chain_value(t:Transform,data:Seq<Pixel>,s:Seq<Pixel>,start:usize,x:usize,y:usize,v:Seq<Pixel>,n:int)
    requires t.valid(),t.kind==0,0<x,0<y<t.height,start==y*t.width+x,x+4<=t.width,
        start+4<=t.width*t.height,t.width*t.height<=s.len(),0<=n<4,v.len()==4,
        inv::coefficient(t,data,(start+n) as usize).is_some() && inv::coefficient(t,data,(start+n) as usize).unwrap()@[1]%16==12,
        v[n]==pred::sum(s[start+n],pred::prediction(12,
            if n==0{s[start-1]}else{v[n-1]},s[start+n-t.width],s[start+n-t.width-1],[0u8,0,0,0])),
    ensures inv::value(t,data,chain_prefix(s,start,v,n),(start+n) as usize)==Some(v[n]),
{
    reveal(inv::value);
    assert(start>t.width && t.width>=5) by(nonlinear_arith)
        requires start==y*t.width+x,y>0,x>0,x+4<=t.width;
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(start as int+n,t.width as int,y as int,x as int+n);
    assert(t.width*t.height<=268435456) by(nonlinear_arith) requires t.width<=16384,t.height<=16384;
    assert(0<=start as int+n<268435456);
    let at=start as int+n;
    assert((at as usize) as int==at);
    assert(at-t.width<start && at-t.width-1<start);
    assert(chain_prefix(s,start,v,n)[at-1]==(if n==0{s[start-1]}else{v[n-1]}));
    let prefix=chain_prefix(s,start,v,n);
    assert(at>t.width && (at as usize)%t.width==x+n);
    assert(prefix[at]==s[at] && prefix[at-t.width]==s[at-t.width] && prefix[at-t.width-1]==s[at-t.width-1]);
    let l=prefix[at-1];let u=prefix[at-t.width];let tl=prefix[at-t.width-1];let tr=prefix[at-t.width+1];
    assert(pred::prediction(12,l,u,tl,tr)@ =~= pred::prediction(12,l,u,tl,[0u8,0,0,0])@);
    assert(inv::value(t,data,prefix,(at as usize))==Some(v[n]));

}
#[inline(always)]
fn prediction_pixel(t:Transform,data:&[Pixel],out:&mut[Pixel],at:usize,value:Pixel)
    requires t.valid(),t.kind==0,at<t.width*t.height,t.width*t.height<=old(out).len(),
        inv::value(t,data@,old(out)@,at)==Some(value),
    ensures final(out)@==old(out)@.update(at as int,value),
        inv::finish(t,data@,old(out)@,at,(t.width*t.height-at) as nat)==
            inv::finish(t,data@,final(out)@,(at+1) as usize,(t.width*t.height-at-1) as nat),
{
    reveal_with_fuel(inv::finish,1);out[at]=value;
}
#[inline(always)]
fn chain_pixel(t:Transform,data:&[Pixel],out:&mut[Pixel],start:usize,x:usize,y:usize,v:[Pixel;4],n:usize,Ghost(source):Ghost<Seq<Pixel>>)
    requires t.valid(),t.kind==0,0<x,0<y<t.height,start==y*t.width+x,x+4<=t.width,n<4,
        start+4<=t.width*t.height,t.width*t.height<=old(out).len(),old(out)@==chain_prefix(source,start,v@,n as int),
        source.len()==old(out).len(),inv::coefficient(t,data@,(start+n) as usize).is_some() && inv::coefficient(t,data@,(start+n) as usize).unwrap()@[1]%16==12,
        v@[n as int]==pred::sum(source[start+n],pred::prediction(12,
            if n==0{source[start as int-1]}else{v@[n as int-1]},source[start+n-t.width],source[start+n-t.width-1],[0u8,0,0,0])),
    ensures final(out).len()==old(out).len(),final(out)@==chain_prefix(source,start,v@,n as int+1),
        inv::finish(t,data@,old(out)@,(start+n) as usize,(t.width*t.height-start-n) as nat)==
            inv::finish(t,data@,final(out)@,(start+n+1) as usize,(t.width*t.height-start-n-1) as nat),
{
    proof {chain_value(t,data@,source,start,x,y,v@,n as int);}
    prediction_pixel(t,data,out,start+n,v[n]);
    assert(out@ =~= chain_prefix(source,start,v@,n as int+1));
}
#[inline(always)]
#[verifier::spinoff_prover]
fn write_chain(t:Transform,data:&[Pixel],out:&mut[Pixel],start:usize,x:usize,y:usize,v:[Pixel;4])
    requires t.valid(),t.kind==0,0<x,0<y<t.height,start==y*t.width+x,x+4<=t.width,
        start+4<=t.width*t.height,t.width*t.height<=old(out).len(),
        forall|i:usize|start<=i<start+4 ==> inv::coefficient(t,data@,i).is_some() && inv::coefficient(t,data@,i).unwrap()@[1]%16==12,
        forall|j:int|0<=j<4 ==> #[trigger] v@[j]==pred::sum(old(out)@[start+j],pred::prediction(12,
            if j==0{old(out)@[start as int-1]}else{v@[j-1]},old(out)@[start+j-t.width],old(out)@[start+j-t.width-1],[0u8,0,0,0])),
    ensures final(out).len()==old(out).len(),
        inv::finish(t,data@,old(out)@,start,(t.width*t.height-start) as nat)==inv::finish(t,data@,final(out)@,(start+4) as usize,(t.width*t.height-start-4) as nat),
        forall|i:int|0<=i<old(out).len() && (i<start || i>=start+4) ==> final(out)@[i]==old(out)@[i],
{
    let ghost before=out@;
    let ghost goal=inv::finish(t,data@,before,start,(t.width*t.height-start) as nat);
    assert(out@ =~= chain_prefix(before,start,v@,0));
    chain_pixel(t,data,out,start,x,y,v,0,Ghost(before));
    assert(goal==inv::finish(t,data@,out@,(start+1) as usize,(t.width*t.height-start-1) as nat));
    chain_pixel(t,data,out,start,x,y,v,1,Ghost(before));
    assert(goal==inv::finish(t,data@,out@,(start+2) as usize,(t.width*t.height-start-2) as nat));
    chain_pixel(t,data,out,start,x,y,v,2,Ghost(before));
    assert(goal==inv::finish(t,data@,out@,(start+3) as usize,(t.width*t.height-start-3) as nat));
    chain_pixel(t,data,out,start,x,y,v,3,Ghost(before));

}
#[inline(always)]
fn read4(out:&[Pixel],start:usize) -> (p:[Pixel;4])
    requires start as int+4<=out.len(),
    ensures forall|j:int|0<=j<4 ==> #[trigger] p@[j]==out@[start+j],
{
    let mut p=[[0u8;4];4];let (_,tail)=out.split_at(start);let (span,_)=tail.split_at(4);p.copy_from_slice(span);p
}
proof fn copied_chain(p:[Pixel;4],top:[Pixel;4],left:Pixel,tl:Pixel,v:[Pixel;4],source:Seq<Pixel>,start:usize,w:usize)
    requires w>=5,start>w,start as int+4<=source.len(),v==simd::chain12(p,top,left,tl),
        left==source[start as int-1],tl==source[start as int-w-1],
        forall|j:int|0<=j<4 ==> #[trigger] p@[j]==source[start+j],
        forall|j:int|0<=j<4 ==> #[trigger] top@[j]==source[start+j-w],
    ensures forall|j:int|0<=j<4 ==> #[trigger] v@[j]==pred::sum(source[start+j],pred::prediction(12,
        if j==0{source[start as int-1]}else{v@[j-1]},source[start+j-w],source[start+j-w-1],[0u8,0,0,0])),
{
    assert forall|j:int|0<=j<4 implies #[trigger] v@[j]==pred::sum(source[start+j],pred::prediction(12,
        if j==0{source[start as int-1]}else{v@[j-1]},source[start+j-w],source[start+j-w-1],[0u8,0,0,0])) by {
        simd::chain12_at(p,top,left,tl,v,j);
        if j>0 {assert(top@[j-1]==source[start+j-w-1]);}
    }
}
#[inline(always)]
fn predicted4(out:&[Pixel],start:usize,w:usize) -> (v:[Pixel;4])
    requires w>=5,start>w,start as int+4<=out.len(),
    ensures forall|j:int|0<=j<4 ==> #[trigger] v@[j]==pred::sum(out@[start+j],pred::prediction(12,
        if j==0{out@[start as int-1]}else{v@[j-1]},out@[start+j-w],out@[start+j-w-1],[0u8,0,0,0])),
{
    let ghost before=out@;
    let p=read4(out,start);let top=read4(out,start-w);
    let left=out[start-1];let upper_left=out[start-w-1];
    let v=simd::predict12x4(p,top,left,upper_left);
    proof {copied_chain(p,top,left,upper_left,v,before,start,w);}
    v
}
#[inline(always)]
fn predict_four(t:Transform,data:&[Pixel],out:&mut[Pixel],start:usize,x:usize,y:usize)
    requires t.valid(),t.kind==0,0<x,0<y<t.height,start==y*t.width+x,x+4<=t.width,
        start+4<=t.width*t.height,t.width*t.height<=old(out).len(),
        forall|i:usize|start<=i<start+4 ==> inv::coefficient(t,data@,i).is_some() && inv::coefficient(t,data@,i).unwrap()@[1]%16==12,
    ensures final(out).len()==old(out).len(),
        inv::finish(t,data@,old(out)@,start,(t.width*t.height-start) as nat)==inv::finish(t,data@,final(out)@,(start+4) as usize,(t.width*t.height-start-4) as nat),
        forall|i:int|0<=i<old(out).len() && (i<start || i>=start+4) ==> final(out)@[i]==old(out)@[i],
{
    assert(start>t.width && t.width>=5) by(nonlinear_arith)
        requires start==y*t.width+x,y>0,x>0,x+4<=t.width;
    let v=predicted4(out,start,t.width);
    write_chain(t,data,out,start,x,y,v);
}
#[inline(always)]
pub(super) fn predict(t:Transform,data:&[Pixel],out:&mut[Pixel],start:usize,n:usize,x:usize,y:usize,m:Pixel,mode:usize)
    requires t.valid(),t.kind==0,1<=n,0<x<t.width,0<y<t.height,start==y*t.width+x,n<=t.width-x,
        t.width*t.height<=old(out).len(),mode==m[1]%16,mode<=13,
        forall|j:usize|start<=j<start+n ==> #[trigger] inv::coefficient(t,data@,j)==Some(m),
    ensures final(out).len()==old(out).len(),
        inv::finish(t,data@,old(out)@,start,(t.width*t.height-start) as nat)==inv::finish(t,data@,final(out)@,(start+n) as usize,(t.width*t.height-start-n) as nat),
        forall|i:int|0<=i<old(out).len() && (i<start || i>=start+n) ==> final(out)@[i]==old(out)@[i],
{
    assert(start+n<=t.width*t.height) by(nonlinear_arith) requires start==y*t.width+x,y<t.height,n<=t.width-x,t.width>0;
    assert(start>t.width) by(nonlinear_arith) requires start==y*t.width+x,y>0,x>0,t.width>0;
    let end=start+n;let mut k=start;
    let mut left=out[start-1];let mut tl=out[start-t.width-1];
    let ghost before=out@;let ghost goal=inv::finish(t,data@,out@,start,(t.width*t.height-start) as nat);
    while k<end
        invariant t.valid(),t.kind==0,0<x<t.width,0<y<t.height,start==y*t.width+x,
            start<=k<=end,end==start+n,n<=t.width-x,end<=t.width*t.height,start>t.width,
            t.width*t.height<=out.len(),out.len()==before.len(),mode==m[1]%16,mode<=13,
            left==out@[k-1],tl==out@[k-t.width-1],
            forall|j:usize|start<=j<end ==> #[trigger] inv::coefficient(t,data@,j)==Some(m),
            goal==inv::finish(t,data@,before,start,(t.width*t.height-start) as nat),
            goal==inv::finish(t,data@,out@,k,(t.width*t.height-k) as nat),
            forall|i:int|0<=i<out.len() && (i<start || i>=k) ==> out@[i]==before[i],
        decreases end-k,
    {
        reveal(inv::value);reveal_with_fuel(inv::finish,1);
        proof{vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(k as int,t.width as int,y as int,(x+k-start) as int);}
        if mode==12 && end-k>=4 {
            predict_four(t,data,out,k,x+(k-start),y);
            left=out[k+3];tl=out[k+3-t.width];k+=4;
            continue;
        }
        let top=out[k-t.width];
        let v=if mode==12{simd::predict12(out[k],left,top,tl)}else{
            pred::add_pixel(out[k],pred::predict(mode,left,top,tl,out[k-t.width+1]))
        };
        assert(inv::coefficient(t,data@,k)==Some(m));
        assert(k%t.width==x+k-start && k>=t.width);
        assert(inv::value(t,data@,out@,k)==Some(v));
        out[k]=v;left=v;tl=top;k=k+1;
    }
}
}
