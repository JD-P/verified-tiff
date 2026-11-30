//! Eight-bit lookahead for low-bit-first canonical Huffman streams.
use super::*;
use crate::deflate_bits::*;
verus! {

#[verifier::opaque]
pub(super) open spec fn short_symbol(h:HModel,w:int,n:nat,code:int,first:int)->Option<(int,nat)> decreases 9-n{
    if n==0 || n>8{None}else{
        let c=2*code+(w/pow(n as int-1))%2;let count=h.counts[n as int] as int;
        if first<=c<first+count{let k=ranked(h.lens,n as int,c-first,0);if k<0{None}else{Some((k,n))}}
        else{short_symbol(h,w,n+1,c,2*(first+count))}
    }
}

pub(super) open spec fn valid(h:HModel, table:Seq<u16>, alphabet:int) -> bool {
    forall|w:int| 0<=w<256 && table[w]!=0 ==> {
        let entry=table[w] as int;
        1<=entry/4096<=8 && entry%4096<alphabet
            && short_symbol(h,w,1,0,0)==Some((entry%4096,(entry/4096) as nat))
    }
}

// Count code lengths below a bucket. Used only to prove cache capacity.
spec fn below(l:Seq<u8>,v:int,n:nat) -> int decreases n {
    if n==0 {0} else {below(l,v,(n-1) as nat)+if l[n as int-1]<v {1int} else {0int}}
}
proof fn below_step(l:Seq<u8>,v:int,n:nat)
    requires n<=l.len(),v>=0,
    ensures 0<=below(l,v,n)<=n,below(l,0,n)==0,
        below(l,v+1,n)==below(l,v,n)+number(l,v,n),
        below(l,v,n)+number(l,v,n)<=n,
    decreases n,
{ if n>0 {below_step(l,v,(n-1) as nat);} }
// The i-th symbol is the symbol with its count of earlier peers as rank.
proof fn ranked_at(l:Seq<u8>,v:int,i:nat,start:nat)
    requires start<=i<l.len(),l[i as int]==v,
    ensures ranked(l,v,number(l,v,i)-number(l,v,start),start)==i,
    decreases i-start,
{
    if start<i {ranked_at(l,v,i,start+1);number_monotone(l,v,start+1,i);}
    reveal_with_fuel(ranked,1);reveal_with_fuel(number,1);
}
pub(super) proof fn zero_tail(l:Seq<u8>,v:int,n:nat,end:nat)
    requires n<=end<=l.len(),forall|k:int|n<=k<end ==> l[k]==0,
    ensures number(l,v,end)==number(l,v,n)+if v==0{end-n}else{0int},
    decreases end-n,
{
    if end>n{zero_tail(l,v,n,(end-1) as nat);reveal_with_fuel(number,1);}
}
/// Bucket offsets followed by a single stable pass over the active alphabet.
pub(super) fn order<const N:usize>(lens:&[u8;N], counts:&[usize;16], alphabet:usize) -> (out:([usize;16],[u16;N]))
    requires alphabet<=N<=4096, forall|i:int|0<=i<alphabet ==> lens@[i]<=15,
        forall|i:int|alphabet<=i<N ==> lens@[i]==0,
        forall|i:int|0<=i<16 ==> counts@[i]==number(lens@,i,N as nat),
    ensures forall|i:int|1<=i<16 ==> out.0@[i] as int+counts@[i]<=N,
        forall|i:int,r:int|1<=i<16 && 0<=r<counts@[i] ==>
            #[trigger] out.1@[out.0@[i] as int+r]==ranked(lens@,i,r,0) && out.1@[out.0@[i] as int+r]<N,
{
    let mut offsets = [0usize;16];
    let mut base = counts[0];
    let mut len = 1usize;
    proof {below_step(lens@,0,N as nat);}
    while len < 16
        invariant 1<=len<=16, base==below(lens@,len as int,N as nat), base<=N<=4096,
            forall|i:int|0<=i<16 ==> counts@[i]==number(lens@,i,N as nat),
            forall|i:int|1<=i<len ==> offsets@[i] as int+counts@[i]<=base,
            forall|i:int,j:int|1<=i<j<len ==> offsets@[i] as int+counts@[i]<=offsets@[j],
        decreases 16-len,
    {
        proof {below_step(lens@,len as int,N as nat);}
        offsets[len] = base;
        base += counts[len];
        len += 1;
    }
    let mut used = [0usize;16];
    let mut symbols = [0u16;N];
    let mut i = 0usize;
    while i < alphabet
        invariant i<=alphabet<=N<=4096, forall|j:int|0<=j<alphabet ==> lens@[j]<=15,
            forall|j:int|alphabet<=j<N ==> lens@[j]==0,
            forall|j:int|1<=j<16 ==> offsets@[j] as int+counts@[j]<=N,
            forall|j:int,k:int|1<=j<k<16 ==> offsets@[j] as int+counts@[j]<=offsets@[k],
            forall|j:int|1<=j<16 ==> counts@[j]==number(lens@,j,N as nat)
                && used@[j]==number(lens@,j,i as nat) && used@[j]<=counts@[j],
            forall|j:int,r:int|1<=j<16 && 0<=r<used@[j] ==>
                #[trigger] symbols@[offsets@[j] as int+r]==ranked(lens@,j,r,0) && symbols@[offsets@[j] as int+r]<N,
        decreases alphabet-i,
    {
        let len = lens[i] as usize;
        if len != 0 {
            proof {
                number_monotone(lens@,len as int,(i+1) as nat,N as nat);
                reveal_with_fuel(number,1);
                ranked_at(lens@,len as int,i as nat,0);
            }
            let rank = used[len];
            let slot = offsets[len]+rank;
            assert forall|j:int|1<=j<16 implies slot>=#[trigger] offsets@[j] as int+used@[j] || slot<offsets@[j] by {
                if j<len {assert(offsets@[j] as int+counts@[j]<=offsets@[len as int]);}
                if j>len {assert(offsets@[len as int] as int+counts@[len as int]<=offsets@[j]);}
            }
            symbols[slot] = i as u16;
            used[len] += 1;
        }
        i += 1;
        assert forall|j:int|1<=j<16 implies used@[j]==number(lens@,j,i as nat) by {reveal_with_fuel(number,1);}
    }
    assert forall|j:int|1<=j<16 implies used@[j]==counts@[j] by {zero_tail(lens@,j,alphabet as nat,N as nat);}
    (offsets,symbols)
}

