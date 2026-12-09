//! VP8 coefficient token, category, zigzag and signed dequantization model.
use super::*;
use crate::vp8_bool as ar;
use crate::vp8_tree as tr;
verus! {
pub(super) const TREE:[i16;22]=[0,1,-1,2,-2,3,4,6,-3,5,-4,-5,7,8,-6,-7,9,10,-8,-9,-10,-11];
pub(super) const BANDS:[usize;16]=[0,1,2,3,6,4,5,6,6,6,6,6,6,6,6,7];
pub(super) const ZIGZAG:[usize;16]=[0,1,4,8,5,2,3,6,9,12,13,10,7,11,14,15];
pub(super) const CATS:[[u8;11];6]=[
    [159,0,0,0,0,0,0,0,0,0,0],[165,145,0,0,0,0,0,0,0,0,0],
    [173,148,140,0,0,0,0,0,0,0,0],[176,155,140,135,0,0,0,0,0,0,0],
    [180,157,141,134,130,0,0,0,0,0,0],[254,254,243,230,196,177,153,140,133,130,129]];
pub(super) const LENGTHS:[usize;6]=[1,2,3,4,5,11];
pub(super) const BASE:[u32;6]=[5,7,11,19,35,67];
pub(super) open spec fn magnitude(s:Seq<u8>,r:ar::Reader,token:u8) -> Option<(u32,ar::Reader)> {
    if token<2 || token>11{None}else if token<6{Some(((token-1) as u32,r))}else{
        let c=token as int-6;let p=CATS[c]@.take(LENGTHS[c] as int);
        let v=tr::suffix(s,r,p,0,0,p.len());
        if v.is_none(){None}else{Some(((BASE[c]+v.unwrap().0) as u32,v.unwrap().1))}
    }
}
#[inline(always)]
fn number(s:&[u8],r:ar::Reader,token:u8) -> (out:Result<(u32,ar::Reader),Error>)
    requires r.valid(s@),
    ensures out.is_ok()==magnitude(s@,r,token).is_some(),
        out.is_ok() ==> out.unwrap()==magnitude(s@,r,token).unwrap() && out.unwrap().1.valid(s@) && 1<=out.unwrap().0<=2114,
{
    if token<2 || token>11{return Err(Error::Invalid);}
    if token<6{return Ok(((token-1) as u32,r));}
    let c=(token-6) as usize;let n=LENGTHS[c];let base=BASE[c];let (p,_)=CATS[c].split_at(n);
    assert(1<=n<=11 && 5<=base<=67);
    let (v,t)=tr::extra(s,r,p)?;assert(v<=2047);
    Ok((base+v,t))
}
pub(super) open spec fn wrapped(v:int) -> int {let u=(v+4294967296)%65536;if u>=32768{u-65536}else{u}}
#[inline(always)]
pub(super) fn wrap(v:i64) -> (r:i32)
    requires -1000000000<=v<=1000000000,
    ensures r==wrapped(v as int),-32768<=r<=32767,
{
    let u=((v+4294967296) as u64)%65536;
    if u>=32768{u as i32-65536}else{u as i32}
}
pub(super) open spec fn signed(s:Seq<u8>,r:ar::Reader,token:u8,q:u16) -> Option<(i32,ar::Reader)> {
    let v=magnitude(s,r,token);if v.is_none(){None}else{
        let sign=ar::symbol(s,v.unwrap().1,128);
        if sign.is_none(){None}else{
            let x=v.unwrap().0 as int*q;
            Some((wrapped(if sign.unwrap().0{-x}else{x}) as i32,sign.unwrap().1))
        }
    }
}
#[inline(always)]
fn dequant(s:&[u8],r:ar::Reader,token:u8,q:u16) -> (out:Result<(i32,ar::Reader),Error>)
    requires r.valid(s@),
    ensures out.is_ok()==signed(s@,r,token,q).is_some(),
        out.is_ok() ==> out.unwrap()==signed(s@,r,token,q).unwrap() && out.unwrap().1.valid(s@) && -32768<=out.unwrap().0<=32767,
{
    let (v,mut t)=number(s,r,token)?;let negative=ar::bit_mut(s,&mut t,128)?;
    assert(v as int*q<=138541990) by(nonlinear_arith) requires v<=2114,q<=65535;
    let x=v as i64*q as i64;let x=if negative{-x}else{x};Ok((wrap(x),t))
}
pub(super) open spec fn probabilities(h:Seq<i32>,kind:usize,n:usize,ctx:usize) -> Seq<u8> {
    Seq::new(11,|j:int|h[38+((kind*8+BANDS[n as int])*3+ctx)*11+j] as u8)
}
#[inline(always)]
fn branch(s:&[u8],r:&mut ar::Reader,p:u8) -> (v:Result<bool,Error>)
    requires old(r).valid(s@),
    ensures v.is_ok()==ar::symbol(s@,*old(r),p).is_some(),
        v.is_ok() ==> (v.unwrap(),*final(r))==ar::symbol(s@,*old(r),p).unwrap() && final(r).valid(s@),
{
    ar::bit_mut(s,r,p)
}

#[inline(always)]
fn bounded_index(v:usize,limit:usize) -> (r:usize)
    requires v<=limit,
    ensures r==v,r<=limit,
{if v>limit{limit}else{v}}
#[inline(always)]
fn kind_index(v:usize) -> (r:usize)
    requires v<4,
    ensures r==v,r<4,
{let r=v&3;assert(r==v) by(bit_vector) requires v<4,r==v&3;r}
#[inline(always)]
fn band_index(v:usize) -> (r:usize)
    requires v<8,
    ensures r==v,r<8,
{let r=v&7;assert(r==v) by(bit_vector) requires v<8,r==v&7;r}
// This fixed VP8 tree indexes only the probabilities on the selected path.
// A zero coefficient skips its successor's end-of-block decision.
#[inline(always)]
#[verifier::spinoff_prover]
fn token(s:&[u8],reader:&mut ar::Reader,h:&[i32;1096],kind:usize,n:usize,ctx:usize,zero:bool)
    -> (out:Result<u8,Error>)
    requires old(reader).valid(s@),kind<4,n<16,ctx<3,
    ensures out.is_ok()==tr::walk(s@,*old(reader),probabilities(h@,kind,n,ctx),TREE@,if zero {1} else {0},32).is_some(),
        out.is_ok() ==> (out.unwrap(),*final(reader))==tr::walk(s@,*old(reader),probabilities(h@,kind,n,ctx),TREE@,if zero {1} else {0},32).unwrap()
            && final(reader).valid(s@),
{
    let n=bounded_index(n,15);let ctx=bounded_index(ctx,2);let kind=kind_index(kind);
    let raw=BANDS[n];assert(raw<8);let band=band_index(raw);
    let at=38+((kind*8+band)*3+ctx)*11;
    let t=reader;
    proof {reveal_with_fuel(tr::walk,8);}
    let value=if !zero && !branch(s,t,h[at] as u8)? {0}
        else if !branch(s,t,h[at+1] as u8)? {1}
        else if !branch(s,t,h[at+2] as u8)? {2}
        else if !branch(s,t,h[at+3] as u8)? {
            if !branch(s,t,h[at+4] as u8)? {3}
            else if !branch(s,t,h[at+5] as u8)? {4} else {5}
        } else if !branch(s,t,h[at+6] as u8)? {
            if !branch(s,t,h[at+7] as u8)? {6} else {7}
        } else if !branch(s,t,h[at+8] as u8)? {
            if !branch(s,t,h[at+9] as u8)? {8} else {9}
        } else if !branch(s,t,h[at+10] as u8)? {10} else {11};
    Ok(value)
}
#[derive(Clone,Copy)]
pub(super) struct State {pub reader:ar::Reader,pub n:usize,pub ctx:usize,pub zero:bool,pub done:bool}
pub(super) open spec fn advance(s:Seq<u8>,h:Seq<i32>,kind:usize,q0:u16,q1:u16,st:State,out:Seq<i32>) -> Option<(State,Seq<i32>)> {
    let p=probabilities(h,kind,st.n,st.ctx);
    let t=tr::walk(s,st.reader,p,TREE@,if st.zero{1usize}else{0usize},32);
    if t.is_none(){None}else{
        let token=t.unwrap().0;let reader=t.unwrap().1;
        if token==0{Some((State {reader,done:true,..st},out))}
        else if token==1{Some((State {reader,n:(st.n+1) as usize,ctx:0,zero:true,..st},out))}
        else{
            let v=signed(s,reader,token,if st.n==0{q0}else{q1});
            if v.is_none(){None}else{Some((State {reader:v.unwrap().1,n:(st.n+1) as usize,ctx:if token==2{1usize}else{2usize},zero:false,..st},out.update(ZIGZAG[st.n as int] as int,v.unwrap().0)))}
        }
    }
}
#[verifier::opaque]
pub(super) open spec fn finish(s:Seq<u8>,h:Seq<i32>,kind:usize,q0:u16,q1:u16,st:State,out:Seq<i32>,fuel:nat) -> Option<(State,Seq<i32>)> decreases fuel {
    if st.n==16 || st.done{Some((st,out))}else if fuel==0{None}else{
        let a=advance(s,h,kind,q0,q1,st,out);
        if a.is_none(){None}else{finish(s,h,kind,q0,q1,a.unwrap().0,a.unwrap().1,(fuel-1) as nat)}
    }
}
#[inline(always)]
pub(super) fn decode(s:&[u8],r:&mut ar::Reader,h:&[i32;1096],kind:usize,ctx:usize,first:usize,q0:u16,q1:u16,out:&mut[i32;16]) -> (res:Result<usize,Error>)
    requires old(r).valid(s@),kind<4,ctx<3,first<=1,forall|i:int|0<=i<16 ==> -32768<=#[trigger] old(out)@[i]<=32767,
    ensures res.is_ok()==finish(s@,h@,kind,q0,q1,State {reader:*old(r),n:first,ctx,zero:false,done:false},old(out)@,17).is_some(),
        res.is_ok() ==> {
            let d=finish(s@,h@,kind,q0,q1,State {reader:*old(r),n:first,ctx,zero:false,done:false},old(out)@,17).unwrap();
            (res.unwrap(),*final(r))==(d.0.n,d.0.reader) && final(out)@==d.1 && final(r).valid(s@) && first<=res.unwrap()<=16
        },
        forall|i:int|0<=i<16 ==> -32768<=#[trigger] final(out)@[i]<=32767,
        res.is_ok() && res.unwrap()<=1 ==> forall|k:int|1<=k<16 ==> #[trigger] final(out)@[k]==old(out)@[k],
{
    let ghost initial=State {reader:*r,n:first,ctx,zero:false,done:false};
    // Keep the arithmetic decoder in a private local for the whole block.
    // This lets the machine-code loop retain its range, value and reservoir in
    // registers instead of publishing every intermediate symbol through the
    // macroblock's nested reader field.  Only a complete coefficient block is
    // committed to the caller.
    let mut reader=*r;
    let mut n=first;let mut context=ctx;let mut zero=false;let mut done=false;let mut fuel=17usize;
    let ghost goal=finish(s@,h@,kind,q0,q1,initial,out@,17);
    loop
        invariant reader.valid(s@),kind<4,context<3,first<=n<=16,fuel<=17,first<=1,
            goal==finish(s@,h@,kind,q0,q1,initial,old(out)@,17),
            goal==finish(s@,h@,kind,q0,q1,State {reader,n,ctx:context,zero,done},out@,fuel as nat),
            initial==(State {reader:*old(r),n:first,ctx,zero:false,done:false}),
            forall|i:int|0<=i<16 ==> -32768<=#[trigger] out@[i]<=32767,
            n<=1 ==> forall|k:int|1<=k<16 ==> #[trigger] out@[k]==old(out)@[k],
        decreases fuel,
    {
        reveal_with_fuel(finish,1);
        if n==16 || done{*r=reader;return Ok(n);}
        if fuel==0{return Err(Error::Invalid);}
        let ghost prev=State {reader,n,ctx:context,zero,done};let ghost before=out@;
        let token=token(s,&mut reader,h,kind,n,context,zero)?;
        if token==0{done=true;}
        else if token==1{n+=1;context=0;zero=true;}
        else{
            let q=if n==0{q0}else{q1};let (v,next)=dequant(s,reader,token,q)?;reader=next;
            let z=ZIGZAG[n];assert(z<16);out[z]=v;
            n+=1;context=if token==2{1}else{2};zero=false;
        }
        assert(advance(s@,h@,kind,q0,q1,prev,before)==Some((State {reader,n,ctx:context,zero,done},out@)));fuel-=1;
    }
}
}
