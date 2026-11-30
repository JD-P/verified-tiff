//! Bounded endpoint attempt; capacity exhaustion selects the original decoder.
use super::*;
use crate::{fax_row::{self as fr,State},fax_bits::{self as fb,Bits}};
verus! {
#[inline(always)]
fn advance_known(s:&[u8],reference:&[u32;256],rn:usize,w:usize,st:State,n:usize,q:Bits,ends:&mut[u32;256]) -> (r:State)
    requires st.valid_for(s@,old(ends)@,w),st.a<w,st.n<=254,rn<=256,n<=w-st.a,
        q.valid(s@),q.end==st.bits.end,q.lsb==st.bits.lsb,st.bits.pos<q.pos,
        fb::run(s@,st.bits,st.n%2==1,(w-st.a) as usize,0,1026)==Some((n,q)),
    ensures fr::step(s@,reference@.subrange(0,rn as int),w,false,st.model(old(ends)@)).is_some(),
        r.model(final(ends)@)==fr::step(s@,reference@.subrange(0,rn as int),w,false,st.model(old(ends)@)).unwrap(),
        r.valid_for(s@,final(ends)@,w),r.a==st.a+n,r.bits==q,r.n<=st.n as int+1,r.n%2==(st.n as int+1)%2,
{
    reveal(fr::step);let a=st.a+n;
    let ghost before=ends@.subrange(0,st.n as int);
    ends[st.n]=a as u32;let mut count=st.n+1;
    assert(ends@.subrange(0,count as int) =~= before.push(a as u32));
    if n==0 && a<w && count>=2 && count%2==0 && ends[count-1]==ends[count-2] &&
        ((count==2 && a==0) || (count>2 && ends[count-1]==ends[count-3])) {count=count-2;}
    assert(ends@.subrange(0,count as int) =~= fr::normalized(before.push(a as u32),a,w));
    State{bits:q,a,bi:st.bi,n:count}
}
#[inline(always)]
fn advance(s:&[u8],reference:&[u32;256],rn:usize,w:usize,td:bool,st:State,ends:&mut [u32;256]) -> (r:Result<Option<State>,Error>)
    requires st.valid_for(s@,old(ends)@,w),rn<=256,
    ensures (r.is_err() || r.unwrap().is_some()) ==> r.is_ok()==fr::step(s@,reference@.subrange(0,rn as int),w,td,st.model(old(ends)@)).is_some(),
        r.is_ok() && r.unwrap().is_some() ==> r.unwrap().unwrap().model(final(ends)@)==fr::step(s@,reference@.subrange(0,rn as int),w,td,st.model(old(ends)@)).unwrap(),
        r.is_ok() && r.unwrap().is_some() ==> r.unwrap().unwrap().valid_for(s@,final(ends)@,w) && st.bits.pos<r.unwrap().unwrap().bits.pos && r.unwrap().unwrap().bits.end==st.bits.end && r.unwrap().unwrap().bits.lsb==st.bits.lsb,
{
    if st.n>254{return Ok(None);}
    reveal(fr::step);let black=st.n%2==1;
    if st.a>=w || st.n>65536 {return Err(Error::Invalid);}
    if !td {
        let (n,q)=fb::length(s,st.bits,black,w-st.a)?;let a=st.a+n;
        let ghost before=ends@.subrange(0,st.n as int);
        ends[st.n]=a as u32;let mut count=st.n+1;
        assert(ends@.subrange(0,count as int) =~= before.push(a as u32));
        if n==0 && a<w && count>=2 && count%2==0 && ends[count-1]==ends[count-2] &&
            ((count==2 && a==0) || (count>2 && ends[count-1]==ends[count-3])) {count=count-2;}
        assert(ends@.subrange(0,count as int) =~= fr::normalized(before.push(a as u32),a,w));
        return Ok(Some(State {bits:q,a,bi:st.bi,n:count}));
    }
    let (kind,q)=fr::read_mode(s,st.bits)?;
    if kind==9 {
        let (n1,q1)=fb::length(s,q,black,w-st.a)?;let a1=st.a+n1;
        let (n2,q2)=fb::length(s,q1,!black,w-a1)?;let a2=a1+n2;
        let bi=fr::find_reference(reference,rn,st.bi,a2,w)?;
        let ghost before=ends@.subrange(0,st.n as int);
        ends[st.n]=a1 as u32;ends[st.n+1]=a2 as u32;
        assert(ends@.subrange(0,st.n as int+2) =~= before.push(a1 as u32).push(a2 as u32));
        Ok(Some(State {bits:q2,a:a2,bi,n:st.n+2}))
    } else {
        let bi=if st.n==0 {st.bi} else {fr::find_reference(reference,rn,st.bi,st.a,w)?};
        let v=fr::reference_at(reference,rn,bi,w);
        let to=if kind==8 {fr::reference_at(reference,rn,bi+1,w) as i64} else {(v as i64)+(kind as i64)};
        if to<(st.a as i64) || to>(w as i64) || (kind<0 && bi==0) || (kind>=0 && bi>65538) {return Err(Error::Invalid);}
        let next=if kind==8 {bi+2} else if kind<0 {bi-1} else {bi+1};
        let ghost before=ends@.subrange(0,st.n as int);
        let count=if kind==8 {st.n} else {ends[st.n]=to as u32;st.n+1};
        assert(ends@.subrange(0,count as int) =~= if kind==8 {before} else {before.push(to as u32)});
        Ok(Some(State {bits:q,a:to as usize,bi:next,n:count}))
    }
}

#[inline(never)]
pub(super) fn row<const TD:bool>(s:&[u8],reference:&[u32;256],rn:usize,w:usize,b:Bits,ends:&mut [u32;256],fuel:usize) -> (r:Result<Option<State>,Error>)
    requires b.valid(s@),0<w<=65536,rn<=256,
    ensures (r.is_err() || r.unwrap().is_some()) ==> r.is_ok()==fr::finish(s@,reference@.subrange(0,rn as int),w,TD,fr::begin(b),fuel as nat).is_some(),
        r.is_ok() && r.unwrap().is_some() ==> r.unwrap().unwrap().model(final(ends)@)==fr::finish(s@,reference@.subrange(0,rn as int),w,TD,fr::begin(b),fuel as nat).unwrap(),
        r.is_ok() && r.unwrap().is_some() ==> r.unwrap().unwrap().valid_for(s@,final(ends)@,w) && r.unwrap().unwrap().a==w && r.unwrap().unwrap().bits.end==b.end && r.unwrap().unwrap().bits.lsb==b.lsb && 0<r.unwrap().unwrap().n<=65538 && final(ends)@[r.unwrap().unwrap().n as int-1]==w,
{
    let mut st=State {bits:b,a:0,bi:1,n:0};let mut left=fuel;
    let ghost refs=reference@.subrange(0,rn as int);let ghost result=fr::finish(s@,refs,w,TD,fr::begin(b),fuel as nat);
    assert(ends@.subrange(0,0) =~= Seq::<u32>::empty());assert(st.model(ends@)==fr::begin(b));
    while st.a<w
        invariant st.valid_for(s@,ends@,w),st.bits.end==b.end,st.bits.lsb==b.lsb,0<w<=65536,rn<=256,left<=fuel,
            refs==reference@.subrange(0,rn as int),
            result==fr::finish(s@,refs,w,TD,fr::begin(b),fuel as nat),result==fr::finish(s@,refs,w,TD,st.model(ends@),left as nat),
        decreases left,
    {
        reveal_with_fuel(fr::finish,1);
        if left==0 {return Err(Error::Invalid);}
        if TD && left>=8 {
            if let Some(next)=crate::fax_vertical::read(s,reference,rn,w,st,ends,left) {
                st=next;left-=8;continue;
            }
        }
        if !TD && left>=4 && st.n<=248 {
            let batch=if st.n%2==1{crate::fax_pair::read4::<true>(s,st.bits,w-st.a)}else{crate::fax_pair::read4::<false>(s,st.bits,w-st.a)};
            if let Some(batch)=batch {
                let q=match batch {
                    crate::fax_pair::Batch::Four(q)=>q,
                    crate::fax_pair::Batch::Two(pair)=>{
                        let next=advance_known(s,reference,rn,w,st,pair.first,pair.middle,ends);
                        assert(result==fr::finish(s@,refs,w,TD,next.model(ends@),(left-1) as nat));
                        proof {reveal_with_fuel(fr::finish,1);}
                        st=advance_known(s,reference,rn,w,next,pair.second,pair.end,ends);
                        left-=2;continue;
                    },
                };
                let a=advance_known(s,reference,rn,w,st,q.a.n,q.a.bits,ends);
                assert(result==fr::finish(s@,refs,w,TD,a.model(ends@),(left-1) as nat));
                proof {reveal_with_fuel(fr::finish,1);}
                let b=advance_known(s,reference,rn,w,a,q.b.n,q.b.bits,ends);
                assert(result==fr::finish(s@,refs,w,TD,b.model(ends@),(left-2) as nat));
                proof {reveal_with_fuel(fr::finish,1);}
                let c=advance_known(s,reference,rn,w,b,q.c.n,q.c.bits,ends);
                assert(result==fr::finish(s@,refs,w,TD,c.model(ends@),(left-3) as nat));
                proof {reveal_with_fuel(fr::finish,1);}
                st=advance_known(s,reference,rn,w,c,q.d.n,q.d.bits,ends);
                left-=4;
                continue;
            }
        }
        if !TD && left>=2 && st.n<=252 {
            if let Some(pair)=crate::fax_pair::read(s,st.bits,st.n%2==1,w-st.a) {
                let next=advance_known(s,reference,rn,w,st,pair.first,pair.middle,ends);
                assert(result==fr::finish(s@,refs,w,TD,next.model(ends@),(left-1) as nat));
                proof {reveal_with_fuel(fr::finish,1);}
                st=advance_known(s,reference,rn,w,next,pair.second,pair.end,ends);
                left-=2;
                continue;
            }
        }
        st=match advance(s,reference,rn,w,TD,st,ends)? {Some(next)=>next,None=>return Ok(None)};left=left-1;
    }
    reveal_with_fuel(fr::finish,1);
    if st.n==0 || ends[st.n-1]<(w as u32) {
        // A pass ending the row has a pending run and at most 65,536 endpoints.
        if st.n==256 {return Ok(None);}
        let ghost before=ends@.subrange(0,st.n as int);
        ends[st.n]=w as u32;st.n=st.n+1;
        assert(ends@.subrange(0,st.n as int) =~= before.push(w as u32));
    }
    Ok(Some(st))
}
}