pub(super) open spec fn ordered(h:HModel, counts:Seq<usize>, offsets:Seq<usize>, symbols:Seq<u16>) -> bool {
    &&& counts==h.counts && symbols.len()<=4096
    &&& forall|i:int| 1<=i<16 ==> offsets[i] as int+counts[i]<=symbols.len()
    &&& forall|i:int,r:int| 1<=i<16 && 0<=r<counts[i] ==>
        #[trigger] symbols[offsets[i] as int+r]==ranked(h.lens,i,r,0) && symbols[offsets[i] as int+r]<symbols.len()
}

pub(super) fn build(counts:&[usize;16], offsets:&[usize;16], symbols:&[u16], Ghost(h):Ghost<HModel>) -> (table:[u16;256])
    requires ordered(h,counts@,offsets@,symbols@),
    ensures valid(h,table@,symbols.len() as int),
{
    let mut table=[0u16;256];
    let mut w=0usize;
    while w<256
        invariant ordered(h,counts@,offsets@,symbols@), w<=256, valid(h,table@,symbols.len() as int),
        decreases 256-w,
    {
        let mut n=1usize;
        let mut code=0usize;
        let mut first=0usize;
        while n<=8
            invariant ordered(h,counts@,offsets@,symbols@),1<=n<=9,w<256,code<pow(n as int-1),first<=8192*(pow(n as int-1)-1),
                valid(h,table@,symbols.len() as int),
                short_symbol(h,w as int,1,0,0)==short_symbol(h,w as int,n as nat,code as int,first as int),
            decreases 9-n,
        {
            reveal_with_fuel(short_symbol,1);
            let bit=(w>>(n-1))&1;
            proof {
                crate::jpeg_bits::shift_power(w,(n-1) as usize);
                assert(bit==(w>>((n-1) as usize))%2) by(bit_vector) requires bit==(w>>((n-1) as usize))&1;
                pow_bound(n as int);
            }
            let candidate=2*code+bit;
            let count=counts[n];
            assert(offsets@[n as int] as int+count <= symbols.len());
            if candidate>=first && candidate-first<count {
                let rank=candidate-first;
                let found=symbols[offsets[n]+rank] as usize;
                let entry=n*4096+found;
                proof {vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(entry as int,4096,n as int,found as int);}
                table[w]=entry as u16;
                break;
            }
            code=candidate;
            first=2*(first+count);
            n+=1;
        }
        w+=1;
    }
    table
}

