// JPEG Annex F entropy bits: MSB first, FF/00 byte stuffing, bounded input.
use super::*;
use crate::deflate_bits as db;
verus! {
#[inline(always)]
pub(super) fn power(n:usize) -> (r:usize) requires n<=16, ensures r==db::pow(n as int),r==(1usize<<n),1<=r<=65536,n<=8 ==> r<=256, {
    proof {crate::bit_window::powers(n as u32);}
    assert((1usize<<n)==(1u32<<(n as u32)) as usize) by(bit_vector) requires n<=16;
    1usize<<n
}

#[derive(Clone,Copy)]
pub(super) struct Bits {pub at:usize,pub end:usize,pub byte:u8,pub left:usize}
impl Bits {
    pub(super) open spec fn valid(self,s:Seq<u8>) -> bool {self.at<=self.end<=s.len() && self.left<=8}
}
#[verifier::opaque]
pub(super) open spec fn one(s:Seq<u8>,b:Bits) -> Option<(usize,Bits)> {
    if b.left>0 {Some(((b.byte as int/db::pow(b.left as int-1)%2) as usize,Bits {left:(b.left-1) as usize,..b}))}
    else if b.at>=b.end {None}
    else if s[b.at as int]==255 {
        if b.at as int+1>=b.end || s[b.at as int+1]!=0 {None}
        else {Some((1usize,Bits {at:(b.at+2) as usize,byte:255,left:7,..b}))}
    } else {Some(((s[b.at as int]/128) as usize,Bits {at:(b.at+1) as usize,byte:s[b.at as int],left:7,..b}))}
}
#[inline(always)]
pub(super) fn bit(s:&[u8],b:Bits) -> (r:Result<(usize,Bits),Error>)
    requires b.valid(s@),
    ensures r.is_ok()==one(s@,b).is_some(),r.is_ok() ==> r.unwrap()==one(s@,b).unwrap(),
        r.is_ok() ==> r.unwrap().0<=1 && r.unwrap().1.valid(s@),
{
    reveal(one);
    if b.left>0 {
        let shift=b.left-1;let byte=b.byte as usize;
        proof {shift_power(byte,shift);}
        let v=(byte>>shift)&1;
        assert(v==(byte>>shift)%2) by(bit_vector) requires v==(byte>>shift)&1;
        Ok((v,Bits {left:b.left-1,..b}))
    } else {
        if b.at==b.end {return Err(Error::Truncated);}
        let v=s[b.at];
        if v==255 {
            if b.end-b.at<2 || s[b.at+1]!=0 {return Err(Error::Invalid);}
            Ok((1,Bits {at:b.at+2,byte:255,left:7,..b}))
        } else {Ok(((v/128) as usize,Bits {at:b.at+1,byte:v,left:7,..b}))}
    }
}
#[verifier::opaque]
pub(super) open spec fn field(s:Seq<u8>,b:Bits,n:nat) -> Option<(usize,Bits)> decreases n {
    if n==0 {Some((0usize,b))} else {
        let a=field(s,b,(n-1) as nat);
        if a.is_none() {None} else {let (v,q)=a.unwrap();let c=one(s,q);
            if c.is_none() {None} else {Some(((2*v+c.unwrap().0) as usize,c.unwrap().1))}}
    }
}
pub(super) proof fn properties(s:Seq<u8>,b:Bits,n:nat)
    requires b.valid(s),n<=16,
    ensures field(s,b,n).is_some() ==> field(s,b,n).unwrap().1.valid(s) && field(s,b,n).unwrap().0<db::pow(n as int),
    decreases n,
{
    reveal_with_fuel(field,1);reveal(one);
    if n>0 {properties(s,b,(n-1) as nat);db::pow_bound(n as int-1);}
}
pub(super) proof fn join(s:Seq<u8>,b:Bits,i:nat,n:nat)
    requires b.valid(s),i+n<=16,field(s,b,i).is_some(),
    ensures field(s,b,i+n)==match field(s,field(s,b,i).unwrap().1,n) {
        None=>None,
        Some((w,r))=>Some(((field(s,b,i).unwrap().0 as int*db::pow(n as int)+w) as usize,r)),
    },
    decreases n,
{
    reveal_with_fuel(field,1);
    properties(s,b,i);let q=field(s,b,i).unwrap().1;
    let a=field(s,b,i).unwrap().0 as int;
    if n>0 {
        join(s,b,i,(n-1) as nat);properties(s,q,(n-1) as nat);properties(s,b,(i+n-1) as nat);
        db::pow_bound(n as int-1);
        if field(s,q,(n-1) as nat).is_some() {
            let (w,t)=field(s,q,(n-1) as nat).unwrap();let p=db::pow(n as int-1);
            assert(0<=a*p+w<32768) by(nonlinear_arith)
                requires 0<=a<db::pow(i as int),0<=w<p,p==db::pow(n as int-1),i+n<=16,0<=i,0<n<=16;
            assert(field(s,b,(i+n-1) as nat)==Some(((a*p+w) as usize,t)));
            reveal(one);
            if one(s,t).is_some() {
                let (c,r)=one(s,t).unwrap();assert(c<=1);
                assert(field(s,b,i+n)==Some(((2*(a*p+w)+c) as usize,r)));
                assert(field(s,q,n)==Some(((2*w+c) as usize,r)));
                assert(2*(a*p+w)+c==a*(2*p)+(2*w+c)) by(nonlinear_arith);
            }
        }
    }
}
pub(super) proof fn shift_power(value:usize,shift:usize)
    requires shift<=16,
    ensures (value>>shift) as int==value as int/db::pow(shift as int),
{
    crate::bit_window::powers(shift as u32);
    assert((1usize<<shift)==(1u32<<(shift as u32)) as usize) by(bit_vector) requires shift<=16;
    assert((value>>shift)==value/(1usize<<shift)) by(bit_vector) requires shift<=16;
}
pub(super) proof fn buffered(s:Seq<u8>,b:Bits,n:u32)
    requires b.valid(s),n<=b.left,
    ensures field(s,b,n as nat)==Some((((b.byte as u32>>((b.left-n) as u32))&(((1u32<<n)-1) as u32)) as usize,
        Bits {left:(b.left-n) as usize,..b})),
    decreases n,
{
    reveal_with_fuel(field,1);reveal(one);
    crate::bit_window::powers(n);
    let byte=b.byte as u32;let left=b.left as u32;
    if n==0 {
        assert(((byte>>left)&(((1u32<<n)-1) as u32))==0) by(bit_vector) requires n==0,left<=8;
    } else {
        buffered(s,b,(n-1) as u32);crate::bit_window::powers((left-n) as u32);
        assert(((byte>>((left-n) as u32))&(((1u32<<n)-1) as u32)) as u32
            ==2*((byte>>((left-n+1) as u32))&(((1u32<<((n-1) as u32))-1) as u32))
                +(byte/(1u32<<((left-n) as u32)))%2) by(bit_vector)
            requires byte<=255,0<n<=left<=8;
        assert(((byte>>((left-n+1) as u32))&(((1u32<<((n-1) as u32))-1) as u32))<=255) by(bit_vector)
            requires byte<=255,0<n<=left<=8;
    }
}
#[inline(always)]
pub(super) fn read(s:&[u8],b:Bits,n:usize) -> (r:Result<(usize,Bits),Error>)
    requires b.valid(s@),n<=16,
    ensures r.is_ok()==field(s@,b,n as nat).is_some(),
        r.is_ok() ==> r.unwrap()==field(s@,b,n as nat).unwrap(),
        r.is_ok() ==> r.unwrap().1.valid(s@) && r.unwrap().0<db::pow(n as int),
{
    let mut q=b;let mut v=0usize;let mut i=0usize;
    reveal_with_fuel(field,1);
    while i<n
        invariant i<=n,n<=16,b.valid(s@),q.valid(s@),v<db::pow(i as int),
            field(s@,b,i as nat)==Some((v,q)),
        decreases n-i,
    {
        if q.left>0 {
            let take=if q.left<n-i {q.left} else {n-i};
            let shift=q.left-take;
            let factor=power(take);
            let c=((q.byte as usize)>>shift)&(factor-1);
            let qb=q.byte;let qleft=q.left;
            proof {
                buffered(s@,q,take as u32);properties(s@,q,take as nat);
                crate::bit_window::powers(take as u32);
                assert(c as u32==((qb as u32>>((qleft-take) as u32))&(((1u32<<(take as u32))-1) as u32))) by(bit_vector)
                    requires qleft<=8,0<take<=qleft,shift==qleft-take,factor==(1u32<<(take as u32)) as usize,
                        c==((qb as usize)>>shift)&((factor-1) as usize);
                assert(c<factor) by(bit_vector)
                    requires factor>=1,factor<=256,c==((qb as usize)>>shift)&((factor-1) as usize),
                        factor==(1u32<<(take as u32)) as usize,take<=8;
                join(s@,b,i as nat,take as nat);
                properties(s@,b,(i+take) as nat);
            }
            let next=Bits {left:q.left-take,..q};
            assert(v as int*factor+c<65536) by(nonlinear_arith)
                requires v<db::pow(i as int),c<factor,factor as int==db::pow(take as int),i+take<=16,0<=i,0<take<=8;
            v=v*factor+c;q=next;i=i+take;
            continue;
        }
        let a=bit(s,q);
        if a.is_err() {
            proof {field_failure(s@,b,i as nat,n as nat);}
            return Err(Error::Invalid);
        }
        let (c,p)=a.unwrap();
        proof {crate::deflate_bits::pow_bound(i as int);}
        v=v*2+c;q=p;i=i+1;
        reveal_with_fuel(field,1);
    }
    Ok((v,q))
}
proof fn field_failure(s:Seq<u8>,b:Bits,i:nat,n:nat)
    requires i<n,field(s,b,i).is_some(),one(s,field(s,b,i).unwrap().1).is_none(),
    ensures field(s,b,n).is_none(),decreases n-i,
{
    reveal_with_fuel(field,1);
    if n>i+1 {field_failure(s,b,i,(n-1) as nat);}
}
proof fn fresh(s:Seq<u8>,b:Bits,v:u8,advance:usize,n:u32)
    requires b.valid(s),b.left==0,b.at<b.end,0<n<=8,
        v==s[b.at as int],advance==if v==255{2usize}else{1usize},
        v==255 ==> b.at as int+1<b.end && s[b.at as int+1]==0,
    ensures field(s,b,n as nat)==Some(((v as u32>>((8-n) as u32)) as usize,Bits{at:(b.at+advance) as usize,byte:v,left:(8-n) as usize,..b})),
    decreases n,
{
    reveal_with_fuel(field,1);reveal(one);
    if n==1{
        shift_power(v as usize,7);
        assert((v as u32>>7) as usize==(v as usize>>7)) by(bit_vector);
    }else{
        fresh(s,b,v,advance,(n-1) as u32);crate::bit_window::powers((8-n) as u32);
        assert((v as u32>>((8-n) as u32))==2*(v as u32>>((9-n) as u32))+(v as u32/(1u32<<((8-n) as u32)))%2) by(bit_vector) requires 1<n<=8;
    }
}
#[inline(always)]
pub(super) fn read_fast(s:&[u8],b:Bits,n:usize)->(r:Result<(usize,Bits),Error>)
    requires b.valid(s@),n<=16,
    ensures r.is_ok()==field(s@,b,n as nat).is_some(),
        r.is_ok() ==> r.unwrap()==field(s@,b,n as nat).unwrap(),
        r.is_ok() ==> r.unwrap().1.valid(s@) && r.unwrap().0<db::pow(n as int),
{
    if n<=b.left{
        let mask=power(n)-1;let value=((b.byte as usize)>>(b.left-n))&mask;
        proof{
            buffered(s@,b,n as u32);properties(s@,b,n as nat);
            let byte=b.byte;let left=b.left;
            assert(value<=255) by(bit_vector)
                requires n<=left<=8,mask<=255,value==((byte as usize)>>((left-n) as usize))&mask;
            assert(value as u32==((byte as u32>>((left-n) as u32))&(((1u32<<(n as u32))-1) as u32))) by(bit_vector)
                requires n<=left<=8,mask==(1usize<<n)-1,value==((byte as usize)>>((left-n) as usize))&mask;
        }
        return Ok((value,Bits{left:b.left-n,..b}));
    }
    if n-b.left<=8 && b.at<b.end{
        let byte=s[b.at];
        if byte!=255 || (b.end-b.at>=2 && s[b.at+1]==0){
            let advance=if byte==255{2usize}else{1usize};let take=n-b.left;
            let mask=power(b.left)-1;let prefix=(b.byte as usize)&mask;let factor=power(take);
            let tail=(byte as usize)>>(8-take);
            proof{
                buffered(s@,b,b.left as u32);
                let previous=b.byte;let left=b.left;
                assert(prefix<=255) by(bit_vector) requires mask<=255,prefix==(previous as usize)&mask;
                assert(tail<=255) by(bit_vector) requires 0<take<=8,tail==(byte as usize)>>((8-take) as usize);
                assert(prefix==(((previous as u32>>0u32)&(((1u32<<(left as u32))-1) as u32)) as usize)) by(bit_vector)
                    requires left<=8,prefix==(previous as usize)&(((1usize<<left)-1) as usize);
                assert(field(s@,b,left as nat)==Some((prefix,Bits{left:0,..b})));
                fresh(s@,Bits{left:0,..b},byte,advance,take as u32);
                assert(tail==((byte as u32>>((8-take) as u32)) as usize)) by(bit_vector) requires 0<take<=8,tail==(byte as usize)>>((8-take) as usize);
                assert(field(s@,Bits{left:0,..b},take as nat)==Some((tail,Bits{at:(b.at+advance) as usize,byte,left:(8-take) as usize,..b})));
                join(s@,b,b.left as nat,take as nat);properties(s@,b,n as nat);
                assert(prefix*factor+tail<65536) by(nonlinear_arith)
                    requires prefix<256,tail<256,factor<=256;
                assert(field(s@,b,n as nat)==Some(((prefix*factor+tail) as usize,Bits{at:(b.at+advance) as usize,byte,left:(8-take) as usize,..b})));
            }
            return Ok((prefix*factor+tail,Bits{at:b.at+advance,byte,left:8-take,..b}));
        }
    }
    read(s,b,n)
}

// An eight-bit Huffman lookup crosses at most one (possibly stuffed) byte.
// Reuse its checked cursor when the code consumes part of that byte.
#[inline(always)]
pub(super) fn prefix_cursor(s: &[u8], b: Bits, lookahead: Bits, n: usize) -> (next: Bits)
    requires b.valid(s@), n <= 8, field(s@, b, 8).is_some(),
        lookahead == field(s@, b, 8).unwrap().1,
    ensures field(s@, b, n as nat).is_some(), next == field(s@, b, n as nat).unwrap().1,
{
    if n <= b.left {
        proof { buffered(s@, b, n as u32); }
        return Bits { left: b.left - n, ..b };
    }
    proof {
        let empty = Bits { left: 0, ..b };
        buffered(s@, b, b.left as u32);
        join(s@, b, b.left as nat, (8 - b.left) as nat);
        assert(field(s@, empty, (8 - b.left) as nat).is_some());
        prefix_exists(s@, empty, 1, (8 - b.left) as nat);
        reveal_with_fuel(field, 2);
        reveal(one);
        assert(one(s@, empty).is_some());
        let byte = s@[b.at as int];
        let advance = if byte == 255 { 2usize } else { 1usize };
        fresh(s@, empty, byte, advance, (8 - b.left) as u32);
        fresh(s@, empty, byte, advance, (n - b.left) as u32);
        join(s@, b, b.left as nat, (n - b.left) as nat);
    }
    Bits { left: 8 - (n - b.left), ..lookahead }
}

pub(super) proof fn prefix_exists(s:Seq<u8>,b:Bits,n:nat,all:nat)
    requires b.valid(s),n<=all<=16,field(s,b,all).is_some(),
    ensures field(s,b,n).is_some(),decreases all-n,
{
    if all>n{reveal_with_fuel(field,1);prefix_exists(s,b,n,(all-1) as nat);}
}
pub(super) proof fn high_prefix(s:Seq<u8>,b:Bits,n:nat,all:nat)
    requires b.valid(s),n<=all<=16,field(s,b,all).is_some(),
    ensures field(s,b,n).is_some(),field(s,b,n).unwrap().0==field(s,b,all).unwrap().0 as int/db::pow((all-n) as int),
{
    prefix_exists(s,b,n,all);properties(s,b,n);join(s,b,n,(all-n) as nat);
    assert(field(s,field(s,b,n).unwrap().1,(all-n) as nat).is_some());
    properties(s,field(s,b,n).unwrap().1,(all-n) as nat);db::pow_bound((all-n) as int);db::pow_bound(n as int);
    let tail=field(s,field(s,b,n).unwrap().1,(all-n) as nat).unwrap();
    let head=field(s,b,n).unwrap().0 as int;let divisor=db::pow((all-n) as int);
    assert(0<=head*divisor+tail.0<=4294967295) by(nonlinear_arith)
        requires 0<=head<65536,1<=divisor<=65536,0<=tail.0<65536;
    assert(field(s,b,all).unwrap().0 as int==head*divisor+tail.0);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(field(s,b,all).unwrap().0 as int,db::pow((all-n) as int),field(s,b,n).unwrap().0 as int,tail.0 as int);
}
pub(super) proof fn prefix_digit(s:Seq<u8>,b:Bits,n:nat)
    requires b.valid(s),n<8,field(s,b,8).is_some(),
    ensures one(s,field(s,b,n).unwrap().1).is_some(),
        one(s,field(s,b,n).unwrap().1).unwrap().0==(field(s,b,8).unwrap().0 as int/db::pow(7-n as int))%2,
        one(s,field(s,b,n).unwrap().1).unwrap().1==field(s,b,n+1).unwrap().1,
{
    high_prefix(s,b,n,8);high_prefix(s,b,n+1,8);properties(s,b,n);reveal_with_fuel(field,1);reveal(one);
    let a=field(s,b,n).unwrap().0 as int;let next=one(s,field(s,b,n).unwrap().1).unwrap().0 as int;
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(field(s,b,n+1).unwrap().0 as int,2,a,next);
}

}
