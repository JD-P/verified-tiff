// JPEG canonical Huffman tables, independently defined from their raw counts.
use super::*;
use crate::jpeg_bits::{Bits,bit};
use crate::deflate_bits as db;
verus! {
pub(super) open spec fn count(s:Seq<u8>,p:int,n:nat) -> int decreases n {
    if n==0 {0} else {count(s,p,(n-1) as nat)+s[p+n-1] as int}
}
pub(super) open spec fn first(s:Seq<u8>,p:int,n:nat) -> int decreases n {
    if n<=1 {0} else {2*(first(s,p,(n-1) as nat)+s[p+n-2] as int)}
}
pub(super) open spec fn table_ok(s:Seq<u8>,p:int,end:int) -> bool {
    &&& 0<=p && p+16<=end<=s.len()
    &&& 1<=count(s,p,16)<=256
    &&& p+16+count(s,p,16)<=end
    &&& forall|n:nat| 1<=n<=16 ==> 0<=#[trigger] first(s,p,n) && first(s,p,n)+(s[p+n-1] as int) < db::pow(n as int)
}
#[derive(Clone,Copy)]
pub(super) struct Huff {pub base:usize}
impl Huff {
    pub(super) open spec fn valid(self,s:Seq<u8>) -> bool {table_ok(s,self.base as int,s.len() as int)}
}
pub(super) fn table(s:&[u8],p:usize,end:usize) -> (r:Result<(Huff,usize),Error>)
    requires end<=s.len(),
    ensures r.is_ok()==table_ok(s@,p as int,end as int),
        r.is_ok() ==> r.unwrap().0.base==p && r.unwrap().0.valid(s@),
        r.is_ok() ==> r.unwrap().1 as int==p+16+count(s@,p as int,16),
        r.is_ok() ==> r.unwrap().1<=end,
{
    if !checked_range(end,p,16) {return Err(Error::Truncated);}
    let mut n=1usize;let mut f=0usize;let mut total=0usize;
    while n<=16
        invariant 1<=n<=17,p as int+16<=end<=s.len(),
            total as int==count(s@,p as int,(n-1) as nat),total<=256,
            f as int==first(s@,p as int,n as nat),f<=131072,n<=16 ==> f<db::pow(n as int),
            forall|j:nat| 1<=j<n ==> 0<=#[trigger] first(s@,p as int,j) && first(s@,p as int,j)+(s@[p+j-1] as int) < db::pow(j as int),
        decreases 17-n,
    {
        let c=s[p+n-1] as usize;
        let cap=crate::jpeg_bits::power(n);
        if f+c>=cap {return Err(Error::Invalid);}
        if total+c>256 {
            proof {counts_monotone(s@,p as int,n as nat,16);}
            return Err(Error::Invalid);
        }
        total=total+c;
        assert(count(s@,p as int,n as nat)==total);
        if n<16 {proof {db::pow_bound(n as int);} f=(f+c)*2;}
        else {f=(f+c)*2;}
        n=n+1;
        // At the final iteration first(17) can exceed 65536; no further lookup.
    }
    if total==0 || total>end-(p+16) {return Err(Error::Invalid);}
    Ok((Huff {base:p},p+16+total))
}
proof fn counts_monotone(s:Seq<u8>,p:int,a:nat,b:nat)
    requires a<=b,p>=0,p+b<=s.len(),
    ensures 0<=count(s,p,a)<=count(s,p,b),decreases b,
{
    if b>0 {counts_monotone(s,p,if a<b {a} else {(a-1) as nat},(b-1) as nat);}
}
#[verifier::opaque]
pub(super) open spec fn symbol(s:Seq<u8>,b:Bits,p:int,n:nat,code:int,f:int,index:int) -> Option<(u8,Bits)> decreases 17-n {
    if n>16 {None} else {
        let a=crate::jpeg_bits::one(s,b);
        if a.is_none() {None} else {
            let (v,q)=a.unwrap();let c=2*code+v;let len=s[p+n-1] as int;
            if c<f {None} else if c<f+len {Some((s[p+16+index+c-f],q))}
            else {symbol(s,q,p,n+1,c,2*(f+len),index+len)}
        }
    }
}
#[inline(never)]
pub(super) fn decode(s:&[u8],b:Bits,h:Huff) -> (r:Result<(u8,Bits),Error>)
    requires b.valid(s@),h.valid(s@),
    ensures r.is_ok()==symbol(s@,b,h.base as int,1,0,0,0).is_some(),
        r.is_ok() ==> r.unwrap()==symbol(s@,b,h.base as int,1,0,0,0).unwrap() && r.unwrap().1.valid(s@),
{
    let slen=s.len();
    let mut q=b;let mut n=1usize;let mut code=0usize;let mut f=0usize;let mut index=0usize;
    let ghost expected=symbol(s@,b,h.base as int,1,0,0,0);
    while n<=16
        invariant 1<=n<=17,h.valid(s@),q.valid(s@),s@.len()<=usize::MAX,
            expected==symbol(s@,b,h.base as int,1,0,0,0),
            code<db::pow(n as int-1),f<=131072,index<=256,
            f as int==first(s@,h.base as int,n as nat),index as int==count(s@,h.base as int,(n-1) as nat),
            expected==symbol(s@,q,h.base as int,n as nat,code as int,f as int,index as int),
        decreases 17-n,
    {
        reveal_with_fuel(symbol,1);
        let (v,next)=bit(s,q)?;
        proof {db::pow_bound(n as int-1);counts_monotone(s@,h.base as int,n as nat,16);}
        let c=code*2+v;let len=s[h.base+(n-1)] as usize;
        assert(f+len<db::pow(n as int));
        if c<f {return Err(Error::Invalid);}
        if c<f+len {
            return Ok((s[h.base+16+index+(c-f)],next));
        }
        q=next;code=c;f=(f+len)*2;index=index+len;n=n+1;
    }
    reveal_with_fuel(symbol,1);Err(Error::Invalid)
}// The lookahead model walks the same canonical counts, using eight known bits.
#[verifier::opaque]
pub(super) open spec fn peek(s:Seq<u8>,p:int,w:int,n:nat,code:int,f:int,index:int)->Option<(u8,nat)> decreases 9-n{
    if n==0 || n>8{None}else{
        let c=2*code+(w/db::pow(8-n as int))%2;let len=s[p+n-1] as int;
        if c<f{None}else if c<f+len{Some((s[p+16+index+c-f],n))}
        else{peek(s,p,w,n+1,c,2*(f+len),index+len)}
    }
}
pub(super) open spec fn ready(s:Seq<u8>,h:Huff,table:Seq<u16>)->bool{
    table.len()==256 && forall|w:int|0<=w<256 && table[w]!=0 ==> {
        let n=(table[w] as int)/256;
        1<=n<=8 && peek(s,h.base as int,w,1,0,0,0)==Some((((table[w] as int)%256) as u8,n as nat))
    }
}
fn prefix_entry(s:&[u8],h:Huff,w:usize)->(entry:u16)
    requires h.valid(s@),w<256,
    ensures entry==0 || 1<=entry as int/256<=8 && peek(s@,h.base as int,w as int,1,0,0,0)==Some((((entry as int)%256) as u8,(entry as int/256) as nat)),
{
    let slen=s.len();
    let mut n=1usize;let mut code=0usize;let mut f=0usize;let mut index=0usize;
    let ghost result=peek(s@,h.base as int,w as int,1,0,0,0);
    while n<=8
        invariant h.valid(s@),s@.len()<=usize::MAX,w<256,1<=n<=9,code<db::pow(n as int-1),f<=131072,index<=256,
            f as int==first(s@,h.base as int,n as nat),index as int==count(s@,h.base as int,(n-1) as nat),
            result==peek(s@,h.base as int,w as int,1,0,0,0),result==peek(s@,h.base as int,w as int,n as nat,code as int,f as int,index as int),
        decreases 9-n,
    {
        reveal_with_fuel(peek,1);
        let bit=(w>>(8-n))&1;
        proof{crate::jpeg_bits::shift_power(w,(8-n) as usize);assert(bit==(w>>((8-n) as usize))%2) by(bit_vector) requires bit==(w>>((8-n) as usize))&1;db::pow_bound(n as int-1);counts_monotone(s@,h.base as int,n as nat,16);}
        let c=2*code+bit;let len=s[h.base+(n-1)] as usize;
        if c<f{return 0;}
        if c<f+len{
            let value=s[h.base+16+index+(c-f)] as usize;
            let entry=n*256+value;
            proof{vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(entry as int,256,n as int,value as int);}
            return entry as u16;
        }
        code=c;f=2*(f+len);index=index+len;n=n+1;
    }
    0
}
pub(super) fn prefix_table(s:&[u8],h:Huff)->(table:[u16;256])
    requires h.valid(s@),ensures ready(s@,h,table@),
{
    let mut table=[0u16;256];let mut w=0usize;
    while w<256
        invariant w<=256,h.valid(s@),ready(s@,h,table@),
        decreases 256-w,
    {table[w]=prefix_entry(s,h,w);w=w+1;}
    table
}

pub(super) open spec fn magnitude(v:int,n:int) -> int {
    if n==0 {0} else if v<db::pow(n-1) {v+1-db::pow(n)} else {v}
}
pub(super) open spec fn fast_ready(s:Seq<u8>,h:Huff,prefix:Seq<u16>,fast:Seq<u16>)->bool {
    ready(s,h,prefix) && fast.len()==256 && forall|w:int|0<=w<256 && fast[w]!=0 ==> {
        let p=peek(s,h.base as int,w,1,0,0,0).unwrap();
        let code=p.0 as int;let length=p.1 as int;let size=code%16;let total=length+size;
        &&& peek(s,h.base as int,w,1,0,0,0).is_some()
        &&& size>0 && total<=8
        &&& fast[w] as int%16==total
        &&& (fast[w] as int/16)%16==code/16
        &&& fast[w] as int/256-128==magnitude((w/db::pow(8-total))%db::pow(size),size)
    }
}
/// Predecode common AC symbols together with their signed magnitude.  The
/// compact entry is biased-value, zero run, and total consumed bits.
pub(super) fn fast_ac_table(s:&[u8],h:Huff,prefix:&[u16;256])->(fast:[u16;256])
    requires h.valid(s@),ready(s@,h,prefix@),
    ensures fast_ready(s@,h,prefix@,fast@),
{
    let mut fast=[0u16;256];let mut w=0usize;
    while w<256
        invariant w<=256,h.valid(s@),ready(s@,h,prefix@),fast_ready(s@,h,prefix@,fast@),
        decreases 256-w,
    {
        let ghost previous=fast@;
        let entry=prefix[w];
        if entry!=0 {
            let length=(entry/256) as usize;let code=(entry%256) as usize;
            assert(1<=length<=8 && code<256);
            let size=code%16;let total=length+size;
            if size>0 && total<=8 {
                assert(size<=7 && total<16 && code/16<16);
                let mask=crate::jpeg_bits::power(size)-1;
                let raw=(w>>(8-total))&mask;
                let mid=crate::jpeg_bits::power(size-1);let full=crate::jpeg_bits::power(size);
                assert(mask==full-1);
                assert(raw<=mask) by(bit_vector)
                    requires raw==(w>>((8-total) as usize))&mask;
                assert(full<=128 && mid<=64);
                let value=if raw<mid {raw as i64+1-full as i64} else {raw as i64};
                assert(-127<=value<=127) by(nonlinear_arith)
                    requires raw<=full-1,1<=mid<=full,full<=128,
                        value==if raw<mid {raw as int+1-full as int}else{raw as int};
                let biased=(value+128) as usize;let run=code/16;
                let tail=run*16+total;
                assert(biased<=255 && tail<256);
                let encoded=biased*256+tail;
                assert(encoded<=65535) by(nonlinear_arith)
                    requires biased<=255,tail<=255,encoded==biased*256+tail;
                proof {
                    crate::jpeg_bits::shift_power(w,(8-total) as usize);
                    assert(raw==(w>>((8-total) as usize))%full) by(bit_vector)
                        requires full==(1usize<<size),mask==full-1,size<=7,
                            raw==(w>>((8-total) as usize))&mask;
                    assert(raw as int==(w as int/db::pow(8-total as int))%db::pow(size as int));
                    assert(value as int==magnitude(raw as int,size as int)) by {reveal(magnitude);}
                    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(encoded as int,256,biased as int,tail as int);
                    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(encoded as int,16,(biased*16+run) as int,total as int);
                    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse((encoded/16) as int,16,biased as int,run as int);
                }
                fast[w]=encoded as u16;
            }
        }
        assert(fast_ready(s@,h,prefix@,fast@)) by {
            assert forall|j:int|0<=j<256 && fast@[j]!=0 implies {
                let p=peek(s@,h.base as int,j,1,0,0,0).unwrap();
                let code=p.0 as int;let length=p.1 as int;let size=code%16;let total=length+size;
                &&& peek(s@,h.base as int,j,1,0,0,0).is_some()
                &&& size>0 && total<=8
                &&& fast@[j] as int%16==total
                &&& (fast@[j] as int/16)%16==code/16
                &&& fast@[j] as int/256-128==magnitude((j/db::pow(8-total))%db::pow(size),size)
            } by {
                if j!=w {assert(fast@[j]==previous[j]);}
            }
        }
        w=w+1;
    }
    fast
}
proof fn prefix_matches(s:Seq<u8>,b:Bits,h:Huff,w:usize,n:nat,code:int,f:int,index:int)
    requires b.valid(s),h.valid(s),w<256,crate::jpeg_bits::field(s,b,8).is_some(),crate::jpeg_bits::field(s,b,8).unwrap().0==w,
        1<=n<=9,code==crate::jpeg_bits::field(s,b,(n-1) as nat).unwrap().0,
    ensures peek(s,h.base as int,w as int,n,code,f,index).is_some() ==> {
        let result=peek(s,h.base as int,w as int,n,code,f,index).unwrap();
        symbol(s,crate::jpeg_bits::field(s,b,(n-1) as nat).unwrap().1,h.base as int,n,code,f,index)
            ==Some((result.0,crate::jpeg_bits::field(s,b,result.1).unwrap().1))
    },decreases 9-n,
{
    reveal_with_fuel(peek,1);
    if n<=8{
        crate::jpeg_bits::prefix_digit(s,b,(n-1) as nat);crate::jpeg_bits::properties(s,b,(n-1) as nat);
        crate::jpeg_bits::prefix_exists(s,b,n,8);reveal_with_fuel(crate::jpeg_bits::field,1);reveal_with_fuel(symbol,1);
        let c=2*code+(w as int/db::pow(8-n as int))%2;let len=s[h.base as int+n-1] as int;
        if c>=f+len{prefix_matches(s,b,h,w,n+1,c,2*(f+len),index+len);}
    }
}

pub(super) proof fn fast_ac_matches(s:Seq<u8>,b:Bits,h:Huff,prefix:Seq<u16>,fast:Seq<u16>,w:usize)
    requires b.valid(s),h.valid(s),fast_ready(s,h,prefix,fast),w<256,
        crate::jpeg_bits::field(s,b,8).is_some(),crate::jpeg_bits::field(s,b,8).unwrap().0==w,
        fast[w as int]!=0,
    ensures {
        let p=peek(s,h.base as int,w as int,1,0,0,0).unwrap();
        let code=p.0 as int;let length=p.1 as int;let size=code%16;let total=length+size;
        &&& symbol(s,b,h.base as int,1,0,0,0)==Some((p.0,crate::jpeg_bits::field(s,b,length as nat).unwrap().1))
        &&& crate::jpeg_bits::field(s,crate::jpeg_bits::field(s,b,length as nat).unwrap().1,size as nat).is_some()
        &&& crate::jpeg_bits::field(s,crate::jpeg_bits::field(s,b,length as nat).unwrap().1,size as nat).unwrap().0 as int
            ==(w as int/db::pow(8-total))%db::pow(size)
        &&& crate::jpeg_bits::field(s,crate::jpeg_bits::field(s,b,length as nat).unwrap().1,size as nat).unwrap().1
            ==crate::jpeg_bits::field(s,b,total as nat).unwrap().1
    },
{
    let p=peek(s,h.base as int,w as int,1,0,0,0).unwrap();
    let length=p.1;let size=(p.0 as nat)%16;let total=length+size;
    assert(peek(s,h.base as int,w as int,1,0,0,0).is_some());
    assert(size>0 && total<=8);
    assert(crate::jpeg_bits::field(s,b,0)==Some((0usize,b))) by{reveal_with_fuel(crate::jpeg_bits::field,1);}
    prefix_matches(s,b,h,w,1,0,0,0);
    crate::jpeg_bits::prefix_exists(s,b,total,8);
    crate::jpeg_bits::prefix_exists(s,b,length,8);
    crate::jpeg_bits::properties(s,b,length);
    let q=crate::jpeg_bits::field(s,b,length).unwrap().1;
    assert(q.valid(s));
    crate::jpeg_bits::join(s,b,length,size);
    crate::jpeg_bits::high_prefix(s,b,total,8);
    assert(crate::jpeg_bits::field(s,q,size).is_some());
    crate::jpeg_bits::properties(s,q,size);
    let tail=crate::jpeg_bits::field(s,q,size).unwrap();
    let combined=crate::jpeg_bits::field(s,b,total).unwrap();
    assert(combined.0 as int==crate::jpeg_bits::field(s,b,length).unwrap().0 as int*db::pow(size as int)+tail.0);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
        combined.0 as int,db::pow(size as int),crate::jpeg_bits::field(s,b,length).unwrap().0 as int,tail.0 as int);
    assert(combined.0 as int==w as int/db::pow(8-total as int));
}
// Endpoints of the canonical intervals in the 16-bit code space.
// Empty lengths share an endpoint with the preceding length.
pub(super) open spec fn edge(s:Seq<u8>,p:int,n:nat)->int {
    if n==0 {0} else {(first(s,p,n)+s[p+n-1] as int)*db::pow(16-n as int)}
}

