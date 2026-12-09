// JPEG Annex F entropy bits: MSB first, FF/00 byte stuffing, bounded input.
use super::*;
use crate::deflate_bits as db;
verus! {
pub(super) open spec fn wide_pow(n:int) -> int {
    if n<=0 {1} else if n==1 {2} else if n==2 {4} else if n==3 {8}
    else if n==4 {16} else if n==5 {32} else if n==6 {64} else if n==7 {128}
    else if n==8 {256} else if n==9 {512} else if n==10 {1024}
    else if n==11 {2048} else if n==12 {4096} else if n==13 {8192}
    else if n==14 {16384} else if n==15 {32768} else if n==16 {65536}
    else if n==17 {131072} else if n==18 {262144} else if n==19 {524288}
    else if n==20 {1048576} else if n==21 {2097152} else if n==22 {4194304}
    else if n==23 {8388608} else if n==24 {16777216} else if n==25 {33554432}
    else if n==26 {67108864} else if n==27 {134217728} else if n==28 {268435456}
    else if n==29 {536870912} else if n==30 {1073741824} else if n==31 {2147483648}
    else {4294967296}
}
proof fn powers32(n:u32)
    requires n<=32,
    ensures (1u64<<n) as int==wide_pow(n as int),n<=16 ==> wide_pow(n as int)==db::pow(n as int),
{
    assert((1u64<<n)==if n==0 {1u64} else if n==1 {2u64} else if n==2 {4u64}
        else if n==3 {8u64} else if n==4 {16u64} else if n==5 {32u64}
        else if n==6 {64u64} else if n==7 {128u64} else if n==8 {256u64}
        else if n==9 {512u64} else if n==10 {1024u64} else if n==11 {2048u64}
        else if n==12 {4096u64} else if n==13 {8192u64} else if n==14 {16384u64}
        else if n==15 {32768u64} else if n==16 {65536u64} else if n==17 {131072u64}
        else if n==18 {262144u64} else if n==19 {524288u64} else if n==20 {1048576u64}
        else if n==21 {2097152u64} else if n==22 {4194304u64} else if n==23 {8388608u64}
        else if n==24 {16777216u64} else if n==25 {33554432u64} else if n==26 {67108864u64}
        else if n==27 {134217728u64} else if n==28 {268435456u64} else if n==29 {536870912u64}
        else if n==30 {1073741824u64} else if n==31 {2147483648u64} else {4294967296u64})
        by(bit_vector) requires n<=32;
}
#[inline(always)]
pub(super) fn power(n:usize) -> (r:usize) requires n<=16, ensures r==wide_pow(n as int),r==db::pow(n as int),r==(1usize<<n),1<=r<=65536,n<=8 ==> r<=256, {
    proof {crate::bit_window::powers(n as u32);}
    assert((1usize<<n)==(1u32<<(n as u32)) as usize) by(bit_vector) requires n<=16;
    1usize<<n
}

#[derive(Clone,Copy)]
pub(super) struct Bits {pub at:usize,pub end:usize,pub byte:u64,pub left:usize}
impl Bits {
    pub(super) open spec fn valid(self,s:Seq<u8>) -> bool {self.at<=self.end<=s.len() && self.left<=32}
}
// Refill only at an empty cursor.  The low `left` bits of `byte` are the
// pending entropy stream; stopping before a marker keeps restart/EOI parsing
// at the same physical input position.
pub(super) open spec fn refilled(s:Seq<u8>,b:Bits,n:nat) -> Bits decreases n {
    if n==0 || b.at>=b.end || (s[b.at as int]==255 && (b.at as int+1>=b.end || s[b.at as int+1]!=0)) {b}
    else {
        let v=s[b.at as int];
        let advance=if v==255 {2usize} else {1usize};
        refilled(s,Bits {at:(b.at+advance) as usize,byte:(b.byte*256+v as u64) as u64,left:(b.left+8) as usize,..b},(n-1) as nat)
    }
}
pub(super) proof fn refilled_valid(s:Seq<u8>,b:Bits,n:nat)
    requires b.valid(s),b.left+8*n<=32,
    ensures refilled(s,b,n).valid(s),b.at<=refilled(s,b,n).at,b.left<=refilled(s,b,n).left,
        refilled(s,b,n).left==b.left || refilled(s,b,n).left>=b.left+8,
    decreases n,
{
    reveal_with_fuel(refilled,1);
    if n>0 && b.at<b.end && !(s[b.at as int]==255 && (b.at as int+1>=b.end || s[b.at as int+1]!=0)) {
        let advance=if s[b.at as int]==255 {2usize} else {1usize};
        assert(advance<=b.end-b.at);
        let q=Bits {at:(b.at+advance) as usize,byte:(b.byte*256u64+s[b.at as int] as u64) as u64,left:(b.left+8) as usize,..b};
        refilled_valid(s,q,(n-1) as nat);
    }
}
#[verifier::opaque]
pub(super) open spec fn one(s:Seq<u8>,b:Bits) -> Option<(usize,Bits)> {
    let q=if b.left==0 {refilled(s,Bits {byte:0,..b},4)} else {b};
    if q.left==0 {None}
    else {Some(((q.byte as int/wide_pow(q.left as int-1)%2) as usize,Bits {left:(q.left-1) as usize,..q}))}
}
#[inline(always)]
fn refill(s:&[u8],b:Bits) -> (r:Bits)
    requires b.valid(s@),b.left==0,
    ensures r==refilled(s@,Bits {byte:0,..b},4),r.valid(s@),b.at<=r.at,
{
    let base=Bits {byte:0,..b};
    let ghost result=refilled(s@,base,4);
    // The ordinary case has no stuffed byte.  Load it as one big-endian word;
    // the fallback below preserves identical marker and stuffing semantics.
    if b.end-b.at>=4 {
        let a=s[b.at];let c=s[b.at+1];let d=s[b.at+2];let e=s[b.at+3];
        if a!=255 && c!=255 && d!=255 && e!=255 {
            proof {
                reveal_with_fuel(refilled,5);
                assert(result==Bits {at:(b.at+4) as usize,byte:(((((a as u64)*256+c as u64)*256+d as u64)*256+e as u64) as u64),left:32usize,..b});
            }
            let word=((a as u64*256+c as u64)*256+d as u64)*256+e as u64;
            return Bits {at:b.at+4,byte:word,left:32,..base};
        }
    }
    let mut q=base;let mut i=0usize;
    while i<4 && q.at<q.end && !(s[q.at]==255 && (q.end-q.at<2 || s[q.at+1]!=0))
        invariant b.valid(s@),base.valid(s@),base.left==0,base.byte==0,i<=4,q.valid(s@),q.left==8*i,
            q.byte<=if i==0 {0u64} else if i==1 {255u64} else if i==2 {65535u64} else if i==3 {16777215u64} else {4294967295u64},
            b.at<=q.at,result==refilled(s@,q,(4-i) as nat),
        decreases 4-i,
    {
        let v=s[q.at];let advance=if v==255 {2usize}else{1usize};
        proof {reveal_with_fuel(refilled,1);}
        q=Bits {at:q.at+advance,byte:q.byte*256+v as u64,left:q.left+8,..q};
        i=i+1;
    }
    proof {reveal_with_fuel(refilled,1);refilled_valid(s@,base,4);}
    q
}
#[inline(always)]
pub(super) fn bit(s:&[u8],b:Bits) -> (r:Result<(usize,Bits),Error>)
    requires b.valid(s@),
    ensures r.is_ok()==one(s@,b).is_some(),r.is_ok() ==> r.unwrap()==one(s@,b).unwrap(),
        r.is_ok() ==> r.unwrap().0<=1 && r.unwrap().1.valid(s@),
{
    reveal(one);
    let q=if b.left==0 {refill(s,b)} else {b};
    if q.left==0 {return Err(Error::Invalid);}
    let shift=q.left-1;let byte=q.byte;let v=((byte>>shift)&1) as usize;
    proof {shift_power64(byte,shift);}
    assert(v as int==(byte as int/wide_pow(shift as int))%2) by(bit_vector)
        requires v==((byte>>shift)&1) as usize,shift<32;
    Ok((v,Bits {left:q.left-1,..q}))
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
    if n>0 {
        properties(s,b,(n-1) as nat);db::pow_bound(n as int-1);
        if field(s,b,(n-1) as nat).is_some() {
            let q=field(s,b,(n-1) as nat).unwrap().1;
            if q.left==0 {refilled_valid(s,Bits {byte:0,..q},4);}
            let p=if q.left==0 {refilled(s,Bits {byte:0,..q},4)} else {q};
            assert(p.valid(s));
            if one(s,q).is_some() {
                let c=one(s,q).unwrap().0;
                assert(c<=1);
                assert(one(s,q).unwrap().1.valid(s));
                assert(2*field(s,b,(n-1) as nat).unwrap().0+c<db::pow(n as int)) by(nonlinear_arith)
                    requires field(s,b,(n-1) as nat).unwrap().0<db::pow(n as int-1),c<=1,
                        db::pow(n as int)==2*db::pow(n as int-1);
            }
        }
    }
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
pub(super) proof fn shift_power64(value:u64,shift:usize)
    requires shift<=32,
    ensures (value>>shift) as int==value as int/wide_pow(shift as int),
{
    powers32(shift as u32);
    assert((1u64<<shift)==(1u64<<(shift as u32))) by(bit_vector) requires shift<=32;
    assert((value>>shift)==value/(1u64<<shift)) by(bit_vector) requires shift<=32;
}
proof fn pow_product(a:int,b:int)
    requires 0<=a,0<=b,a+b<=16,
    ensures db::pow(a+b)==db::pow(a)*db::pow(b),
    decreases b,
{
    if b>0 {
        pow_product(a,b-1);db::pow_bound(b-1);db::pow_bound(a+b-1);
        assert(db::pow(a+b)==2*db::pow(a+b-1));
        assert(db::pow(b)==2*db::pow(b-1));
        assert(db::pow(a+b)==db::pow(a)*db::pow(b)) by(nonlinear_arith)
            requires db::pow(a+b-1)==db::pow(a)*db::pow(b-1),
                db::pow(a+b)==2*db::pow(a+b-1),db::pow(b)==2*db::pow(b-1);
    } else {
        assert(b==0);
        assert(db::pow(0)==1);
    }
}
pub(super) proof fn buffered(s:Seq<u8>,b:Bits,n:u32)
    requires b.valid(s),n<=16,n<=b.left,
    ensures field(s,b,n as nat)==Some(((((b.byte>>((b.left-n) as u32))&(((1u64<<n)-1) as u64)) as u32) as usize,
        Bits {left:(b.left-n) as usize,..b})),
    decreases n,
{
    reveal_with_fuel(field,1);reveal(one);
    crate::bit_window::powers(n);
    let byte=b.byte;let left=b.left as u32;
    if n==0 {
        assert(((byte>>left)&(((1u64<<n)-1) as u64))==0) by(bit_vector) requires n==0,left<=32;
    } else {
        buffered(s,b,(n-1) as u32);powers32((left-n) as u32);
        assert(((byte>>((left-n) as u32))&(((1u64<<n)-1) as u64))
            ==2u64*((byte>>((left-n+1) as u32))&(((1u64<<((n-1) as u32))-1) as u64))
                +(byte/(1u64<<((left-n) as u32)))%2) by(bit_vector)
            requires 0<n<=left<=32;
        assert(((byte>>((left-n+1) as u32))&(((1u64<<((n-1) as u32))-1) as u64))<=65535) by(bit_vector)
            requires 0<n<=16,n<=left<=32;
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
            let c=(((q.byte>>shift)&((factor-1) as u64)) as u32) as usize;
            let qb=q.byte;let qleft=q.left;
            proof {
                buffered(s@,q,take as u32);properties(s@,q,take as nat);
                crate::bit_window::powers(take as u32);
                assert(c as u64==((qb>>((qleft-take) as u32))&(((1u64<<(take as u32))-1) as u64))) by(bit_vector)
                    requires qleft<=32,0<take<=16,take<=qleft,shift==qleft-take,factor==(1u32<<(take as u32)) as usize,
                        c==(((qb>>shift)&((factor-1) as u64)) as u32) as usize;
                assert(c<factor) by(bit_vector)
                    requires factor>=1,factor<=65536,c==(((qb>>shift)&((factor-1) as u64)) as u32) as usize,
                        factor==(1u32<<(take as u32)) as usize,take<=16;
                join(s@,b,i as nat,take as nat);
                properties(s@,b,(i+take) as nat);
            }
            let next=Bits {left:q.left-take,..q};
            assert(v as int*factor+c<65536) by(nonlinear_arith)
                requires v<db::pow(i as int),c<factor,factor as int==db::pow(take as int),i+take<=16,0<=i,0<take<=16;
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
#[inline(always)]
pub(super) fn read_fast(s:&[u8],b:Bits,n:usize)->(r:Result<(usize,Bits),Error>)
    requires b.valid(s@),n<=16,
    ensures r.is_ok()==field(s@,b,n as nat).is_some(),
        r.is_ok() ==> r.unwrap()==field(s@,b,n as nat).unwrap(),
        r.is_ok() ==> r.unwrap().1.valid(s@) && r.unwrap().0<db::pow(n as int),
{
    if n<=b.left{
        let mask=power(n)-1;let value=(((b.byte>>((b.left-n) as u32))&(mask as u64)) as u32) as usize;
        proof{
            buffered(s@,b,n as u32);properties(s@,b,n as nat);
            let byte=b.byte;let left=b.left;
            assert(value<=65535) by(bit_vector)
                requires n<=16,n<=left<=32,mask<=65535,value==(((byte>>((left-n) as u32))&(mask as u64)) as u32) as usize;
            assert(value as u64==((byte>>((left-n) as u32))&(((1u64<<(n as u32))-1) as u64))) by(bit_vector)
                requires n<=16,n<=left<=32,mask==(1usize<<n)-1,value==(((byte>>((left-n) as u32))&(mask as u64)) as u32) as usize;
        }
        return Ok((value,Bits{left:b.left-n,..b}));
    }
    let bleft=b.left;let take=n-bleft;
    let empty=Bits {left:0,..b};
    let q=refill(s,empty);
    if take<=q.left {
        let prefix_power=power(bleft);
        let factor=power(take);
        let before=b.byte;let loaded=q.byte;let qleft=q.left;
        let prefix=((before&((prefix_power-1) as u64)) as u32) as usize;
        let tail=(((loaded>>((qleft-take) as u32))&((factor-1) as u64)) as u32) as usize;
        proof {
            assert(prefix<prefix_power) by(bit_vector)
                requires prefix==((before&((prefix_power-1) as u64)) as u32) as usize,
                    prefix_power==1usize<<bleft,bleft<=16;
            assert(tail<factor) by(bit_vector)
                requires tail==(((loaded>>((qleft-take) as u32))&((factor-1) as u64)) as u32) as usize,
                    factor==1usize<<take,take<=16,take<=qleft<=32;
            pow_product(bleft as int,take as int);db::pow_bound(n as int);
            assert((prefix as int)*(factor as int)+(tail as int)<db::pow(n as int)) by(nonlinear_arith)
                requires prefix<db::pow(bleft as int),tail<factor,
                    factor as int==db::pow(take as int),n==bleft+take,
                    db::pow(n as int)==db::pow(bleft as int)*db::pow(take as int);
            assert((prefix as int)*(factor as int)+(tail as int)<=65535);
        }
        let value=prefix*factor+tail;
        proof {
            buffered(s@,b,bleft as u32);
            let extracted=(((before>>((bleft-bleft) as u32))&(((1u64<<(bleft as u32))-1) as u64)) as u32) as usize;
            assert(field(s@,b,bleft as nat)==Some((extracted,Bits {left:(b.left-bleft) as usize,..b})));
            assert(Bits {left:(b.left-bleft) as usize,..b}==empty);
            assert(extracted==prefix) by(bit_vector)
                requires extracted==(((before>>((bleft-bleft) as u32))&(((1u64<<(bleft as u32))-1) as u64)) as u32) as usize,
                    prefix==((before&((prefix_power-1) as u64)) as u32) as usize,
                    prefix_power==1usize<<bleft,bleft<=16;
            assert(field(s@,b,bleft as nat)==Some((prefix,empty)));
            field_refilled(s@,empty,q,take as nat);
            buffered(s@,q,take as u32);
            let next=Bits {left:(q.left-take) as usize,..q};
            assert(field(s@,q,take as nat)==Some((tail,next))) by {
                assert(tail as u64==((loaded>>((qleft-take) as u32))&(((1u64<<(take as u32))-1) as u64))) by(bit_vector)
                    requires tail==(((loaded>>((qleft-take) as u32))&((factor-1) as u64)) as u32) as usize,
                        factor==1usize<<take,take<=16,take<=qleft<=32;
            }
            assert(field(s@,empty,take as nat)==Some((tail,next)));
            join(s@,b,bleft as nat,take as nat);
            properties(s@,b,n as nat);
            assert(value<db::pow(n as int));
            assert(field(s@,b,n as nat)==Some((value,next)));
        }
        return Ok((value,Bits {left:q.left-take,..q}));
    }
    read(s,b,n)
}

proof fn refill_enough(s:Seq<u8>,b:Bits,n:nat)
    requires b.valid(s),b.left==0,0<n<=8,field(s,b,n).is_some(),
    ensures n<=refilled(s,Bits {byte:0,..b},4).left,
{
    let q=refilled(s,Bits {byte:0,..b},4);
    refilled_valid(s,Bits {byte:0,..b},4);
    prefix_exists(s,b,1,n);
    reveal_with_fuel(field,2);reveal(one);
    assert(one(s,b).is_some());
    assert(q.left>0);
    assert(q.left>=8);
}

proof fn field_refilled(s:Seq<u8>,b:Bits,q:Bits,n:nat)
    requires b.valid(s),b.left==0,q==refilled(s,Bits {byte:0,..b},4),0<n<=16,n<=q.left,
    ensures field(s,b,n)==field(s,q,n),
    decreases n,
{
    reveal_with_fuel(field,1);
    if n>0 {
        if n==1 {
            reveal(one);refilled_valid(s,Bits {byte:0,..b},4);
            assert(q.left>0);
            assert(one(s,b)==one(s,q));
            assert(field(s,b,0)==Some((0usize,b)));
            assert(field(s,q,0)==Some((0usize,q)));
        } else {
            field_refilled(s,b,q,(n-1) as nat);
            assert(field(s,b,(n-1) as nat)==field(s,q,(n-1) as nat));
            let previous=field(s,b,(n-1) as nat);
            if previous.is_some() {
                let cursor=previous.unwrap().1;
                assert(one(s,cursor)==one(s,field(s,q,(n-1) as nat).unwrap().1));
            }
        }
    }
}

// Reuse the cursor from an eight-bit lookahead.  If the lookup crossed an
// empty cursor, both prefixes share the same four-byte verified refill.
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
        let q=refilled(s@,Bits {byte:0,..empty},4);
        refilled_valid(s@,Bits {byte:0,..empty},4);
        refill_enough(s@,empty,(8-b.left) as nat);
        assert((n-b.left) as nat<=8-b.left);
        assert((n-b.left) as nat<=q.left);
        field_refilled(s@,empty,q,(8-b.left) as nat);
        field_refilled(s@,empty,q,(n-b.left) as nat);
        buffered(s@,q,(8-b.left) as u32);
        buffered(s@,q,(n-b.left) as u32);
        join(s@, b, b.left as nat, (n - b.left) as nat);
        assert(lookahead==Bits {left:(q.left-(8usize-b.left)) as usize,..q});
        assert(field(s@,b,n as nat).unwrap().1==Bits {left:(q.left-(n-b.left)) as usize,..q});
    }
    Bits { left: lookahead.left + 8 - n, ..lookahead }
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
pub(super) proof fn prefix_digit_wide(s:Seq<u8>,b:Bits,n:nat,all:nat)
    requires b.valid(s),n<all<=16,field(s,b,all).is_some(),
    ensures one(s,field(s,b,n).unwrap().1).is_some(),
        one(s,field(s,b,n).unwrap().1).unwrap().0==(field(s,b,all).unwrap().0 as int/db::pow(all-n-1))%2,
        one(s,field(s,b,n).unwrap().1).unwrap().1==field(s,b,n+1).unwrap().1,
{
    high_prefix(s,b,n,all);high_prefix(s,b,n+1,all);properties(s,b,n);reveal_with_fuel(field,1);reveal(one);
    let a=field(s,b,n).unwrap().0 as int;let next=one(s,field(s,b,n).unwrap().1).unwrap().0 as int;
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(field(s,b,n+1).unwrap().0 as int,2,a,next);
}
pub(super) proof fn prefix_digit(s:Seq<u8>,b:Bits,n:nat)
    requires b.valid(s),n<8,field(s,b,8).is_some(),
    ensures one(s,field(s,b,n).unwrap().1).is_some(),
        one(s,field(s,b,n).unwrap().1).unwrap().0==(field(s,b,8).unwrap().0 as int/db::pow(7-n as int))%2,
        one(s,field(s,b,n).unwrap().1).unwrap().1==field(s,b,n+1).unwrap().1,
{prefix_digit_wide(s,b,n,8);}

}
