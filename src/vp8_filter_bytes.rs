//! Saturating byte-lane VP8 filtering, refining the original wide kernel.
use super::*;
use crate::vp8_filter_kernel as kernel;
use crate::vp8_filter_lanes::rounded;
use crate::vp8_filter_lanes as lanes;
verus! {
spec fn signed_clip(v:int) -> int {kernel::bounded(v,-128,127)}
#[inline(always)]
fn difference(a:u8,b:u8) -> (r:u8)
    ensures r as int==kernel::absolute(a as int-b as int),
{
    let x=a.saturating_sub(b);let y=b.saturating_sub(a);let v=x|y;
    if a>=b {assert(y==0);assert(v==x) by(bit_vector) requires v==x|y,y==0;}
    else {assert(x==0);assert(v==y) by(bit_vector) requires v==x|y,x==0;}
    v
}
proof fn allowed(a:int,b:int,limit:u8)
    requires 0<=a<=255,0<=b<=255,limit<255,
    ensures (kernel::bounded(kernel::bounded(2*a,0,255)+b/2,0,255)<=limit)==(4*a+b<=2*limit as int+1),
{
    quotient_remainder(b,2);
    if 2*a>255 {}else if 2*a+b/2>255 {}else{}
}
#[inline(always)]
fn signed(v:u8) -> (r:i8) ensures r as int==v as int-128,
{(v as i16-128) as i8}
#[inline(always)]
fn unsigned(v:i8) -> (r:u8) ensures r as int==v as int+128,
{(v as i16+128) as u8}
#[inline(always)]
fn saturate(v:i16) -> (r:i8) ensures r as int==signed_clip(v as int),
{if v< -128{-128}else if v>127{127}else{v as i8}}
#[inline(always)]
fn add(a:i8,b:i8) -> (r:i8) ensures r as int==signed_clip(a as int+b as int),
{saturate(a as i16+b as i16)}
#[inline(always)]
fn sub(a:i8,b:i8) -> (r:i8) ensures r as int==signed_clip(a as int-b as int),
{saturate(a as i16-b as i16)}
#[inline(always)]
fn three(a:i8,d:i8) -> (r:i8)
    ensures r as int==signed_clip(a as int+3*d as int),
{
    let r=add(add(add(a,d),d),d);
    proof {
        if d>=0 {
            if a as int+d>127 {}else if a as int+2*d>127 {}else if a as int+3*d>127 {}else{}
        }else{
            if a as int+d< -128 {}else if a as int+2*d< -128 {}else if a as int+3*d< -128 {}else{}
        }
    }
    r
}
proof fn half_model(v:int,bias:int)
    requires -1000<=v<=1000,bias==3 || bias==4,
    ensures kernel::divided(signed_clip(signed_clip(v)+bias),8)==kernel::bounded(kernel::divided(v+bias,8),-16,15),
{
    if v< -128 {}else if v>127 {}else if v+bias>127 {}else{}
}
#[inline(always)]
fn half(a:i8,bias:i8,Ghost(v):Ghost<int>) -> (r:i8)
    requires -1000<=v<=1000,a as int==signed_clip(v),bias==3 || bias==4,
    ensures r as int==kernel::bounded(kernel::divided(v+bias,8),-16,15),-16<=r<=15,
{
    let t=add(a,bias);let r=t>>3;
    assert((r as i16)*8<=t as i16 && (t as i16)<(r as i16)*8+8) by(bit_vector) requires r==t>>3;
    proof {half_model(v,bias as int);}
    r
}
#[inline(always)]
fn adjust(p:u8,d:i16) -> (r:u8)
    requires -128<=d<=127,
    ensures r==crate::vp8_predict::clipped(p as int+d as int),
{
    unsigned(add(signed(p),d as i8))
}
#[inline(always)]
#[verifier::spinoff_prover]
fn filtered_lane(e:[u8;8],simple:bool,edge:bool,limit:u8,inner:u8,threshold:u8) -> (out:[u8;8])
    requires limit<255,
    ensures forall|k:int|0<=k<8 ==> #[trigger] out@[k]==kernel::sample(e@,simple,edge,limit,inner,threshold,k as usize),
{
    let mut out=e;
        let p3=e[0];let p2=e[1];let p1=e[2];let p0=e[3];
        let q0=e[4];let q1=e[5];let q2=e[6];let q3=e[7];
        let d0=difference(p0,q0);let d1=difference(p1,q1);
        let score=d0.saturating_add(d0).saturating_add(d1/2);let ok=score<=limit;
        proof {allowed(d0 as int,d1 as int,limit);}
        let smooth=(difference(p3,p2)<=inner)&(difference(p2,p1)<=inner)&(difference(p1,p0)<=inner)
            &(difference(q3,q2)<=inner)&(difference(q2,q1)<=inner)&(difference(q1,q0)<=inner);
        let apply=ok&(simple|smooth);
        let narrow=simple|(difference(p1,p0)>threshold)|(difference(q1,q0)>threshold);
        let strong=edge&!narrow;
        let correction=sub(signed(p1),signed(q1));
        let diff=sub(signed(q0),signed(p0));
        let initial=if edge|narrow{correction}else{0i8};
        let a=three(initial,diff);let a=if apply{a}else{0};
        let ghost near=3*(q0 as int-p0 as int)+if edge || narrow{signed_clip(p1 as int-q1 as int)}else{0int};
        proof {
            if apply {
                assert(d0<=127) by(nonlinear_arith) requires 4*d0+d1<=2*limit as int+1,limit<255,d1>=0;
                if p0>=q0 {}else{}
                assert(diff as int==q0 as int-p0 as int);
            }
            assert(a as int==signed_clip(if apply{near}else{0int}));
        }
        let half1=half(a,4,Ghost(if apply{near}else{0int}));
        let half2=half(a,3,Ghost(if apply{near}else{0int}));
        let wide1=rounded(27*a as i16+63,7);
        let wide2=rounded(18*a as i16+63,7);
        let wide3=rounded(9*a as i16+63,7);
        let p_adj=if !apply{0i16}else if strong{wide1}else{half2 as i16};
        let q_adj=if !apply{0i16}else if strong{wide1}else{half1 as i16};
        let mid=if !apply|narrow{0i16}else if edge{wide2}else{rounded(half1 as i16+1,1)};
        let far=if apply&strong{wide3}else{0i16};
        out[1]=adjust(p2,far);out[2]=adjust(p1,mid);out[3]=adjust(p0,p_adj);
        out[4]=adjust(q0,-q_adj);out[5]=adjust(q1,-mid);out[6]=adjust(q2,-far);
        assert forall|k:int|0<=k<8 implies #[trigger] out@[k]==kernel::sample(e@,simple,edge,limit,inner,threshold,k as usize) by {
            if k==0 {}else if k==1 {}else if k==2 {}else if k==3 {}else if k==4 {}else if k==5 {}else if k==6 {}else{}
        }
    out
}
pub(super) open spec fn samples<const N:usize>(taps:[[u8;N];8],lane:int) -> Seq<u8> {Seq::new(8,|k:int|taps@[k]@[lane])}
#[verifier::spinoff_prover]
proof fn projection<const N:usize>(taps:[[u8;N];8],input:[[u8;16];8],j:int,k:int,simple:bool,edge:bool,limit:u8,inner:u8,threshold:u8)
    requires N==8 || N==16,0<=j<N,0<=k<8,
        forall|r:int|0<=r<8 ==> #[trigger] input@[r]@[j]==taps@[r]@[j],
    ensures verified_tiff_simd::edge_component(input,j,k,simple,edge,limit,inner,threshold)==kernel::sample(samples(taps,j),simple,edge,limit,inner,threshold,k as usize),
{
    assert(input@[0]@[j]==taps@[0]@[j] && input@[1]@[j]==taps@[1]@[j] && input@[2]@[j]==taps@[2]@[j] && input@[3]@[j]==taps@[3]@[j]);
    assert(input@[4]@[j]==taps@[4]@[j] && input@[5]@[j]==taps@[5]@[j] && input@[6]@[j]==taps@[6]@[j] && input@[7]@[j]==taps@[7]@[j]);
    if k==0 {}else if k==1 {}else if k==2 {}else if k==3 {}else if k==4 {}else if k==5 {}else if k==6 {}else{}
}
#[inline(always)]
#[verifier::loop_isolation(false)]
pub(super) fn rows<const N:usize>(taps:[[u8;N];8],simple:bool,edge:bool,limit:u8,inner:u8,threshold:u8) -> (out:[[u8;N];8])
    requires limit<255,N==8 || N==16,
    ensures forall|k:int,j:int|0<=k<8 && 0<=j<N ==> #[trigger] out@[k]@[j]==kernel::sample(samples(taps,j),simple,edge,limit,inner,threshold,k as usize),
{
    if verified_tiff_simd::available() {
        let mut input=[[0u8;16];8];let mut k=0usize;
        while k<8
            invariant k<=8,N==8 || N==16,
                forall|r:int,j:int|0<=r<k && 0<=j<N ==> #[trigger] input@[r]@[j]==taps@[r]@[j],
            decreases 8-k,
        {
            let (prefix,_)=input[k].split_at_mut(N);prefix.copy_from_slice(&taps[k]);k+=1;
        }
        let values=verified_tiff_simd::edge16(input,simple,edge,limit,inner,threshold);
        let mut out=taps;let mut k=0usize;
        while k<8
            invariant k<=8,N==8 || N==16,
                forall|r:int,j:int|0<=r<k && 0<=j<N ==> #[trigger] out@[r]@[j]==values@[r]@[j],
            decreases 8-k,
        {
            let (prefix,_)=values[k].split_at(N);out[k].copy_from_slice(prefix);k+=1;
        }
        assert forall|k:int,j:int|0<=k<8 && 0<=j<N implies #[trigger] out@[k]@[j]==kernel::sample(samples(taps,j),simple,edge,limit,inner,threshold,k as usize) by {
            projection(taps,input,j,k,simple,edge,limit,inner,threshold);
        }
        return out;
    }
    let mut out=taps;let mut lane=0usize;
    while lane<N
        invariant lane<=N,
            forall|k:int,j:int|0<=k<8 && lane<=j<N ==> #[trigger] out@[k]@[j]==taps@[k]@[j],
            forall|k:int,j:int|0<=k<8 && 0<=j<lane ==> #[trigger] out@[k]@[j]==kernel::sample(samples(taps,j),simple,edge,limit,inner,threshold,k as usize),
        decreases N-lane,
    {
        let e=[taps[0][lane],taps[1][lane],taps[2][lane],taps[3][lane],taps[4][lane],taps[5][lane],taps[6][lane],taps[7][lane]];
        assert(e@ =~= samples(taps,lane as int));
        let value=filtered_lane(e,simple,edge,limit,inner,threshold);
        out[1][lane]=value[1];out[2][lane]=value[2];out[3][lane]=value[3];
        out[4][lane]=value[4];out[5][lane]=value[5];out[6][lane]=value[6];
        lane+=1;
    }
    out
}
}