proof fn edge_start(s:Seq<u8>,p:int,n:nat)
    requires 1<=n<=16,
    ensures edge(s,p,(n-1) as nat)==first(s,p,n)*db::pow(16-n as int),
{
    if n>1 {
        db::pow_bound(16-n as int);
        assert(edge(s,p,(n-1) as nat)==first(s,p,n)*db::pow(16-n as int)) by(nonlinear_arith)
            requires db::pow(17-n as int)==2*db::pow(16-n as int),
                first(s,p,n)==2*(first(s,p,(n-1) as nat)+s[p+n-2] as int);
    }
}

proof fn edges_ordered(s:Seq<u8>,p:int,lo:nat,hi:nat)
    requires lo<=hi<=16,
    ensures edge(s,p,lo)<=edge(s,p,hi),
    decreases hi-lo,
{
    if lo<hi {
        edges_ordered(s,p,lo,(hi-1) as nat);
        edge_start(s,p,hi);
        db::pow_bound(16-hi as int);
        assert(edge(s,p,(hi-1) as nat)<=edge(s,p,hi)) by(nonlinear_arith)
            requires edge(s,p,(hi-1) as nat)==first(s,p,hi)*db::pow(16-hi as int),
                edge(s,p,hi)==(first(s,p,hi)+s[p+hi-1] as int)*db::pow(16-hi as int),
                db::pow(16-hi as int)>0,s[p+hi-1]>=0;
    }
}