pub(super) fn build_four(counts:&[usize;16], offsets:&[usize;16], symbols:&[u16], Ghost(h):Ghost<HModel>) -> (cache:[u16;256])
    requires ordered(h,counts@,offsets@,symbols@),
    ensures valid(h,cache@,symbols.len() as int),
{
    let mut cache=[0u16;256];
    let mut w=0usize;
    while w<16
        invariant ordered(h,counts@,offsets@,symbols@), w<=16, valid(h,cache@,symbols.len() as int),
            forall|j:int|0<=j<256 ==> cache@[j]/4096<=4,
        decreases 16-w,
    {
        let mut n=1usize;
        let mut code=0usize;
        let mut first=0usize;
        while n<=4
            invariant ordered(h,counts@,offsets@,symbols@),1<=n<=5,w<256,code<pow(n as int-1),first<=8192*(pow(n as int-1)-1),
                valid(h,cache@,symbols.len() as int),
                forall|j:int|0<=j<256 ==> cache@[j]/4096<=4,
                short_symbol(h,w as int,1,0,0)==short_symbol(h,w as int,n as nat,code as int,first as int),
            decreases 5-n,
        {
            reveal_with_fuel(short_symbol,1);
            let bit=(w>>(n-1))&1;
            proof {
                crate::jpeg_bits::shift_power(w,(n-1) as usize);
                assert(bit==(w>>((n-1) as usize))%2) by(bit_vector) requires bit==(w>>((n-1) as usize))&1;
                pow_bound(n as int);
            }
            let candidate=2*code+bit;
            let count=counts[n];
            assert(offsets@[n as int] as int+count <= symbols.len());
            if candidate>=first && candidate-first<count {
                let rank=candidate-first;
                let found=symbols[offsets[n]+rank] as usize;
                let entry=n*4096+found;
                proof {vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(entry as int,4096,n as int,found as int);}
                cache[w]=entry as u16;
                break;
            }
            code=candidate;
            first=2*(first+count);
            n+=1;
        }
        w+=1;
    }
    let mut i=16usize;
    while i<256
        invariant 16<=i<=256,valid(h,cache@,symbols.len() as int),
            forall|j:int|0<=j<256 ==> cache@[j]/4096<=4,
        decreases 256-i,
    {
        let j=i%16;let entry=cache[j];
        if entry!=0{proof{short_same_low(h,i,j,1,0,0);}}
        cache[i]=entry;i+=1;
    }
    cache
}

pub(super) proof fn short_matches(s:Seq<u8>,at:usize,skip:usize,end:usize,h:HModel,w:usize,n:nat,code:int,first:int)
    requires at as int+3<=end<=s.len(),skip<8,w<256,1<=n<=9,
        w as u32==crate::bit_window::extract(crate::bit_window::word(s[at as int],s[at as int+1],s[at as int+2],false),skip as u32,16,false)&255,
    ensures short_symbol(h,w as int,n,code,first).is_some() ==> {
        let result=short_symbol(h,w as int,n,code,first).unwrap();
        symbol(s,at as int*8+skip+n-1,end as int,h,n,code,first)==Some((result.0,at as int*8+skip+result.1))
    },decreases 9-n,
{
    reveal_with_fuel(short_symbol,1);
    if n<=8{
        crate::bit_window::digit(s,at as int,skip as u32,16,(n-1) as u32);
        let look=crate::bit_window::extract(crate::bit_window::word(s[at as int],s[at as int+1],s[at as int+2],false),skip as u32,16,false);
        let shift=(n-1) as u32;
        assert(((look>>shift)&1)==(((look&255)>>shift)&1)) by(bit_vector) requires shift<8;
        crate::jpeg_bits::shift_power(w,(n-1) as usize);
        assert(((w as u32>>shift)&1) as usize==(w>>(shift as usize))%2) by(bit_vector) requires w<256,shift<8;
        reveal_with_fuel(symbol,1);let c=2*code+(w as int/pow(n as int-1))%2;let count=h.counts[n as int] as int;
        if !(first<=c<first+count){short_matches(s,at,skip,end,h,w,n+1,c,2*(first+count));}
    }
}

pub(super) proof fn short_depth(h:HModel,w:int,n:nat,code:int,first:int)
    requires 1<=n<=9,
    ensures short_symbol(h,w,n,code,first).is_some() ==> n<=short_symbol(h,w,n,code,first).unwrap().1<=8,
    decreases 9-n,
{
    reveal_with_fuel(short_symbol,1);
    if n<=8{
        let c=2*code+(w/pow(n as int-1))%2;let count=h.counts[n as int] as int;
        if !(first<=c<first+count){short_depth(h,w,n+1,c,2*(first+count));}
    }
}
pub(super) proof fn short_same_low(h:HModel,w:usize,v:usize,n:nat,code:int,first:int)
    requires w<256,v<256,w%16==v%16,1<=n<=5,
        short_symbol(h,v as int,n,code,first).is_some(),
        short_symbol(h,v as int,n,code,first).unwrap().1<=4,
    ensures short_symbol(h,w as int,n,code,first)==short_symbol(h,v as int,n,code,first),
    decreases 5-n,
{
    short_depth(h,v as int,n,code,first);
    if n<=4{
        crate::jpeg_bits::shift_power(w,(n-1) as usize);
        crate::jpeg_bits::shift_power(v,(n-1) as usize);
        let shift=(n-1) as usize;
        assert((w>>shift)%2==(v>>shift)%2) by(bit_vector)
            requires w<256,v<256,w%16==v%16,shift<4;
        assert((w as int/pow(n as int-1))%2==(v as int/pow(n as int-1))%2);
        reveal_with_fuel(short_symbol,1);
        let c=2*code+(v as int/pow(n as int-1))%2;let count=h.counts[n as int] as int;
        if !(first<=c<first+count){short_same_low(h,w,v,n+1,c,2*(first+count));}
    }
}

}
