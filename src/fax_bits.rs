// CCITT codes use MSB first logical bits; TIFF FillOrder may reverse each byte.
use super::*;
use crate::deflate_bits as db;
verus! {
#[derive(Clone,Copy)]
pub(super) struct Bits {pub pos:usize,pub end:usize,pub lsb:usize}
impl Bits {
    pub(super) open spec fn valid(self,s:Seq<u8>) -> bool {self.pos<=self.end && self.end<=8*s.len()}
}
#[verifier::opaque]
pub(super) open spec fn one(s:Seq<u8>,b:Bits) -> Option<(usize,Bits)> {
    if b.pos>=b.end {None} else {
        let n=if b.lsb!=0 {b.pos as int%8} else {7-b.pos as int%8};
        Some(((s[b.pos as int/8] as int/db::pow(n)%2) as usize,Bits {pos:(b.pos+1) as usize,..b}))
    }
}
#[inline(always)]
pub(super) fn bit(s:&[u8],b:Bits) -> (r:Result<(usize,Bits),Error>)
    requires b.valid(s@),
    ensures r.is_ok()==one(s@,b).is_some(),r.is_ok() ==> r.unwrap()==one(s@,b).unwrap(),
        r.is_ok() ==> r.unwrap().0<=1 && r.unwrap().1.valid(s@) && r.unwrap().1.end==b.end && r.unwrap().1.lsb==b.lsb && r.unwrap().1.pos==b.pos+1,
{
    reveal(one);
    if b.pos==b.end {return Err(Error::Truncated);}
    assert(b.pos/8<s.len()) by(nonlinear_arith) requires b.pos<b.end,b.end<=8*s.len();
    let n=if b.lsb!=0 {b.pos%8} else {7-b.pos%8};let d=crate::jpeg_bits::power(n);
    Ok((((s[b.pos/8] as usize)/d)%2,Bits {pos:b.pos+1,..b}))
}
#[verifier::opaque]
pub(super) open spec fn symbol(s:Seq<u8>,b:Bits,t:Seq<u16>,node:usize,fuel:nat) -> Option<(usize,Bits)> decreases fuel {
    if fuel==0 || 2*node+1>=t.len() {None} else {
        let a=one(s,b);if a.is_none() {None} else {
            let (v,q)=a.unwrap();let next=t[2*node+v] as usize;
            if next>=512 {Some(((next-512) as usize,q))}
            else if next==0 {None} else {symbol(s,q,t,next,(fuel-1) as nat)}
        }
    }
}
#[inline(always)]
pub(super) fn code(s:&[u8],b:Bits,black:bool) -> (r:Result<(usize,Bits),Error>)
    requires b.valid(s@),
    ensures r.is_ok()==symbol(s@,b,if black {crate::fax_tables::black()} else {crate::fax_tables::white()},0,13).is_some(),
        r.is_ok() ==> r.unwrap()==symbol(s@,b,if black {crate::fax_tables::black()} else {crate::fax_tables::white()},0,13).unwrap(),
        r.is_ok() ==> r.unwrap().1.valid(s@) && r.unwrap().1.end==b.end && r.unwrap().1.lsb==b.lsb && b.pos<r.unwrap().1.pos<=b.pos+13 && r.unwrap().0<=65023,
{
    if b.lsb==0 && b.end/8-b.pos/8>=3 {return code_window(s,b,black);}
    let t=crate::fax_tables::table(black);let mut q=b;let mut node=0usize;let mut left=13usize;
    let ghost result=symbol(s@,b,t@,0,13);
    while left>0
        invariant q.valid(s@),q.end==b.end,q.lsb==b.lsb,b.pos<=q.pos<=b.pos+13-left,left<=13,node<=511,
            result==symbol(s@,q,t@,node,left as nat),result==symbol(s@,b,t@,0,13),
            t@==if black {crate::fax_tables::black()} else {crate::fax_tables::white()},
        decreases left,
    {
        reveal_with_fuel(symbol,1);
        if 2*node+1>=t.len() {return Err(Error::Invalid);}
        let (v,p)=bit(s,q)?;let next=t[2*node+v] as usize;
        if next>=512 {return Ok((next-512,p));}
        if next==0 {return Err(Error::Invalid);}
        q=p;node=next;left=left-1;
    }
    reveal_with_fuel(symbol,1);Err(Error::Invalid)
}
pub(super) proof fn window_digit(s:Seq<u8>,at:usize,skip:usize,k:usize,look:u32,b:Bits)
    requires at as int+3<=s.len(),skip<8,k<13,b.valid(s),b.pos as int==8*at+skip+k,b.pos<b.end,b.lsb==0,
        look==crate::bit_window::extract(crate::bit_window::word(s[at as int],s[at as int+1],s[at as int+2],true),skip as u32,13,true),
    ensures one(s,b)==Some(((((look>>((12-k) as u32))&1u32) as usize),Bits{pos:(b.pos+1) as usize,..b})),
{
    let j=(skip+k) as u32;
    let w=crate::bit_window::word(s[at as int],s[at as int+1],s[at as int+2],true);
    crate::bit_window::byte_bit(s[at as int],s[at as int+1],s[at as int+2],j,true);
    assert(((look>>((12-k) as u32))&1u32)==((w>>((23-j) as u32))&1u32)) by(bit_vector)
        requires skip<8,k<13,j==(skip+k) as u32,look==crate::bit_window::extract(w,skip as u32,13,true);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(b.pos as int,8,at as int+j/8,(j%8) as int);
    reveal(one);
    assert(s[b.pos as int/8]==if j<8{s[at as int]}else if j<16{s[at as int+1]}else{s[at as int+2]});
    assert(db::pow(7-b.pos as int%8)==power2(7-b.pos as int%8));
}

#[inline(always)]
fn code_window(s:&[u8],b:Bits,black:bool) -> (r:Result<(usize,Bits),Error>)
    requires b.valid(s@),b.lsb==0,b.end/8-b.pos/8>=3,
    ensures r.is_ok()==symbol(s@,b,if black {crate::fax_tables::black()} else {crate::fax_tables::white()},0,13).is_some(),
        r.is_ok() ==> r.unwrap()==symbol(s@,b,if black {crate::fax_tables::black()} else {crate::fax_tables::white()},0,13).unwrap(),
        r.is_ok() ==> r.unwrap().1.valid(s@) && r.unwrap().1.end==b.end && r.unwrap().1.lsb==b.lsb && b.pos<r.unwrap().1.pos<=b.pos+13 && r.unwrap().0<=65023,
{
    let at=b.pos/8;let skip=b.pos%8;
    assert(at as int+3<=s.len());
    assert(b.pos as int+13<=b.end);
    let a=s[at];let bb=s[at+1];let c=s[at+2];
    let w=((a as u32)<<16)|((bb as u32)<<8)|c as u32;
    let look=(w>>((11-skip) as u32))&8191;
    assert(look==crate::bit_window::extract(crate::bit_window::word(a,bb,c,true),skip as u32,13,true)) by(bit_vector)
        requires skip<8,w==crate::bit_window::word(a,bb,c,true),look==(w>>((11-skip) as u32))&8191;
    lookup_buffered(s,b,black,look)
}
#[inline(always)]
pub(super) fn lookup_buffered(s:&[u8],b:Bits,black:bool,look:u32) -> (r:Result<(usize,Bits),Error>)
    requires b.valid(s@),b.lsb==0,b.pos as int+13<=b.end,b.pos as int/8+3<=s.len(),
        look==crate::bit_window::extract(crate::bit_window::word(s@[b.pos as int/8],s@[b.pos as int/8+1],s@[b.pos as int/8+2],true),(b.pos%8) as u32,13,true),
    ensures r.is_ok()==symbol(s@,b,if black {crate::fax_tables::black()} else {crate::fax_tables::white()},0,13).is_some(),
        r.is_ok() ==> r.unwrap()==symbol(s@,b,if black {crate::fax_tables::black()} else {crate::fax_tables::white()},0,13).unwrap(),
        r.is_ok() ==> r.unwrap().1.valid(s@) && r.unwrap().1.end==b.end && r.unwrap().1.lsb==b.lsb && b.pos<r.unwrap().1.pos<=b.pos+13 && r.unwrap().0<=65023,
{
    let at=b.pos/8;let skip=b.pos%8;
    let t=crate::fax_tables::table(black);
    let prefix=(look>>5u32) as u8;
    let entry=crate::fax_short::lookup(black,prefix);
    if entry>=4096 {
        let n=(entry/4096) as usize;let value=(entry%4096) as usize;
        proof {crate::fax_short::matches(s@,b,b,t@,at,skip,look,prefix,0,0);}
        return Ok((value,Bits{pos:b.pos+n,..b}));
    }
    let mut q=b;let mut node=0usize;let mut left=13usize;
    let ghost result=symbol(s@,b,t@,0,13);
    if entry>0 {
        proof {crate::fax_short::resumed(s@,b,b,t@,at,skip,look,prefix,0,0);}
        q=Bits{pos:b.pos+8,..b};node=(entry-1) as usize;left=5;
        let suffix=(look&31u32) as u8;
        assert(suffix<32) by(bit_vector) requires suffix==(look&31u32) as u8;
        let extra=crate::fax_tail::lookup(black,node,suffix);
        if extra!=0 {
            proof {crate::fax_tail::matches(s@,b,q,t@,at,skip,look,suffix,0,node);}
            return Ok(((extra%4096) as usize,Bits{pos:b.pos+8+(extra/4096) as usize,..b}));
        }
    }
    while left>0
        invariant q.valid(s@),q.end==b.end,q.lsb==0,b.lsb==0,b.pos<=q.pos<=b.pos+13-left,left<=13,node<=511,
            q.pos as int==b.pos as int+13-left,b.pos as int==8*at+skip,b.pos as int+13<=b.end,at as int+3<=s.len(),skip<8,
            look==crate::bit_window::extract(crate::bit_window::word(s@[at as int],s@[at as int+1],s@[at as int+2],true),skip as u32,13,true),
            result==symbol(s@,q,t@,node,left as nat),result==symbol(s@,b,t@,0,13),
            t@==if black {crate::fax_tables::black()} else {crate::fax_tables::white()},
        decreases left,
    {
        reveal_with_fuel(symbol,1);
        if 2*node+1>=t.len(){return Err(Error::Invalid);}
        let k=13-left;let v=((look>>((12-k) as u32))&1u32) as usize;
        assert(v<=1) by(bit_vector) requires v==((look>>((12-k) as u32))&1u32) as usize,k<13;
        proof {window_digit(s@,at,skip,k,look,q);}
        let p=Bits{pos:q.pos+1,..q};let next=t[2*node+v] as usize;
        if next>=512{return Ok((next-512,p));}
        if next==0{return Err(Error::Invalid);}
        q=p;node=next;left-=1;
    }
    reveal_with_fuel(symbol,1);Err(Error::Invalid)
}
pub(super) open spec fn code_model(s:Seq<u8>,b:Bits,black:bool) -> Option<(usize,Bits)> {
    symbol(s,b,if black {crate::fax_tables::black()} else {crate::fax_tables::white()},0,13)
}
#[verifier::opaque]
pub(super) open spec fn run(s:Seq<u8>,b:Bits,black:bool,limit:usize,total:usize,fuel:nat) -> Option<(usize,Bits)> decreases fuel {
    if fuel==0 {None} else {
        let a=code_model(s,b,black);if a.is_none() {None} else {let (n,q)=a.unwrap();
            if total+n>limit {None} else if n<64 {Some(((total+n) as usize,q))}
            else {run(s,q,black,limit,(total+n) as usize,(fuel-1) as nat)}
        }
    }
}
#[inline(always)]
pub(super) fn length(s:&[u8],b:Bits,black:bool,limit:usize) -> (r:Result<(usize,Bits),Error>)
    requires b.valid(s@),limit<=65536,
    ensures r.is_ok()==run(s@,b,black,limit,0,1026).is_some(),
        r.is_ok() ==> r.unwrap()==run(s@,b,black,limit,0,1026).unwrap(),
        r.is_ok() ==> r.unwrap().0<=limit && r.unwrap().1.valid(s@) && r.unwrap().1.end==b.end && r.unwrap().1.lsb==b.lsb && b.pos<r.unwrap().1.pos,
{
    let mut q=b;let mut total=0usize;let mut left=1026usize;
    let ghost result=run(s@,b,black,limit,0,1026);
    while left>0
        invariant q.valid(s@),q.end==b.end,q.lsb==b.lsb,b.pos<=q.pos,total<=limit,limit<=65536,left<=1026,
            result==run(s@,q,black,limit,total,left as nat),result==run(s@,b,black,limit,0,1026),
        decreases left,
    {
        reveal_with_fuel(run,1);
        let (n,p)=code(s,q,black)?;
        if n>limit-total {return Err(Error::Invalid);}
        if n<64 {return Ok((total+n,p));}
        total=total+n;q=p;left=left-1;
    }
    reveal_with_fuel(run,1);Err(Error::Invalid)
}
}