#[derive(Clone,Copy)]
pub(super) struct Ranges {
    pub(super) edges:[u16;16],
    pub(super) offsets:[u16;16],
    pub(super) end:u16,
    pub(super) ready:bool,
}
impl Ranges {
    pub(super) open spec fn valid(&self,s:Seq<u8>,h:Huff)->bool {
        self.ready ==> self.end as int==edge(s,h.base as int,16) &&
            forall|i:int|0<=i<16 ==> #[trigger] self.edges@[i] as int==edge(s,h.base as int,i as nat)
                && self.offsets@[i] as int==count(s,h.base as int,i as nat)
    }

    pub(super) fn empty()->(r:Self) ensures !r.ready, {
        Ranges{edges:[0u16;16],offsets:[0u16;16],end:0,ready:false}
    }

    pub(super) fn new(s:&[u8],h:Huff)->(r:Self)
        requires h.valid(s@),ensures r.valid(s@,h),
    {
        let mut edges=[0u16;16];
        let mut offsets=[0u16;16];
        let mut n=1usize;let mut f=0usize;let mut index=0usize;
        while n<16
            invariant h.valid(s@),1<=n<=16,f==first(s@,h.base as int,n as nat),
                index==count(s@,h.base as int,(n-1) as nat),index<=256,
                forall|i:int|0<=i<n ==> #[trigger] edges@[i]==edge(s@,h.base as int,i as nat)
                    && offsets@[i]==count(s@,h.base as int,i as nat),
            decreases 16-n,
        {
            let size=s[h.base+n-1] as usize;
            let scale=crate::jpeg_bits::power(16-n);
            proof {
                counts_monotone(s@,h.base as int,n as nat,16);
                db::pow_bound(n as int);
                powers_complement(n as int);
                assert(0<=(f as int+size)*scale<65536) by(nonlinear_arith)
                    requires f as int+size<db::pow(n as int),scale==db::pow(16-n as int),
                        db::pow(n as int)*db::pow(16-n as int)==65536,scale>0;
            }
            edges[n]=((f+size)*scale) as u16;
            index+=size;offsets[n]=index as u16;
            f=(f+size)*2;n+=1;
        }
        assert(n==16);
        assert(h.base as int+16<=s.len());
        assert(f as int+(s@[h.base+15] as int)<db::pow(16));
        let end=f+s[h.base+15] as usize;
        assert(end<65536);
        assert(end as int==edge(s@,h.base as int,16));
        let r=Ranges{edges,offsets,end:end as u16,ready:true};
        assert(r.end as int==edge(s@,h.base as int,16));
        assert forall|i:int|0<=i<16 implies #[trigger] r.edges@[i] as int==edge(s@,h.base as int,i as nat)
            && r.offsets@[i] as int==count(s@,h.base as int,i as nat) by {
            assert(edges@[i]==edge(s@,h.base as int,i as nat));
        };
        assert(r.valid(s@,h));
        r
    }
}

