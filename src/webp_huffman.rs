// Canonical VP8L prefix codes, including the zero-bit single-symbol case.
use super::*;
pub(super) use crate::deflate_bits::*;
use crate::huffman_prefix as prefix;
use crate::webp_code_ranges as ranges;
verus! {
pub(super) open spec fn space(l:Seq<u8>,n:nat) -> int decreases n {
    if n==0 {1} else {2*space(l,(n-1) as nat)-number(l,n as int,2328)}
}
pub(super) open spec fn tree_ok(l:Seq<u8>,strict:bool) -> bool {
    &&& l.len()==2328
    &&& forall|i:int| 0<=i<2328 ==> l[i]<=15
    &&& forall|n:nat| 1<=n<=15 ==> #[trigger] space(l,n)>=0
    &&& space(l,15)==0 || (!strict && ((number(l,0,2328)==2327 && number(l,1,2328)==1)))
}

pub(super) open spec fn huff(l:Seq<u8>) -> HModel {
    HModel {lens:l,counts:Seq::new(16,|i:int| number(l,i,2328) as usize)}
}
#[derive(Clone,Copy)]
pub(super) struct Huff {pub lens:Ghost<Seq<u8>>,pub counts:[usize;16],pub offsets:[u16;16],pub limits:[u16;16],pub symbols:[u16;2328],pub short:[u16;256]}
// The rank is explicit so this uses the same stable bucket ordering as find.
fn ordered_symbol(offsets:&[usize;16],symbols:&[u16;2328],len:usize,rank:usize,
    Ghost(h):Ghost<HModel>,Ghost(counts):Ghost<Seq<usize>>) -> (v:u16)
    requires prefix::ordered(h,counts,offsets@,symbols@),1<=len<=15,rank<counts[len as int],
    ensures v<2328,v==ranked(h.lens,len as int,rank as int,0),
{
    symbols[offsets[len]+rank]
}
impl Huff {
    pub(super) open spec fn model(self) -> HModel {HModel {lens:self.lens@,counts:self.counts@}}
    pub(super) open spec fn valid(self) -> bool {
        &&& self.lens@.len()==2328
        &&& forall|i:int| 0<=i<16 ==> self.counts@[i]==number(self.lens@,i,2328)
        &&& forall|i:int| 1<=i<16 ==> self.offsets@[i] as int+self.counts@[i]<=2328
        &&& forall|i:int,r:int| 1<=i<16 && 0<=r<self.counts@[i] ==>
            #[trigger] self.symbols@[self.offsets@[i] as int+r]==ranked(self.lens@,i,r,0)
            && self.symbols@[self.offsets@[i] as int+r]<2328
        &&& if self.counts@[0]==2327 && self.counts@[1]==1 {
            1<=self.offsets@[0]<=2328 && self.offsets@[0] as int==1+ranked(self.lens@,1,0,0)
        } else {self.offsets@[0]==0}
        &&& ranges::valid(self.limits@,self.counts@)
        &&& prefix::valid(self.model(), self.short@, 2328)
    }
    pub(super) fn build(lens:[u8;2328],strict:bool,alphabet:usize) -> (r:Result<Self,Error>)
        requires alphabet<=2328,forall|k:int|alphabet<=k<2328 ==> lens@[k]==0,
        ensures r.is_ok() == tree_ok(lens@,strict),
            r.is_ok() ==> r.unwrap().valid() && r.unwrap().lens@==lens@ && r.unwrap().model()==huff(lens@),
    {
        let ghost eligible=tree_ok(lens@,strict);
        let mut counts=[0usize;16];let mut i=0usize;
        while i<alphabet
            invariant i<=alphabet<=2328,eligible==tree_ok(lens@,strict),
                forall|k:int|alphabet<=k<2328 ==> lens@[k]==0,
                forall|k:int| 0<=k<i ==> lens@[k]<=15,
                forall|j:int| 0<=j<16 ==> counts@[j]==number(lens@,j,i as nat),
            decreases alphabet-i,
        {
            let v=lens[i] as usize;if v>15 {return Err(Error::Invalid);}
            proof {number_bound(lens@,v as int,i as nat);}
            counts[v]=counts[v]+1;
            let ghost before=i;i=i+1;
            assert forall|j:int| 0<=j<16 implies counts@[j]==number(lens@,j,i as nat) by {reveal_with_fuel(number,1);};
        }
        proof{prefix::zero_tail(lens@,0,alphabet as nat,2328);number_bound(lens@,0,alphabet as nat);}
        counts[0]=counts[0]+2328-alphabet;
        assert forall|j:int|0<=j<16 implies counts@[j]==number(lens@,j,2328) by{prefix::zero_tail(lens@,j,alphabet as nat,2328);};
        assert forall|k:int|0<=k<2328 implies lens@[k]<=15 by{};
        let mut left=1usize;let mut n=1usize;
        let mut limits=[0u16;16];
        assert(0u32<<15u32==0) by(bit_vector);
        while n<=15
            invariant 1<=n<=16,left<=pow(n as int-1),left as int==space(lens@,(n-1) as nat),
                eligible==tree_ok(lens@,strict),
                limits@[0]==0,
                limits@[n-1] as u32==(((pow(n as int-1)-left) as u32)<<((16-n) as u32)),
                forall|j:int|1<=j<n ==> #[trigger] ranges::bucket(limits@,counts@,j),
                forall|k:int| 0<=k<2328 ==> lens@[k]<=15,
                forall|j:nat| 1<=j<n ==> #[trigger] space(lens@,j)>=0,
                forall|j:int| 0<=j<16 ==> counts@[j]==number(lens@,j,2328),
            decreases 16-n,
        {
            proof {pow_bound(n as int);}
            assert(eligible ==> space(lens@,n as nat)>=0);
            assert(space(lens@,n as nat)==2*(left as int)-counts@[n as int]) by {reveal_with_fuel(space,1);}
            let ghost used=(pow(n as int-1)-left) as u32;
            left=left*2;
            if counts[n]>left {return Err(Error::Invalid);}
            left-=counts[n];
            let shift=(15-n) as u32;
            let capacity=1u32<<(n as u32);
            proof {crate::bit_window::powers(n as u32);number_bound(lens@,n as int,2328);}
            let occupied=capacity-left as u32;
            assert(occupied==2*used+counts@[n as int]);
            proof {ranges::endpoints(used,counts[n as int] as u32,shift);}
            let ghost previous=limits@;
            limits[n]=(occupied<<shift) as u16;
            assert forall|j:int|1<=j<n implies #[trigger] ranges::bucket(limits@,counts@,j) by {assert(ranges::bucket(previous,counts@,j));};
            assert(ranges::bucket(limits@,counts@,n as int));
            n+=1;
        }
        // VP8L permits a single leaf, but no empty or incomplete multi-leaf tree.
        if left!=0 && (strict || !(counts[0]==2327 && counts[1]==1)) {return Err(Error::Invalid);}
        let (offsets,symbols)=prefix::order(&lens,&counts,alphabet);
        assert(counts@ =~= huff(lens@).counts);
        let short = if counts[0] == 2327 && counts[1] == 1 { [0u16; 256] } else {
            prefix::build(&counts, &offsets, &symbols, Ghost(huff(lens@)))
        };
        // The two compact arrays together fit in the former offset array,
        // including on 32-bit targets.
        let mut compact=[0u16;16];
        let mut i=1usize;
        while i<16
            invariant 1<=i<=16,forall|j:int|1<=j<i ==> compact@[j]==offsets@[j],
                forall|j:int|1<=j<16 ==> offsets@[j] as int+counts@[j]<=2328,
            decreases 16-i,
        {compact[i]=offsets[i] as u16;i+=1;}
        if counts[0]==2327 && counts[1]==1 {
            compact[0]=1+ordered_symbol(&offsets,&symbols,1,0,Ghost(huff(lens@)),Ghost(counts@));
        } else {compact[0]=0;}
        let out=Self {lens:Ghost(lens@),counts,offsets:compact,limits,symbols,short};
        assert(out.model()==huff(lens@)) by {assert(counts@==huff(lens@).counts);}
        Ok(out)
    }
    #[inline(always)]
    pub(super) fn find(&self,len:usize,rank:usize) -> (r:Result<usize,Error>)
        requires self.valid(),1<=len<=15,
        ensures r.is_ok()==(ranked(self.lens@,len as int,rank as int,0)>=0),
            r.is_ok() ==> r.unwrap()==ranked(self.lens@,len as int,rank as int,0),
            r.is_ok() ==> r.unwrap()<2328,
    {
        if rank>=self.counts[len] {
            proof {ranked_absent(self.lens@,len as int,rank as int,0);}
            return Err(Error::Invalid);
        }
        Ok(self.symbols[self.offsets[len] as usize+rank] as usize)
    }
}

impl Huff {
    #[inline(always)]
    fn read_canonical(&self,s:&[u8],bits:&mut Bits) -> (r:Result<usize,Error>)
        requires self.valid(),old(bits).valid(s@),
        ensures final(bits).valid(s@),final(bits).end==old(bits).end,
            final(bits).pos()>=old(bits).pos(),
            r.is_ok()==symbol(s@,old(bits).pos(),old(bits).end as int,self.model(),1,0,0).is_some(),
            r.is_ok() ==> (r.unwrap() as int,final(bits).pos())==symbol(s@,old(bits).pos(),old(bits).end as int,self.model(),1,0,0).unwrap(),
            r.is_ok() ==> r.unwrap()<2328 && final(bits).pos()>old(bits).pos(),
    {
        if bits.end-bits.at>=3 {return self.read_window(s,bits);}
        let mut n=1usize;let mut code=0usize;let mut first=0usize;
        while n<=15
            invariant 1<=n<=16,self.valid(),bits.valid(s@),bits.end==old(bits).end,
                bits.pos()==old(bits).pos()+n-1,
                code<pow(n as int-1),first<=4656*(pow(n as int-1)-1),
                symbol(s@,old(bits).pos(),old(bits).end as int,self.model(),1,0,0)
                    ==symbol(s@,bits.pos(),bits.end as int,self.model(),n as nat,code as int,first as int),
            decreases 16-n,
        {
            reveal_with_fuel(symbol,1);
            let b=bits.read(s,1)?;
            proof {pow_bound(n as int);number_bound(self.lens@,n as int,2328);}
            code=code*2+b;
            let count=self.counts[n];
            if code>=first && code-first<count {
                let found=self.find(n,code-first)?;
                return Ok(found);
            }
            first=(first+count)*2;n=n+1;
        }
        reveal_with_fuel(symbol,1);
        Err(Error::Invalid)
    }
    #[inline(always)]
    fn read_window(&self,s:&[u8],bits:&mut Bits) -> (r:Result<usize,Error>)
        requires self.valid(),old(bits).valid(s@),old(bits).end-old(bits).at>=3,
        ensures final(bits).valid(s@),final(bits).end==old(bits).end,final(bits).pos()>=old(bits).pos(),
            r.is_ok()==symbol(s@,old(bits).pos(),old(bits).end as int,self.model(),1,0,0).is_some(),
            r.is_ok() ==> (r.unwrap() as int,final(bits).pos())==symbol(s@,old(bits).pos(),old(bits).end as int,self.model(),1,0,0).unwrap(),
            r.is_ok() ==> r.unwrap()<2328 && final(bits).pos()>old(bits).pos(),
    {
        let at=bits.at;let skip=bits.bit;
        let look=crate::bit_window::read(s,at,skip,16,false);
        proof {crate::bit_window::model(s@,at as int,skip as u32,16,false);}
        let (found,len)=self.lookup(look,Ghost((s@,at,skip,bits.end)))?;
        let next=skip+len;
        proof {quotient_remainder(next as int,8);}
        bits.at=at+next/8;
        bits.bit=next%8;
        Ok(found)
    }

    #[inline(always)]
    pub(super) fn lookup(&self,look:usize,Ghost(input):Ghost<(Seq<u8>,usize,usize,usize)>)
        -> (r:Result<(usize,usize),Error>)
        requires self.valid(),input.1 as int+3<=input.3<=input.0.len(),input.2<8,look<65536,
            look as u32==crate::bit_window::extract(crate::bit_window::word(
                input.0[input.1 as int],input.0[input.1+1],input.0[input.1+2],false),input.2 as u32,16,false),
        ensures ({
            let p=8*input.1+input.2;
            let expected=symbol(input.0,p,input.3 as int,self.model(),1,0,0);
            &&& r.is_ok()==expected.is_some()
            &&& r.is_ok() ==> (r.unwrap().0 as int,p+r.unwrap().1)==expected.unwrap()
                && 1<=r.unwrap().1<=15 && r.unwrap().0<2328
        }),
    {
        let ghost (s,at,skip,end)=input;
        let index=look&255;proof{assert(index<256) by(bit_vector) requires index==look&255;}let entry=self.short[index];
        if entry!=0{
            let length=(entry/4096) as usize;let found=(entry%4096) as usize;
            proof{
                assert(index<256) by(bit_vector) requires index==look&255;
                assert(index as u32==(look as u32)&255) by(bit_vector) requires look<65536,index==look&255;
                prefix::short_matches(s,at,skip,end,self.model(),index,1,0,0);
            }
            return Ok((found,length));
        }
        let key=ranges::key(look);
        let len=ranges::length(&self.limits,key);
        proof {ranges::matches(s,at,skip,end,self.model(),self.limits@,look as u32,len,1);}
        assert(key>>15u32==0) by(bit_vector) requires key<32768;
        let ghost first=self.limits@[0] as u32;
        assert(first>>14u32==0) by(bit_vector) requires first==0;
        assert((look as u32) as u16==look as u16) by(bit_vector) requires look<65536;
        if len==16 {return Err(Error::Invalid);}
        assert(ranges::bucket(self.limits@,self.counts@,len as int));
        let shift=(15-len) as u32;
        let lo=self.limits[len-1] as u32;
        let ghost hi=self.limits[len as int] as u32;
        assert(lo>>shift<=key>>shift && key>>shift<hi>>shift) by(bit_vector)
            requires shift<15,lo<=key<hi,(hi>>shift)<<shift==hi;
        let rank=((key>>shift)-(lo>>shift)) as usize;
        let found=self.find(len,rank)?;
        Ok((found,len))
    }

}
#[verifier::opaque]
pub(super) open spec fn decode(s:Seq<u8>,p:int,end:int,h:HModel) -> Option<(int,int)> {
    if h.counts[0]==2327 && h.counts[1]==1 {
        let k=ranked(h.lens,1,0,0);if k<0 {None} else {Some((k,p))}
    } else {symbol(s,p,end,h,1,0,0)}
}
impl Huff {
    #[inline(always)]
    pub(super) fn read(&self,s:&[u8],bits:&mut Bits) -> (r:Result<usize,Error>)
        requires self.valid(),old(bits).valid(s@),
        ensures final(bits).valid(s@),final(bits).end==old(bits).end,final(bits).pos()>=old(bits).pos(),
            r.is_ok()==decode(s@,old(bits).pos(),old(bits).end as int,self.model()).is_some(),
            r.is_ok() ==> (r.unwrap() as int,final(bits).pos())==decode(s@,old(bits).pos(),old(bits).end as int,self.model()).unwrap(),
            r.is_ok() ==> r.unwrap()<2328,
    {
        reveal(decode);
        if self.offsets[0]!=0 {Ok(self.offsets[0] as usize-1)} else {self.read_canonical(s,bits)}
    }
}
}
