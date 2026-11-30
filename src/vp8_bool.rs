//! VP8 binary arithmetic decoder. Range normalization is delayed until the
//! next symbol, so the final decision does not request unused padding bits.
use super::*;
use crate::vp8_window as window;
verus! {
#[derive(Clone,Copy)]
pub(super) struct Reader {pub pos:usize,pub end:usize,pub range:u32,pub value:u32,pub ready:bool,pub base:Ghost<usize>,pub skip:u32,pub window:u64}
impl Reader {
    pub(super) open spec fn valid(self,s:Seq<u8>) -> bool {
        self.end<=s.len() && self.end<=usize::MAX/8 && self.pos<=self.end*8 &&
        1<=self.range<=255 && self.value<self.range &&
        (!self.ready ==> self.range==255 && self.value==0 && self.pos%8==0) &&
        (self.ready ==> self.base@<=self.end && self.skip<56 && self.pos==8*self.base@+self.skip && self.window==window::word(s,self.base@ as int,self.end as int))
    }
}
pub(super) fn start(at:usize,end:usize) -> (r:Reader)
    requires at<=end<=usize::MAX/8,
    ensures r==(Reader {pos:(at*8) as usize,end,range:255,value:0,ready:false,base:Ghost(0usize),skip:0,window:0}),
{Reader {pos:at*8,end,range:255,value:0,ready:false,base:Ghost(0usize),skip:0,window:0}}
pub(super) open spec fn load(s:Seq<u8>,r:Reader) -> Option<Reader> {
    if r.ready{Some(r)}else if r.pos/8>=r.end || s[(r.pos as int)/8]>=255{None}else{
        Some(Reader {pos:(r.pos+8) as usize,value:s[(r.pos as int)/8] as u32,ready:true,base:Ghost((r.pos/8+1) as usize),skip:0,
            window:window::word(s,r.pos/8+1,r.end as int),..r})
    }
}
pub(super) open spec fn next(s:Seq<u8>,r:Reader) -> Option<Reader> {
    if r.pos>=r.end*8{None}else{
        Some(Reader {pos:(r.pos+1) as usize,range:(r.range*2) as u32,
            value:(r.value*2+(s[(r.pos as int)/8] as int/power2(7-r.pos%8))%2) as u32,
            base:Ghost(if r.skip+1>=56 {(r.base@+7) as usize} else {r.base@}),
            skip:if r.skip+1>=56{0u32}else{(r.skip+1) as u32},
            window:if r.pos+1>=8*r.base@+56 {window::word(s,r.base@+7,r.end as int)} else {r.window},..r})
    }
}
#[verifier::opaque]
pub(super) open spec fn normalize(s:Seq<u8>,r:Reader,fuel:nat) -> Option<Reader> decreases fuel {
    if r.range>=128{Some(r)}else if fuel==0{None}else{
        let n=next(s,r);if n.is_none(){None}else{normalize(s,n.unwrap(),(fuel-1) as nat)}
    }
}
pub(super) open spec fn decision(r:Reader,p:u8) -> (bool,Reader) {
    let split=1+((r.range-1)*p)/256;
    if r.value>=split {(true,Reader {value:(r.value-split) as u32,range:(r.range-split) as u32,..r})}
    else{(false,Reader {range:split as u32,..r})}
}
pub(super) open spec fn symbol(s:Seq<u8>,r:Reader,p:u8) -> Option<(bool,Reader)> {
    let l=load(s,r);if l.is_none(){None}else{
        let n=normalize(s,l.unwrap(),7);if n.is_none(){None}else{Some(decision(n.unwrap(),p))}
    }
}
// The cache is auxiliary. The acceptance and bit decisions above are still
// defined one input bit at a time, including the unpadded partition ending.
spec fn advanced(s:Seq<u8>, r:Reader, look:u32, k:u32) -> Reader {
    let crossed=r.pos+k>=8*r.base@+56;
    Reader {pos:(r.pos+k) as usize,range:r.range<<k,
        value:((r.value<<7)|look)>>((7-k) as u32),
        base:Ghost(if crossed {(r.base@+7) as usize} else {r.base@}),
        skip:if crossed{(r.skip+k-56) as u32}else{(r.skip+k) as u32},
        window:if crossed {window::word(s,r.base@+7,r.end as int)} else {r.window},..r}
}

proof fn bulk_normalizes(s:Seq<u8>,r:Reader,look:u32,n:u32,k:u32)
    requires r.valid(s),r.ready,look==((r.window>>((57-(r.pos-8*r.base@)) as u32)) as u32)&127,
        k<=n<=7,128<=r.range<<n<=255,r.pos+k<=8*r.end,
    ensures normalize(s,advanced(s,r,look,k),(7-k) as nat)==
        if r.pos+n<=8*r.end {Some(advanced(s,r,look,n))} else {None},
    decreases n-k,
{
    let t=advanced(s,r,look,k);
    let range=r.range; let value=r.value; let current=t.value; let word=r.window;
    assert(r.range<=255);
    reveal_with_fuel(normalize,1);
    if k<n {
        assert(range<<k<128 && (range<<k)*2==range<<(k+1)) by(bit_vector)
            requires 0<range<=255,k<n<=7,128<=range<<n<=255;
        if t.pos<8*r.end {
            let skip=(r.pos-8*r.base@) as u32;
            window::digit(s,r.base@,r.end,skip,k);
            assert(look<128) by(bit_vector) requires look==((word>>((57-skip) as u32)) as u32)&127;
            assert(current*2+((look>>((6-k) as u32))&1)
                ==((value<<7)|look)>>((7-(k+1)) as u32)) by(bit_vector)
                requires value<255,look<128,k<7,current==((value<<7)|look)>>((7-k) as u32);
            assert(next(s,t)==Some(advanced(s,r,look,(k+1) as u32)));
            bulk_normalizes(s,r,look,n,(k+1) as u32);
        }
    }
}

#[inline(always)]
fn shift_for(range:u32) -> (n:u32)
    requires 1<=range<=255,
    ensures n<=7,128<=range<<n<=255,
{
    let z=range.leading_zeros();
    proof {vstd::std_specs::bits::axiom_u32_leading_zeros(range);}
    assert(24<=z<=31 && 128<=range<<((z-24) as u32)<=255) by(bit_vector)
        requires range>0,range<=255,z<32,(range>>((31-z) as u32))&1!=0,range>>((32-z) as u32)==0;
    z-24
}

#[cold]
#[inline(never)]
fn truncated() -> (r:Error) ensures r==Error::Truncated,
{Error::Truncated}
#[inline(always)]
pub(super) fn bit_mut(s:&[u8],state:&mut Reader,p:u8) -> (res:Result<bool,Error>)
    requires old(state).valid(s@),
    ensures res.is_ok()==symbol(s@,*old(state),p).is_some(),
        res.is_ok() ==> (res.unwrap(),*final(state))==symbol(s@,*old(state),p).unwrap() && final(state).valid(s@) && final(state).ready,
{
    let ghost r=*state;let t=state;
    if !t.ready {
        if t.pos/8>=t.end || s[t.pos/8]>=255{return Err(truncated());}
        let at=t.pos/8;
        proof {quotient_remainder(t.pos as int,8);}
        t.value=s[at] as u32;
        t.pos+=8;
        t.ready=true;
        t.base=Ghost((at+1) as usize);t.skip=0;
        t.window=window::refill(s,at+1,t.end);
    }
    assert(Some(*t)==load(s@,r) && t.valid(s@));
    if t.range<128 {
        let ghost loaded=*t;
        let shift=shift_for(t.range);
        let skip=t.skip;
        let look=((t.window>>(57-skip)) as u32)&127;
        let ghost value=t.value; let ghost word=t.window;
        assert(look<128 && ((value<<7)|look)>>7==value) by(bit_vector)
            requires value<255,look==((word>>((57-skip) as u32)) as u32)&127;
        proof {bulk_normalizes(s@,*t,look,shift,0);}
        assert(advanced(s@,*t,look,0)==*t) by {let v=t.range;assert(v<<0==v) by(bit_vector);}
        let next_pos=t.pos+shift as usize;
        if next_pos>t.end*8 {return Err(truncated());}
        if skip+shift>=56 {
            proof {quotient_remainder(t.pos as int-skip as int,8);}
            let at=(t.pos-skip as usize)/8+7;
            assert(at==t.base@+7);
            t.base=Ghost(at);
            t.window=window::refill(s,at,t.end);
            t.skip=skip+shift-56;
        }else{
            t.skip=skip+shift;
        }
        t.pos=next_pos;
        t.range=t.range<<shift;
        t.value=((t.value<<7)|look)>>(7-shift);
        assert(*t==advanced(s@,loaded,look,shift));
        let ghost range=loaded.range;
        assert((((value<<7)|look)>>((7-shift) as u32)) < (range<<shift)) by(bit_vector)
            requires value<range<=255,look<128,shift<=7;
    } else {
        proof {reveal_with_fuel(normalize,1);}
    }
    assert((t.range-1)*p<=64770) by(nonlinear_arith) requires 1<=t.range<=255,p<=255;
    let split=1+((t.range-1)*p as u32)/256;
    assert(1<=split<t.range) by(nonlinear_arith) requires 128<=t.range<=255,p<=255,split==1+((t.range-1)*p)/256;
    let take=t.value>=split;
    let ghost before=*t;
    if take {t.value=t.value-split;t.range=t.range-split;}else{t.range=split;}
    assert((take,*t)==decision(before,p));
    Ok(take)
}
#[inline(always)]
pub(super) fn bit(s:&[u8],r:Reader,p:u8) -> (res:Result<(bool,Reader),Error>)
    requires r.valid(s@),
    ensures res.is_ok()==symbol(s@,r,p).is_some(),
        res.is_ok() ==> res.unwrap()==symbol(s@,r,p).unwrap() && res.unwrap().1.valid(s@) && res.unwrap().1.ready,
{let mut t=r;let value=bit_mut(s,&mut t,p)?;Ok((value,t))}
#[verifier::opaque]
pub(super) open spec fn bits(s:Seq<u8>,r:Reader,n:nat,v:u32) -> Option<(u32,Reader)> decreases n {
    if n==0{Some((v,r))}else{
        let b=symbol(s,r,128);if b.is_none(){None}else{
            bits(s,b.unwrap().1,(n-1) as nat,(v*2+if b.unwrap().0{1int}else{0int}) as u32)
        }
    }
}
#[inline(always)]
pub(super) fn read(s:&[u8],r:Reader,n:usize) -> (res:Result<(u32,Reader),Error>)
    requires r.valid(s@),n<=8,
    ensures res.is_ok()==bits(s@,r,n as nat,0).is_some(),
        res.is_ok() ==> res.unwrap()==bits(s@,r,n as nat,0).unwrap() && res.unwrap().1.valid(s@) && res.unwrap().0<crate::zstd_bits::pow(n as int),
{
    let mut t=r;let mut v=0u32;let mut i=0usize;
    loop
        invariant t.valid(s@),i<=n<=8,v<crate::zstd_bits::pow(i as int),
            bits(s@,r,n as nat,0)==bits(s@,t,(n-i) as nat,v),
        decreases n-i,
    {
        reveal_with_fuel(bits,1);if i==n{return Ok((v,t));}
        let b=bit_mut(s,&mut t,128)?;
        proof {crate::zstd_bits::power_step(i as int);}
        v=v*2+if b{1}else{0};i=i+1;
    }
}
}