proof fn powers_complement(n:int)
    requires 0<=n<=16,
    ensures db::pow(n)*db::pow(16-n)==65536,
    decreases n,
{
    if n>0 {
        powers_complement(n-1);
        db::pow_bound(n-1);db::pow_bound(16-n);
        assert(db::pow(n)*db::pow(16-n)==65536) by(nonlinear_arith)
            requires db::pow(n)==2*db::pow(n-1),db::pow(17-n)==2*db::pow(16-n),
                db::pow(n-1)*db::pow(17-n)==65536;
    }
}

#[verifier::spinoff_prover]
proof fn wide_matches(s:Seq<u8>,b:Bits,h:Huff,w:usize,len:nat,n:nat)
    requires b.valid(s),h.valid(s),crate::jpeg_bits::field(s,b,16).is_some(),
        crate::jpeg_bits::field(s,b,16).unwrap().0==w,1<=n<=len<=17,
        edge(s,h.base as int,(len-1) as nat)<=w,
        len<=16 ==> w<edge(s,h.base as int,len),
    ensures {
        let p=h.base as int;
        let a=crate::jpeg_bits::field(s,b,(n-1) as nat).unwrap();
        symbol(s,a.1,p,n,a.0 as int,first(s,p,n),count(s,p,(n-1) as nat))==
            if len==17 {None} else {
                let selected=crate::jpeg_bits::field(s,b,len).unwrap();
                Some((s[p+16+count(s,p,(len-1) as nat)+selected.0-first(s,p,len)],selected.1))
            }
    },
    decreases len-n,
{
    use crate::jpeg_bits as jb;
    reveal_with_fuel(symbol,1);
    if n<=16 {
        let p=h.base as int;
        jb::prefix_digit_wide(s,b,(n-1) as nat,16);
        jb::high_prefix(s,b,n,16);
        reveal_with_fuel(jb::field,1);
        let prior=jb::field(s,b,(n-1) as nat).unwrap();
        let next=jb::one(s,prior.1).unwrap();
        let code=jb::field(s,b,n).unwrap();
        assert(code==((2*prior.0+next.0) as usize,next.1));
        jb::properties(s,b,(n-1) as nat);
        assert(code.0 as int==2*(prior.0 as int)+next.0);
        let scale=db::pow(16-n as int);
        db::pow_bound(16-n as int);
        let start=first(s,p,n);
        let stop=start+s[p+n-1] as int;
        let c=code.0 as int;
        edge_start(s,p,n);
        edges_ordered(s,p,(n-1) as nat,(len-1) as nat);
        quotient_remainder(w as int,scale);
        assert(start<=c) by(nonlinear_arith)
            requires start*scale<=w,w==c*scale+(w as int)%scale,0<scale,0<=w as int%scale<scale;
        if n<len {
            edges_ordered(s,p,n,(len-1) as nat);
            assert(stop<=c) by(nonlinear_arith)
                requires stop*scale<=w,w==c*scale+(w as int)%scale,0<scale,0<=w as int%scale<scale;
            assert(first(s,p,n+1)==2*stop);
            assert(count(s,p,n)==count(s,p,(n-1) as nat)+s[p+n-1] as int);
            wide_matches(s,b,h,w,len,n+1);
        } else {
            assert(c<stop) by(nonlinear_arith)
                requires w<stop*scale,w==c*scale+(w as int)%scale,0<scale,0<=w as int%scale;
        }
    }
}

