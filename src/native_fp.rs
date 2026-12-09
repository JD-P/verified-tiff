//! TIFF floating Predictor 3: byte accumulation followed by significance-plane
//! unshuffle. IEEE values, including NaN payloads, remain uninterpreted bits.
use super::*;
use crate::native_samples as ns;
verus! {
pub open spec fn valid(s:Seq<u8>,row:usize,ch:usize,bytes:usize) -> bool {
    (bytes==2 || bytes==3 || bytes==4 || bytes==8) && 0<ch<=64 && row>0 && row as int%(ch as int*bytes)==0 && (s.len() as int)%(row as int)==0
}
pub open spec fn source_index(row:usize,bytes:usize,out_le:bool,k:int) -> int {
    let local=k%(row as int);
    k/(row as int)*row + (if out_le {bytes as int-1-local%(bytes as int)} else {local%(bytes as int)})*(row as int/(bytes as int))+local/(bytes as int)
}
pub closed spec fn decoded(s:Seq<u8>,row:usize,ch:usize,bytes:usize,out_le:bool,k:int) -> u8 {
    ns::converted(s,row,ch,1,true,true,true,source_index(row,bytes,out_le,k))
}
proof fn layout(row:int,ch:int,bytes:int,len:int)
    requires row>0,0<ch<=64,bytes==2 || bytes==3 || bytes==4 || bytes==8,row%(ch*bytes)==0,len%row==0,
    ensures row%bytes==0,row%ch==0,row/bytes>0,
{
    quotient_remainder(row,ch*bytes);
    let q=row/(ch*bytes);
    assert(row==bytes*(q*ch)) by(nonlinear_arith) requires row==(ch*bytes)*q;
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(row,bytes,q*ch,0);
    assert(row==ch*(q*bytes)) by(nonlinear_arith) requires row==(ch*bytes)*q;
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(row,ch,q*bytes,0);
    assert(row/bytes>0) by(nonlinear_arith) requires row>0,row%bytes==0,bytes>0;
}
proof fn index_bound(row:usize,bytes:usize,out_le:bool,k:int,len:int)
    requires 0<row,row as int%(bytes as int)==0,bytes==2 || bytes==3 || bytes==4 || bytes==8,len%(row as int)==0,0<=k<len,
    ensures 0<=source_index(row,bytes,out_le,k)<len,
{
    let local=k%(row as int);let samples=row as int/(bytes as int);
    quotient_remainder(k,row as int);quotient_remainder(local,bytes as int);quotient_remainder(row as int,bytes as int);quotient_remainder(len,row as int);
    assert(0<=local/(bytes as int)<samples) by(nonlinear_arith) requires 0<=local<row,bytes>0,row as int==bytes*samples,local==bytes*(local/(bytes as int))+local%(bytes as int),0<=local%(bytes as int)<bytes;
    let plane=if out_le {bytes as int-1-local%(bytes as int)}else{local%(bytes as int)};
    assert(0<=plane*samples+local/(bytes as int)<row) by(nonlinear_arith)
        requires 0<=plane<bytes,samples>0,0<=local/(bytes as int)<samples,row as int==bytes*samples;
    let q=k/(row as int);let total=len/(row as int);let rem=k%(row as int);
    assert(len==row*total);
    assert(q<total) by(nonlinear_arith) requires k==row*q+rem,len==row*total,0<=rem<row,0<=k<len,row>0;
    assert(q*row+row<=len) by(nonlinear_arith) requires q<total,row>0,len==row*total;

}
pub open spec fn destination_index(row:usize,bytes:usize,out_le:bool,p:int) -> int {
    let local=p%(row as int);
    let samples=row as int/(bytes as int);
    let plane=local/samples;
    let sample=local%samples;
    p/(row as int)*row + sample*bytes + if out_le {bytes as int-1-plane} else {plane}
}
proof fn destination_roundtrip(row:usize,bytes:usize,out_le:bool,p:int,len:int)
    requires 0<row,row as int%(bytes as int)==0,bytes==2 || bytes==3 || bytes==4 || bytes==8,
        len%(row as int)==0,0<=p<len,
    ensures 0<=destination_index(row,bytes,out_le,p)<len,
        source_index(row,bytes,out_le,destination_index(row,bytes,out_le,p))==p,
{
    let local=p%(row as int);let base=p/(row as int)*row;let samples=row as int/(bytes as int);
    let plane=local/samples;let sample=local%samples;
    quotient_remainder(p,row as int);quotient_remainder(row as int,bytes as int);
    quotient_remainder(local,samples);quotient_remainder(len,row as int);
    assert(row as int==bytes*samples);
    assert(samples>0);
    assert(0<=plane<bytes) by(nonlinear_arith)
        requires 0<=local<row,row as int==bytes*samples,samples>0,
            local==samples*plane+sample,0<=sample<samples;
    let byte=if out_le {bytes as int-1-plane}else{plane};
    let target=base+sample*bytes+byte;
    assert(0<=sample*bytes+byte<row) by(nonlinear_arith)
        requires 0<=sample<samples,0<=byte<bytes,row as int==bytes*samples;
    let row_number=p/(row as int);let rows=len/(row as int);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(p,row as int);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(len,row as int);
    assert(p==(row as int)*row_number+local);
    assert(len==(row as int)*rows);
    assert(row_number<rows) by(nonlinear_arith)
        requires p==(row as int)*row_number+local,len==(row as int)*rows,
            0<=local<(row as int),0<=p<len,row>0;
    assert(target==row_number*(row as int)+(sample*(bytes as int)+byte));
    assert(0<=target<len) by(nonlinear_arith)
        requires 0<=sample*(bytes as int)+byte<(row as int),0<=row_number<rows,row>0,
            target==row_number*(row as int)+(sample*(bytes as int)+byte),len==(row as int)*rows;
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(target,row as int,row_number,sample*bytes+byte);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(sample*bytes+byte,bytes as int,sample,byte);
    let source_plane=if out_le {bytes as int-1-byte}else{byte};
    assert(source_plane==plane);
    assert(source_index(row,bytes,out_le,target)==base+plane*samples+sample);
    assert(base==row_number*(row as int));
    assert(p==base+local) by(nonlinear_arith)
        requires p==(row as int)*row_number+local,base==row_number*(row as int);
    assert(base+plane*samples+sample==p) by(nonlinear_arith)
        requires p==base+local,local==plane*samples+sample;
}
proof fn source_roundtrip(row:usize,bytes:usize,out_le:bool,k:int,len:int)
    requires 0<row,row as int%(bytes as int)==0,bytes==2 || bytes==3 || bytes==4 || bytes==8,
        len%(row as int)==0,0<=k<len,
    ensures 0<=source_index(row,bytes,out_le,k)<len,
        destination_index(row,bytes,out_le,source_index(row,bytes,out_le,k))==k,
{
    index_bound(row,bytes,out_le,k,len);
    let local=k%(row as int);let base=k/(row as int)*row;let samples=row as int/(bytes as int);
    let sample=local/(bytes as int);let byte=local%(bytes as int);
    let plane=if out_le {bytes as int-1-byte}else{byte};
    let source=base+plane*samples+sample;
    quotient_remainder(k,row as int);quotient_remainder(row as int,bytes as int);
    quotient_remainder(local,bytes as int);quotient_remainder(source,row as int);
    assert(row as int==bytes*samples && samples>0);
    assert(0<=sample<samples) by(nonlinear_arith)
        requires 0<=local<row,row as int==bytes*samples,local==bytes*sample+byte,
            0<=byte<bytes,bytes>0;
    assert(0<=plane<bytes);
    assert(0<=plane*samples+sample<row) by(nonlinear_arith)
        requires 0<=plane<bytes,0<=sample<samples,row as int==bytes*samples,samples>0;
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(source,row as int,k/(row as int),plane*samples+sample);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(plane*samples+sample,samples,plane,sample);
    let target_byte=if out_le {bytes as int-1-plane}else{plane};
    assert(target_byte==byte);
    assert(destination_index(row,bytes,out_le,source)==base+sample*bytes+byte);
    assert(base+sample*bytes+byte==k) by(nonlinear_arith)
        requires k==base+local,local==sample*bytes+byte;
}
proof fn next_counter(n:int,m:int,c:int)
    requires n>=0,m>0,c==n%m,
    ensures (n+1)%m==if c+1==m {0int}else{c+1},
{
    quotient_remainder(n,m);
    if c+1==m {
        assert(n+1==(n/m+1)*m) by(nonlinear_arith) requires n==m*(n/m)+c,c+1==m;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(n+1,m,n/m+1,0);
    }else {
        assert(n+1==(n/m)*m+(c+1)) by(nonlinear_arith) requires n==m*(n/m)+c;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(n+1,m,n/m,c+1);
    }
}
proof fn recent_channel_distinct(j:int,p:int,ch:int,channel:int)
    requires 0<=j<p,p-ch<j,ch>0,p%ch==channel,
    ensures j%ch!=channel,
{
    quotient_remainder(j,ch);quotient_remainder(p,ch);
    if j%ch==channel {
        assert(j==ch*(j/ch)+channel);
        assert(p==ch*(p/ch)+channel);
        assert(j/ch<p/ch) by(nonlinear_arith)
            requires j<p,j==ch*(j/ch)+channel,p==ch*(p/ch)+channel,ch>0;
        assert(j<=p-ch) by(nonlinear_arith)
            requires j/ch<p/ch,j==ch*(j/ch)+channel,p==ch*(p/ch)+channel,ch>0;
        assert(false);
    }
}

/// Accumulate Predictor 3 bytes and scatter them to native sample order in a
/// single initialized-output pass.  This is extensionally the same transform
/// as `decode`, without its full-size intermediate image.
#[inline(always)]
pub fn decode_fused(raw:&[u8],row:usize,ch:usize,bytes:usize,out_le:bool,out:&mut[u8]) -> (r:Result<(),Error>)
    ensures r.is_ok()==(valid(raw@,row,ch,bytes) && old(out).len()>=raw.len()),
        final(out).len()==old(out).len(),
        r.is_ok() ==> forall|k:int| 0<=k<raw.len() ==> final(out)@[k]==decoded(raw@,row,ch,bytes,out_le,k),
        forall|k:int| raw.len()<=k<old(out).len() ==> final(out)@[k]==old(out)@[k],
{
    if (bytes!=2 && bytes!=3 && bytes!=4 && bytes!=8)||ch==0||ch>64||row==0{return Err(Error::Unsupported);}
    if row%(ch*bytes)!=0||raw.len()%row!=0{return Err(Error::Invalid);}
    if out.len()<raw.len(){return Err(Error::OutputTooSmall);}
    proof{layout(row as int,ch as int,bytes as int,raw.len() as int);}
    let samples=row/bytes;
    proof{
        quotient_remainder(row as int,bytes as int);
        quotient_remainder(row as int,(ch*bytes) as int);
        let groups=row as int/((ch*bytes) as int);
        assert(groups>0) by(nonlinear_arith)
            requires row>0,ch>0,bytes>0,row as int==(ch*bytes)*groups;
        assert(row==bytes*samples) by(nonlinear_arith)
            requires row as int==bytes as int*(row as int/(bytes as int)),samples==row/bytes;
        assert(samples as int==(ch as int)*groups) by(nonlinear_arith)
            requires row as int==(ch*bytes)*groups,row==bytes*samples,bytes>0;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(samples as int,ch as int,groups,0);
        assert(samples>=ch) by(nonlinear_arith) requires groups>0,ch>0,samples as int==(ch as int)*groups;
    }
    let mut base=0usize;
    while base<raw.len()
        invariant valid(raw@,row,ch,bytes),row%ch==0,row%bytes==0,
            samples==row/bytes,row==bytes*samples,samples>=ch,samples%ch==0,
            base<=raw.len(),base%row==0,out.len()==old(out).len(),out.len()>=raw.len(),
            forall|q:int|0<=q<base ==> out@[destination_index(row,bytes,out_le,q)]==ns::converted(raw@,row,ch,1,true,true,true,q),
            forall|k:int|raw.len()<=k<out.len() ==> out@[k]==old(out)@[k],
        decreases raw.len()-base,
    {
        proof{
            quotient_remainder(base as int,row as int);quotient_remainder(raw.len() as int,row as int);
            quotient_remainder(row as int,bytes as int);quotient_remainder(samples as int,ch as int);
            assert(base+row<=raw.len()) by(nonlinear_arith)
                requires base<raw.len(),row>0,base as int==row as int*(base as int/(row as int)),
                    raw.len() as int==row as int*(raw.len() as int/(row as int));
        }
        let mut previous=[0u8;64];let mut plane=0usize;let mut p=base;
        while plane<bytes
            invariant valid(raw@,row,ch,bytes),row%ch==0,row%bytes==0,
                samples==row/bytes,row==bytes*samples,samples>=ch,samples%ch==0,
                base%row==0,base+row<=raw.len(),plane<=bytes,p==base+plane*samples,
                out.len()==old(out).len(),out.len()>=raw.len(),
                forall|q:int|0<=q<p ==> out@[destination_index(row,bytes,out_le,q)]==ns::converted(raw@,row,ch,1,true,true,true,q),
                forall|k:int|raw.len()<=k<out.len() ==> out@[k]==old(out)@[k],
                forall|j:int|base<=j<p && p as int-ch<=j ==> previous@[j%(ch as int)]==ns::sample(raw@,row,ch,1,true,true,j),
            decreases bytes-plane,
        {
            let mut sample=0usize;let mut channel=0usize;
            while sample<samples
                invariant valid(raw@,row,ch,bytes),row%ch==0,row%bytes==0,
                    samples==row/bytes,row==bytes*samples,samples>=ch,samples%ch==0,
                    base%row==0,base+row<=raw.len(),plane<bytes,sample<=samples,
                    p==base+plane*samples+sample,channel==sample%ch,channel<ch,
                    out.len()==old(out).len(),out.len()>=raw.len(),
                    forall|q:int|0<=q<p ==> out@[destination_index(row,bytes,out_le,q)]==ns::converted(raw@,row,ch,1,true,true,true,q),
                    forall|k:int|raw.len()<=k<out.len() ==> out@[k]==old(out)@[k],
                    forall|j:int|base<=j<p && p as int-ch<=j ==> previous@[j%(ch as int)]==ns::sample(raw@,row,ch,1,true,true,j),
                decreases samples-sample,
            {
                assert((p as int)<(base as int+row as int)) by(nonlinear_arith)
                    requires p==base+plane*samples+sample,plane<bytes,sample<samples,row==bytes*samples;
                assert(p<base+row<=raw.len());
                let first=plane==0&&sample<ch;let a=raw[p];let b=if first{0u8}else{previous[channel]};
                proof{
                    quotient_remainder(p as int,row as int);quotient_remainder(p as int,ch as int);
                    quotient_remainder(base as int,row as int);
                    quotient_remainder(sample as int,ch as int);quotient_remainder(row as int,ch as int);
                    quotient_remainder(samples as int,ch as int);
                    assert(base as int==row as int*(base as int/(row as int)));
                    assert(p as int==base as int+plane as int*samples as int+sample as int);
                    assert(0<=plane*samples+sample<row) by(nonlinear_arith)
                        requires plane<bytes,sample<samples,row==bytes*samples;
                    assert(p as int==(base as int/(row as int))*row as int+(plane*samples+sample)) by(nonlinear_arith)
                        requires p==base+plane*samples+sample,
                            base as int==row as int*(base as int/(row as int));
                    assert(p as int%(row as int)==plane*samples+sample) by {
                        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(p as int,row as int,base as int/(row as int),plane*samples+sample);
                    }
                    assert(p as int%(ch as int)==channel) by {
                        let qb=base as int/(row as int)*(row as int/(ch as int));
                        let qp=plane as int*(samples as int/(ch as int));
                        let qs=sample as int/(ch as int);
                        let q=qb+qp+qs;
                        assert(row as int==(ch as int)*(row as int/(ch as int)));
                        assert(samples as int==(ch as int)*(samples as int/(ch as int)));
                        assert(sample as int==(ch as int)*(sample as int/(ch as int))+channel as int);
                        assert(base as int==(ch as int)*qb) by(nonlinear_arith)
                            requires base as int==row as int*(base as int/(row as int)),
                                row as int==(ch as int)*(row as int/(ch as int)),
                                qb==base as int/(row as int)*(row as int/(ch as int));
                        assert(plane as int*samples as int==(ch as int)*qp) by(nonlinear_arith)
                            requires samples as int==(ch as int)*(samples as int/(ch as int)),
                                qp==plane as int*(samples as int/(ch as int));
                        assert(p as int==(ch as int)*q+(channel as int)) by(nonlinear_arith)
                            requires p as int==base as int+plane as int*samples as int+sample as int,
                                base as int==(ch as int)*qb,
                                plane as int*samples as int==(ch as int)*qp,
                                sample as int==(ch as int)*qs+channel as int,q==qb+qp+qs;
                        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(p as int,ch as int,q,channel as int);
                    }
                    if plane==0 {
                        assert(p as int%(row as int)==sample);
                    } else {
                        assert(plane>=1);
                        assert(p as int%(row as int)>=samples as int) by(nonlinear_arith)
                            requires p as int%(row as int)==plane as int*samples as int+sample as int,
                                plane>=1,samples>0,sample>=0;
                    }
                    assert(first==(p as int%(row as int)<ch as int));
                    if !first {
                        assert(p>=base+ch) by(nonlinear_arith)
                            requires p as int==base as int+p as int%(row as int),
                                p as int%(row as int)>=ch as int;
                        vstd::arithmetic::div_mod::lemma_mod_sub_multiples_vanish(p as int,ch as int);
                        assert((p as int-ch as int)%(ch as int)==channel);
                        assert(previous@[channel as int]==ns::sample(raw@,row,ch,1,true,true,p as int-ch));
                    }
                    ns::byte_prediction_step(raw@,row,ch,p as int);
                }
                let sum=a as u16+b as u16;let value=(if sum>=256{sum-256}else{sum}) as u8;
                proof{
                    assert(0<=ns::sample(raw@,row,ch,1,true,true,p as int)<256);
                    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(sum as int,256,
                        if sum>=256{1int}else{0int},value as int);
                    assert(value==ns::converted(raw@,row,ch,1,true,true,true,p as int));
                }
                let byte=if out_le{bytes-1-plane}else{plane};
                assert(sample*bytes+byte<row) by(nonlinear_arith)
                    requires sample<samples,byte<bytes,row==bytes*samples;
                let at=base+sample*bytes+byte;
                proof{
                    destination_roundtrip(row,bytes,out_le,p as int,raw.len() as int);
                    let local=plane*samples+sample;
                    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(local as int,samples as int,plane as int,sample as int);
                    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(p as int,row as int,base as int/(row as int),local as int);
                    assert(at as int==destination_index(row,bytes,out_le,p as int));
                }
                let ghost prior=out@;out[at]=value;
                assert forall|q:int|0<=q<p as int+1 implies out@[destination_index(row,bytes,out_le,q)]==ns::converted(raw@,row,ch,1,true,true,true,q) by {
                    if q<p {
                        destination_roundtrip(row,bytes,out_le,q,raw.len() as int);
                        if destination_index(row,bytes,out_le,q)==at as int {
                            assert(source_index(row,bytes,out_le,destination_index(row,bytes,out_le,q))==q);
                            assert(source_index(row,bytes,out_le,at as int)==p);
                            assert(false);
                        }
                        assert(out@[destination_index(row,bytes,out_le,q)]==prior[destination_index(row,bytes,out_le,q)]);
                    }
                };
                previous[channel]=value;
                assert forall|j:int|base<=j<p as int+1 && p as int+1-ch<=j implies previous@[j%(ch as int)]==ns::sample(raw@,row,ch,1,true,true,j) by {
                    if j<p {
                        recent_channel_distinct(j,p as int,ch as int,channel as int);
                    } else {assert(j==p);}
                };
                proof{next_counter(sample as int,ch as int,channel as int);}
                channel=if channel==ch-1{0}else{channel+1};sample=sample+1;p=p+1;
            }
            assert(channel==0) by {assert(samples%ch==0);}
            let prior_plane=plane;plane=plane+1;
            assert(p==base+plane*samples) by(nonlinear_arith)
                requires p==base+prior_plane*samples+samples,plane==prior_plane+1;
        }
        let prior=base;base=base+row;
        proof{
            quotient_remainder(prior as int,row as int);
            assert(base as int==(prior as int/(row as int)+1)*row) by(nonlinear_arith)
                requires base as int==prior as int+row,prior as int==row as int*(prior as int/(row as int));
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(base as int,row as int,prior as int/(row as int)+1,0);
        }
    }
    assert forall|k:int|0<=k<raw.len() implies out@[k]==decoded(raw@,row,ch,bytes,out_le,k) by {
        source_roundtrip(row,bytes,out_le,k,raw.len() as int);
        let q=source_index(row,bytes,out_le,k);
        assert(out@[destination_index(row,bytes,out_le,q)]==ns::converted(raw@,row,ch,1,true,true,true,q));
        reveal(decoded);
    };
    Ok(())
}
#[inline(always)]
fn unshuffle(scratch:&[u8],len:usize,row:usize,bytes:usize,out_le:bool,out:&mut[u8])
    requires row>0,row%bytes==0,bytes==2 || bytes==3 || bytes==4 || bytes==8,len%row==0,
        scratch.len()>=len,old(out).len()>=len,
    ensures final(out).len()==old(out).len(),
        forall|k:int|0<=k<len ==> final(out)@[k]==scratch@[source_index(row,bytes,out_le,k)],
        forall|k:int|len<=k<old(out).len() ==> final(out)@[k]==old(out)@[k],
{
    let samples=row/bytes;let mut base=0usize;
    while base<len
        invariant base<=len,base%row==0,row>0,row%bytes==0,len%row==0,samples==row/bytes,samples>0,
            bytes==2 || bytes==3 || bytes==4 || bytes==8,scratch.len()>=len,out.len()==old(out).len(),out.len()>=len,
            forall|k:int|0<=k<base ==> out@[k]==scratch@[source_index(row,bytes,out_le,k)],
            forall|k:int|len<=k<out.len() ==> out@[k]==old(out)@[k],
        decreases len-base,
    {
        proof{quotient_remainder(base as int,row as int);quotient_remainder(len as int,row as int);}
        assert(base as int/(row as int)<len as int/(row as int)) by(nonlinear_arith)
            requires base<len,row>0,base as int==row as int*(base as int/(row as int)),len as int==row as int*(len as int/(row as int));
        assert(base as int+row<=len) by(nonlinear_arith)
            requires row>0,base as int/(row as int)<len as int/(row as int),
                base as int==row as int*(base as int/(row as int)),len as int==row as int*(len as int/(row as int));
        let mut j=0usize;
        while j<samples
            invariant base as int+row<=len,base%row==0,row>0,row%bytes==0,len%row==0,samples==row/bytes,samples>0,j<=samples,
                bytes==2 || bytes==3 || bytes==4 || bytes==8,scratch.len()>=len,out.len()==old(out).len(),out.len()>=len,
                forall|k:int|0<=k<base as int+j as int*bytes ==> out@[k]==scratch@[source_index(row,bytes,out_le,k)],
                forall|k:int|len<=k<out.len() ==> out@[k]==old(out)@[k],
            decreases samples-j,
        {
            let mut r=0usize;
            while r<bytes
                invariant base as int+row<=len,base%row==0,row>0,row%bytes==0,len%row==0,samples==row/bytes,samples>0,j<samples,r<=bytes,
                    bytes==2 || bytes==3 || bytes==4 || bytes==8,scratch.len()>=len,out.len()==old(out).len(),out.len()>=len,
                    forall|k:int|0<=k<base as int+j as int*bytes+r ==> out@[k]==scratch@[source_index(row,bytes,out_le,k)],
                    forall|k:int|len<=k<out.len() ==> out@[k]==old(out)@[k],
                decreases bytes-r,
            {
                let plane=if out_le{bytes-1-r}else{r};
                proof{
                    quotient_remainder(row as int,bytes as int);
                    assert(j as int*bytes+r<row) by(nonlinear_arith) requires j<samples,r<bytes,row as int==bytes*samples;
                }
                let k=base+j*bytes+r;
                proof{
                    quotient_remainder(base as int,row as int);
                    assert(k as int==(base as int/(row as int))*row+(j as int*bytes+r)) by(nonlinear_arith)
                        requires k as int==base as int+j as int*bytes+r,base as int==row as int*(base as int/(row as int));
                    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(k as int,row as int,base as int/(row as int),j as int*bytes+r);
                    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse((j as int*bytes+r),bytes as int,j as int,r as int);
                    index_bound(row,bytes,out_le,k as int,len as int);
                }
                let at=base+plane*samples+j;assert(at as int==source_index(row,bytes,out_le,k as int));
                out[k]=scratch[at];r=r+1;
            }
            j=j+1;
        }
        let prior=base;base=base+row;
        proof{
            quotient_remainder(prior as int,row as int);
            assert(base as int==(prior as int/(row as int)+1)*row) by(nonlinear_arith)
                requires base as int==prior as int+row,prior as int==row as int*(prior as int/(row as int));
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(base as int,row as int,prior as int/(row as int)+1,0);
        }
    }
}
#[inline(always)]
pub fn decode(raw:&[u8],row:usize,ch:usize,bytes:usize,out_le:bool,scratch:&mut [u8],out:&mut [u8]) -> (r:Result<(),Error>)
    ensures r.is_ok()==(valid(raw@,row,ch,bytes) && old(scratch).len()>=raw.len() && old(out).len()>=raw.len()),
        final(out).len()==old(out).len(),final(scratch).len()==old(scratch).len(),
        r.is_ok() ==> forall|k:int| 0<=k<raw.len() ==> final(out)@[k]==decoded(raw@,row,ch,bytes,out_le,k),
        forall|k:int| raw.len()<=k<old(out).len() ==> final(out)@[k]==old(out)@[k],
        forall|k:int| raw.len()<=k<old(scratch).len() ==> final(scratch)@[k]==old(scratch)@[k],
{
    if (bytes!=2 && bytes!=3 && bytes!=4 && bytes!=8)||ch==0||ch>64||row==0{return Err(Error::Unsupported);}
    if row%(ch*bytes)!=0||raw.len()%row!=0{return Err(Error::Invalid);}
    if out.len()<raw.len()||scratch.len()<raw.len(){return Err(Error::OutputTooSmall);}
    proof{layout(row as int,ch as int,bytes as int,raw.len() as int);}
    ns::convert(raw,row,ch,1,true,true,true,scratch)?;
    match bytes{
        4=>unshuffle(scratch,raw.len(),row,4,out_le,out),
        2=>unshuffle(scratch,raw.len(),row,2,out_le,out),
        8=>unshuffle(scratch,raw.len(),row,8,out_le,out),
        _=>unshuffle(scratch,raw.len(),row,3,out_le,out),
    }
    assert forall|k:int|0<=k<raw.len() implies out@[k]==decoded(raw@,row,ch,bytes,out_le,k) by{reveal(decoded);index_bound(row,bytes,out_le,k,raw.len() as int);};
    Ok(())
}
}
