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