// Reuse the leading eight bits and select the canonical interval with up
// to four comparisons when a complete lookahead word is available.
#[inline(never)]
fn decode_long(s:&[u8],b:Bits,h:Huff,ranges:&Ranges,w:usize,lookahead:Bits)->(r:Result<(u8,Bits),Error>)
    requires b.valid(s@),h.valid(s@),ranges.valid(s@,h),
        crate::jpeg_bits::field(s@,b,8)==Some((w,lookahead)),
    ensures r.is_ok()==symbol(s@,b,h.base as int,1,0,0,0).is_some(),
        r.is_ok() ==> r.unwrap()==symbol(s@,b,h.base as int,1,0,0,0).unwrap() && r.unwrap().1.valid(s@),
{
    use crate::jpeg_bits as jb;
    if ranges.ready {
        proof {jb::properties(s@,b,8);}
        if let Ok((low,tail))=jb::read_fast(s,lookahead,8) {
            let key=(w*256+low) as u32;
            proof {
                jb::join(s@,b,8,8);
                reveal_with_fuel(jb::field,1);
                assert(jb::field(s@,b,16).unwrap().0==key);
            }
            if key>=ranges.end as u32 {
                proof {wide_matches(s@,b,h,key as usize,17,1);}
                return Err(Error::Invalid);
            }
            let n=crate::webp_code_ranges::length(&ranges.edges,key);
            let shift=16-n;
            let code=(key as usize)>>shift;
            let edge=ranges.edges[n-1] as usize;
            let base=edge>>shift;
            proof {
                let scale=db::pow(shift as int);
                jb::shift_power(key as usize,shift);
                jb::shift_power(edge,shift);
                assert(code as int==key as int/scale && base as int==edge as int/scale);
                db::pow_bound(shift as int);
                edge_start(s@,h.base as int,n as nat);
                wide_matches(s@,b,h,key as usize,n as nat,1);
                jb::high_prefix(s@,b,n as nat,16);
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
                    edge as int,scale,first(s@,h.base as int,n as nat),0);
                vstd::arithmetic::div_mod::lemma_div_is_ordered(edge as int,key as int,scale);
                counts_monotone(s@,h.base as int,n as nat,16);
                let stop=first(s@,h.base as int,n as nat)+s@[h.base+n-1] as int;
                assert(key<stop*scale);
                quotient_remainder(key as int,scale as int);
                assert(code<stop) by(nonlinear_arith)
                    requires key<stop*scale,0<scale,
                        key as int==code as int*scale+(key as int)%scale,0<=key as int%scale;
                assert(h.base as int+16+ranges.offsets@[n-1]+(code-base)<s.len());
            }
            let value=s[h.base+16+ranges.offsets[n-1] as usize+(code-base)];
            let next=if n<=8 {jb::prefix_cursor(s,b,lookahead,n)}
                else {jb::prefix_cursor(s,lookahead,tail,n-8)};
            proof {
                if n>8 {jb::join(s@,b,8,(n-8) as nat);}
                jb::properties(s@,b,n as nat);
            }
            return Ok((value,next));
        }
    }
    decode(s,b,h)
}

