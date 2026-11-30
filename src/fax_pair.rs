//! Optional two terminating runs from one bounded input window.
use super::*;
use crate::{fax_bits::{self as fb,Bits},fax_window as fw};
verus! {
#[derive(Clone,Copy)]
pub(super) struct Pair {pub first:usize,pub second:usize,pub middle:Bits,pub end:Bits}
#[inline(always)]
pub(super) fn read(s:&[u8],b:Bits,black:bool,limit:usize) -> (r:Option<Pair>)
    requires b.valid(s@),limit<=65536,
    ensures r.is_some() ==> r.unwrap().first<limit && r.unwrap().second<=limit-r.unwrap().first &&
        fb::run(s@,b,black,limit,0,1026)==Some((r.unwrap().first,r.unwrap().middle)) &&
        fb::run(s@,r.unwrap().middle,!black,(limit-r.unwrap().first) as usize,0,1026)==Some((r.unwrap().second,r.unwrap().end)) &&
        r.unwrap().middle.valid(s@) && r.unwrap().end.valid(s@) && b.pos<r.unwrap().middle.pos<r.unwrap().end.pos &&
        r.unwrap().middle.end==b.end && r.unwrap().end.end==b.end && r.unwrap().middle.lsb==b.lsb && r.unwrap().end.lsb==b.lsb,
{
    if b.lsb!=0 || b.end/8-b.pos/8<8{return None;}
    let origin=b.pos/8;let skip=(b.pos%8) as u32;
    let (a,w)=fw::load(s,origin);
    let look=((w>>((51-skip) as u32))&8191) as u32;
    proof {fw::corresponds(s@,b,origin,a,skip);}
    let (first,middle)=match fb::lookup_buffered(s,b,black,look){Ok(v)=>v,Err(_)=>return None};
    if first>=64 || first>=limit{return None;}
    let offset=skip+(middle.pos-b.pos) as u32;
    assert(offset<=20);
    let look=((w>>((51-offset) as u32))&8191) as u32;
    proof {fw::corresponds(s@,middle,origin,a,offset);}
    let (second,end)=match fb::lookup_buffered(s,middle,!black,look){Ok(v)=>v,Err(_)=>return None};
    if second>=64 || second>limit-first{return None;}
    reveal_with_fuel(fb::run,1);
    Some(Pair{first,second,middle,end})
}
#[derive(Clone,Copy)]
pub(super) struct Run {pub n:usize,pub bits:Bits}
#[derive(Clone,Copy)]
pub(super) struct Quad {pub a:Run,pub b:Run,pub c:Run,pub d:Run}
#[derive(Clone,Copy)]
pub(super) enum Batch {Two(Pair),Four(Quad)}
#[inline(always)]
fn one(s:&[u8],b:Bits,black:bool,limit:usize,origin:usize,a:[u8;8],w:u64) -> (r:Option<Run>)
    requires b.valid(s@),b.lsb==0,limit<=65536,origin as int+8<=s.len(),8*origin as int<=b.pos<=8*origin as int+46,
        8*origin as int+64<=b.end,w==fw::wide(a),forall|j:int|0<=j<8 ==> a@[j]==s@[origin as int+j],
    ensures r.is_some() ==> r.unwrap().n<64 && r.unwrap().n<=limit && fb::run(s@,b,black,limit,0,1026)==Some((r.unwrap().n,r.unwrap().bits)) &&
        r.unwrap().bits.valid(s@) && r.unwrap().bits.end==b.end && r.unwrap().bits.lsb==0 && b.pos<r.unwrap().bits.pos<=b.pos+13,
{
    let offset=(b.pos-8*origin) as u32;
    let prefix=(w>>((56-offset) as u32)) as u8;
    let ghost look=((w>>((51-offset) as u32))&8191) as u32;
    proof {
        fw::corresponds(s@,b,origin,a,offset);
        assert(prefix==((look>>5u32) as u8)) by(bit_vector)
            requires offset<=46,look==((w>>((51-offset) as u32))&8191) as u32,prefix==(w>>((56-offset) as u32)) as u8;
    }
    let entry=crate::fax_short::lookup(black,prefix);
    if entry<4096{return None;}
    let n=(entry%4096) as usize;
    if n>=64 || n>limit{return None;}
    let length=(entry/4096) as usize;
    let bits=Bits{pos:b.pos+length,..b};
    proof {
        let t=if black{crate::fax_tables::black()}else{crate::fax_tables::white()};
        crate::fax_short::matches(s@,b,b,t,b.pos/8,b.pos%8,look,prefix,0,0);
    }
    reveal_with_fuel(fb::run,1);Some(Run{n,bits})
}
#[inline(always)]
pub(super) fn read4<const BLACK:bool>(s:&[u8],b:Bits,limit:usize) -> (r:Option<Batch>)
    requires b.valid(s@),limit<=65536,
    ensures r.is_some() ==> match r.unwrap() {
        Batch::Two(p)=>p.first<limit && p.second<=limit-p.first &&
            fb::run(s@,b,BLACK,limit,0,1026)==Some((p.first,p.middle)) &&
            fb::run(s@,p.middle,!BLACK,(limit-p.first) as usize,0,1026)==Some((p.second,p.end)) &&
            p.middle.valid(s@) && p.end.valid(s@) && b.pos<p.middle.pos<p.end.pos &&
            p.middle.end==b.end && p.end.end==b.end && p.middle.lsb==b.lsb && p.end.lsb==b.lsb,
        Batch::Four(q)=>q.a.n+q.b.n+q.c.n<limit && q.d.n<=limit-q.a.n-q.b.n-q.c.n &&
        fb::run(s@,b,BLACK,limit,0,1026)==Some((q.a.n,q.a.bits)) &&
        fb::run(s@,q.a.bits,!BLACK,(limit-q.a.n) as usize,0,1026)==Some((q.b.n,q.b.bits)) &&
        fb::run(s@,q.b.bits,BLACK,(limit-q.a.n-q.b.n) as usize,0,1026)==Some((q.c.n,q.c.bits)) &&
        fb::run(s@,q.c.bits,!BLACK,(limit-q.a.n-q.b.n-q.c.n) as usize,0,1026)==Some((q.d.n,q.d.bits)) &&
        q.a.bits.valid(s@) && q.b.bits.valid(s@) && q.c.bits.valid(s@) && q.d.bits.valid(s@) &&
        q.a.bits.end==b.end && q.b.bits.end==b.end && q.c.bits.end==b.end && q.d.bits.end==b.end &&
        q.a.bits.lsb==b.lsb && q.b.bits.lsb==b.lsb && q.c.bits.lsb==b.lsb && q.d.bits.lsb==b.lsb &&
        b.pos<q.a.bits.pos<q.b.bits.pos<q.c.bits.pos<q.d.bits.pos
    },
{
    let black=BLACK;
    if b.lsb!=0 || b.end/8-b.pos/8<8{return None;}
    let origin=b.pos/8;let (bytes,w)=fw::load(s,origin);
    let a=match one(s,b,black,limit,origin,bytes,w){Some(r)=>r,None=>return None};
    if a.n>=limit{return None;}
    let z=match one(s,a.bits,!black,limit-a.n,origin,bytes,w){Some(r)=>r,None=>return None};
    let pair=Batch::Two(Pair{first:a.n,second:z.n,middle:a.bits,end:z.bits});
    if z.n>=limit-a.n{return Some(pair);}
    let c=match one(s,z.bits,black,limit-a.n-z.n,origin,bytes,w){Some(r)=>r,None=>return Some(pair)};
    if c.n>=limit-a.n-z.n{return Some(pair);}
    let d=match one(s,c.bits,!black,limit-a.n-z.n-c.n,origin,bytes,w){Some(r)=>r,None=>return Some(pair)};
    Some(Batch::Four(Quad{a,b:z,c,d}))
}

}
