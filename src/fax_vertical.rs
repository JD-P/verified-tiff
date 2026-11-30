//! Eight ordinary vertical-zero modes from a bounded input window.
//! Duplicate/nonmonotone references and every other mode use the scalar path.
use super::*;
use crate::{fax_bits::{self as fb,Bits},fax_row::{self as fr,State}};
verus! {
proof fn one_bit(s:Seq<u8>,b:Bits,look:u32,i:u32)
    requires b.valid(s),b.lsb==0,b.pos as int+13<=b.end,b.pos as int/8+3<=s.len(),i<8,look>>5u32==255,
        look==crate::bit_window::extract(crate::bit_window::word(s[b.pos as int/8],s[b.pos as int/8+1],s[b.pos as int/8+2],true),(b.pos%8) as u32,13,true),
    ensures fb::one(s,Bits{pos:(b.pos+i) as usize,..b})==Some((1usize,Bits{pos:(b.pos+i+1) as usize,..b})),
{
    let q=Bits{pos:(b.pos+i) as usize,..b};
    fb::window_digit(s,b.pos/8,b.pos%8,i as usize,look,q);
    assert((look>>((12-i) as u32))&1u32==1u32) by(bit_vector) requires i<8,look>>5u32==255;
}
#[inline(always)]
fn advance(s:&[u8],reference:&[u32;256],rn:usize,w:usize,st:State,bits:Bits,ends:&mut[u32;256]) -> (r:State)
    requires st.valid_for(s@,old(ends)@,w),st.a<w,st.n<256,1<=st.bi<=rn<=256,
        st.a<reference@[st.bi as int-1]<=w,fb::one(s@,st.bits)==Some((1usize,bits)),
        bits.valid(s@),bits.pos==st.bits.pos+1,bits.end==st.bits.end,bits.lsb==st.bits.lsb,
    ensures r.valid_for(s@,final(ends)@,w),r.a==reference@[st.bi as int-1],r.n==st.n+1,r.bi==st.bi+1,r.bits==bits,
        fr::step(s@,reference@.take(rn as int),w,true,st.model(old(ends)@))==Some(r.model(final(ends)@)),
{
    reveal(fr::step);reveal_with_fuel(fr::mode,1);reveal_with_fuel(fr::seek,1);
    let to=reference[st.bi-1] as usize;
    assert(fr::mode(s@,st.bits,0,0,7)==Some((0i8,bits)));
    assert(fr::seek(reference@.take(rn as int),st.bi,st.a,w,65541)==Some(st.bi));
    let ghost previous=ends@.take(st.n as int);
    ends[st.n]=to as u32;
    assert(ends@.take(st.n as int+1) =~= previous.push(to as u32));
    State{bits,a:to,bi:st.bi+1,n:st.n+1}
}
#[inline(always)]
pub(super) fn read(s:&[u8],reference:&[u32;256],rn:usize,w:usize,start:State,ends:&mut[u32;256],fuel:usize) -> (r:Option<State>)
    requires start.valid_for(s@,old(ends)@,w),start.a<w,rn<=256,fuel>=8,
    ensures r.is_none() ==> final(ends)@==old(ends)@,
        r.is_some() ==> r.unwrap().valid_for(s@,final(ends)@,w) && r.unwrap().bits.pos==start.bits.pos+8 &&
            r.unwrap().bits.end==start.bits.end && r.unwrap().bits.lsb==start.bits.lsb,
        r.is_some() ==> fr::finish(s@,reference@.take(rn as int),w,true,start.model(old(ends)@),fuel as nat)==
            fr::finish(s@,reference@.take(rn as int),w,true,r.unwrap().model(final(ends)@),(fuel-8) as nat),
{
    let b=start.bits;
    if b.lsb!=0 || b.end/8-b.pos/8<3 || start.n>248 || start.bi==0 || start.bi>rn || rn-start.bi<7{return None;}
    let at=b.pos/8;let skip=b.pos%8;
    assert(at as int+3<=s.len() && b.pos as int+13<=b.end);
    let look=crate::bit_window::read(s,at,skip,13,true) as u32;
    proof {crate::bit_window::model(s@,at as int,skip as u32,13,true);}
    if look>>5u32!=255{return None;}
    let values=&reference[start.bi-1..start.bi+7];
    let mut i=0usize;let mut last=start.a;
    while i<8
        invariant i<=8,values.len()==8,last==if i==0{start.a as int}else{values@[i as int-1] as int},last<=w,
            forall|j:int|0<=j<i ==> #[trigger] values@[j]<=w && (if j==0{start.a as int}else{values@[j-1] as int})<values@[j],
        decreases 8-i,
    {
        let next=values[i] as usize;
        if next<=last || next>w{return None;}
        last=next;i+=1;
    }
    let ghost refs=reference@.take(rn as int);
    let ghost goal=fr::finish(s@,refs,w,true,start.model(ends@),fuel as nat);
    let mut st=start;let mut j=0usize;
    while j<8
        invariant j<=8,fuel>=8,start.n<=248,1<=start.bi,start.bi as int+7<=rn<=256,
            st.valid_for(s@,ends@,w),st.n==start.n+j,st.bi==start.bi+j,
            st.bits==(Bits{pos:(b.pos+j) as usize,..b}),b==start.bits,b.valid(s@),b.lsb==0,
            b.pos as int+13<=b.end,at==b.pos/8,skip==b.pos%8,at as int+3<=s.len(),
            look>>5u32==255,look==crate::bit_window::extract(crate::bit_window::word(s@[at as int],s@[at as int+1],s@[at as int+2],true),skip as u32,13,true),
            values@==reference@.subrange(start.bi as int-1,start.bi as int+7),values.len()==8,
            st.a==if j==0{start.a as int}else{values@[j as int-1] as int},
            forall|k:int|0<=k<8 ==> #[trigger] values@[k]<=w && (if k==0{start.a as int}else{values@[k-1] as int})<values@[k],
            refs==reference@.take(rn as int),
            goal==fr::finish(s@,refs,w,true,start.model(old(ends)@),fuel as nat),
            goal==fr::finish(s@,refs,w,true,st.model(ends@),(fuel-j) as nat),
        decreases 8-j,
    {
        assert(reference@[st.bi as int-1]==values@[j as int]);
        assert(values@[j as int]<=w && (if j==0{start.a as int}else{values@[j as int-1] as int})<values@[j as int]);
        assert(st.a<reference@[st.bi as int-1]<=w);
        assert(st.a<w);
        proof {one_bit(s@,b,look,j as u32);reveal_with_fuel(fr::finish,1);}
        let bits=Bits{pos:st.bits.pos+1,..st.bits};
        st=advance(s,reference,rn,w,st,bits,ends);j+=1;
    }
    Some(st)
}
}