#[inline(always)]
pub(super) fn decode_peeked(s:&[u8],b:Bits,h:Huff,table:&[u16;256],ranges:&Ranges,w:usize,lookahead:Bits)->(r:Result<(u8,Bits),Error>)
    requires b.valid(s@),h.valid(s@),ready(s@,h,table@),ranges.valid(s@,h),w<256,
        crate::jpeg_bits::field(s@,b,8)==Some((w,lookahead)),
    ensures r.is_ok()==symbol(s@,b,h.base as int,1,0,0,0).is_some(),
        r.is_ok() ==> r.unwrap()==symbol(s@,b,h.base as int,1,0,0,0).unwrap() && r.unwrap().1.valid(s@),
{
        let entry=table[w];
        if entry!=0{
            let n=(entry/256) as usize;let symbol=(entry%256) as u8;
            proof{
                assert(crate::jpeg_bits::field(s@,b,0)==Some((0usize,b))) by{reveal_with_fuel(crate::jpeg_bits::field,1);}
                assert(peek(s@,h.base as int,w as int,1,0,0,0)==Some((symbol,n as nat)));
                prefix_matches(s@,b,h,w,1,0,0,0);
                crate::jpeg_bits::prefix_exists(s@,b,n as nat,8);
                assert(crate::jpeg_huffman::symbol(s@,b,h.base as int,1,0,0,0)==Some((symbol,crate::jpeg_bits::field(s@,b,n as nat).unwrap().1)));
            }
            let next=crate::jpeg_bits::prefix_cursor(s,b,lookahead,n);
            proof { crate::jpeg_bits::properties(s@,b,n as nat); }
            return Ok((symbol,next));
        }
    decode_long(s,b,h,ranges,w,lookahead)
}

#[inline(always)]
pub(super) fn decode_fast(s:&[u8],b:Bits,h:Huff,table:&[u16;256],ranges:&Ranges)->(r:Result<(u8,Bits),Error>)
    requires b.valid(s@),h.valid(s@),ready(s@,h,table@),ranges.valid(s@,h),
    ensures r.is_ok()==symbol(s@,b,h.base as int,1,0,0,0).is_some(),
        r.is_ok() ==> r.unwrap()==symbol(s@,b,h.base as int,1,0,0,0).unwrap() && r.unwrap().1.valid(s@),
{
    if let Ok((w,lookahead))=crate::jpeg_bits::read_fast(s,b,8){
        return decode_peeked(s,b,h,table,ranges,w,lookahead);
    }
    decode(s,b,h)
}

}
