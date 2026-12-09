// Baseline sequential JPEG block syntax, zig-zag order and DC prediction.
use super::*;
use crate::jpeg_bits::{Bits,read};
use crate::jpeg_bits::*;
use crate::jpeg_huffman::*;
use crate::deflate_bits as db;
verus! {
pub(super) open spec fn zig(k:int) -> int {
    seq![0int,1,8,16,9,2,3,10,17,24,32,25,18,11,4,5,12,19,26,33,40,48,41,34,27,20,13,6,7,14,21,28,35,42,49,56,57,50,43,36,29,22,15,23,30,37,44,51,58,59,52,45,38,31,39,46,53,60,61,54,47,55,62,63][k]
}
#[inline(always)]
fn zigzag(k:usize) -> (r:usize) requires k<64,ensures r==zig(k as int),r<64, {
    let a=&[0u8,1,8,16,9,2,3,10,17,24,32,25,18,11,4,5,12,19,26,33,40,48,41,34,27,20,13,6,7,14,21,28,35,42,49,56,57,50,43,36,29,22,15,23,30,37,44,51,58,59,52,45,38,31,39,46,53,60,61,54,47,55,62,63];a[k] as usize
}
pub(super) open spec fn extend(v:int,n:int) -> int {if n==0 {0} else if v<db::pow(n-1) {v+1-db::pow(n)} else {v}}
#[inline(always)]
fn amplitude(s:&[u8],b:Bits,n:usize) -> (r:Result<(i64,Bits),Error>)
    requires b.valid(s@),n<=11,
    ensures r.is_ok()==field(s@,b,n as nat).is_some(),
        r.is_ok() ==> r.unwrap().0 as int==extend(field(s@,b,n as nat).unwrap().0 as int,n as int),
        r.is_ok() ==> r.unwrap().1==field(s@,b,n as nat).unwrap().1 && r.unwrap().1.valid(s@),
        r.is_ok() ==> -2047<=r.unwrap().0<=2047,
{
    let (v,q)=crate::jpeg_bits::read_fast(s,b,n)?;
    if n==0 {return Ok((0,q));}
    let mid=crate::jpeg_bits::power(n-1);let full=crate::jpeg_bits::power(n);
    Ok((if v<mid {v as i64+1-full as i64} else {v as i64},q))
}
pub(super) struct Model {pub bits:Bits,pub coef:Seq<i64>,pub pred:i64,pub k:usize,pub done:bool}
pub(super) open spec fn initial(b:Bits,pred:i64) -> Model {Model {bits:b,coef:Seq::new(64,|i:int| 0i64),pred,k:0,done:false}}
#[verifier::opaque]
pub(super) open spec fn step(s:Seq<u8>,qt:int,dc:Huff,ac:Huff,m:Model) -> Option<Model> {
    let sym=symbol(s,m.bits,if m.k==0 {dc.base as int} else {ac.base as int},1,0,0,0);
    if sym.is_none() || m.done || m.k>=64 {None} else {
        let (code,b)=sym.unwrap();
        if m.k==0 {
            let a=field(s,b,code as nat);
            if code>11 || a.is_none() {None} else {
                let (v,q)=a.unwrap();let p=m.pred as int+extend(v as int,code as int);
                if p < -2048 || p>2047 {None} else {
                    Some(Model {bits:q,coef:m.coef.update(0,(p*s[qt] as int) as i64),pred:p as i64,k:1,done:false})
                }
            }
        } else if code==0 {Some(Model {bits:b,done:true,..m})}
        else if code==240 {
            if m.k+16>64 {None} else {Some(Model {bits:b,k:(m.k+16) as usize,done:m.k+16==64,..m})}
        } else {
            let run=code as int/16;let n=code as int%16;let k=m.k+run;let a=field(s,b,n as nat);
            if n==0 || n>10 || k>=64 || a.is_none() {None} else {
                let (v,q)=a.unwrap();let value=extend(v as int,n)*s[qt+k] as int;
                Some(Model {bits:q,coef:m.coef.update(zig(k),value as i64),k:(k+1) as usize,done:k+1==64,..m})
            }
        }
    }
}
#[verifier::opaque]
pub(super) open spec fn finish(s:Seq<u8>,qt:int,dc:Huff,ac:Huff,m:Model,fuel:nat) -> Option<Model> decreases fuel {
    if m.done {Some(m)} else if fuel==0 {None} else {
        let a=step(s,qt,dc,ac,m);if a.is_none() {None} else {finish(s,qt,dc,ac,a.unwrap(),(fuel-1) as nat)}
    }
}
pub(super) struct Block {pub bits:Bits,pub coef:[i32;64],pub pred:i64,pub k:usize,pub done:bool}
impl Block {
    pub(super) open spec fn model(&self) -> Model {
        Model {bits:self.bits,coef:Seq::new(64,|i:int|self.coef@[i] as i64),pred:self.pred,k:self.k,done:self.done}
    }
    pub(super) open spec fn valid(&self,s:Seq<u8>) -> bool {
        self.bits.valid(s) && self.k<=64 && -2048<=self.pred<=2047 &&
        (forall|i:int| 0<=i<64 ==> -524288<=#[trigger] self.coef@[i]<=524288) &&
        (self.k<=1 ==> forall|i:int| 1<=i<64 ==> self.coef@[i]==0)
    }
    #[inline(always)]
    fn advance(&mut self,s:&[u8],Ghost(qt):Ghost<usize>,quant:&[u8],dc:Huff,ac:Huff,dc_table:&[u16;256],ac_table:&[u16;256],fast:&[u16;256],
        ranges:&(Ranges,Ranges)) -> (r:Result<(),Error>)
        requires old(self).valid(s@),range_ok(s.len() as int,qt as int,64),dc.valid(s@),ac.valid(s@),ready(s@,dc,dc_table@),ready(s@,ac,ac_table@),fast_ready(s@,ac,ac_table@,fast@),
            quant@==s@.subrange(qt as int,qt as int+64),ranges.0.valid(s@,dc),ranges.1.valid(s@,ac),
        ensures r.is_ok()==step(s@,qt as int,dc,ac,old(self).model()).is_some(),
            r.is_ok() ==> final(self).model()==step(s@,qt as int,dc,ac,old(self).model()).unwrap(),
            r.is_ok() ==> final(self).valid(s@),
    {
        let ghost prior=self.model();
        reveal(step);
        if self.done || self.k>=64 {return Err(Error::Invalid);}
        let (code,b)=if self.k==0 {
            decode_fast(s,self.bits,dc,dc_table,&ranges.0)?
        } else if let Ok((w,lookahead))=crate::jpeg_bits::read_fast(s,self.bits,8) {
                let token=fast[w];
                if token!=0 {
                    let total=(token%16) as usize;let run=((token/16)%16) as usize;
                    proof {
                        fast_ac_matches(s@,self.bits,ac,ac_table@,fast@,w);
                        let p=peek(s@,ac.base as int,w as int,1,0,0,0).unwrap();
                        let code=p.0 as int;let length=p.1 as int;let size=code%16;
                        assert(total as int==length+size);
                        assert(run as int==code/16);
                    }
                    let next=crate::jpeg_bits::prefix_cursor(s,self.bits,lookahead,total);
                    let value=(token/256) as i64-128;let k=self.k+run;
                    if k>=64 {return Err(Error::Invalid);}
                    let quant=quant[k] as i64;
                    assert(quant==s@[qt+k]);
                    assert(-524288<=value as int*quant as int<=524288) by(nonlinear_arith)
                        requires -128<=value<=127,0<=quant<=255;
                    let at=zigzag(k);let ghost before=self.coef@;
                    proof {
                        let p=peek(s@,ac.base as int,w as int,1,0,0,0).unwrap();
                        let code=p.0 as int;let length=p.1 as int;let size=code%16;
                        let q=field(s@,prior.bits,length as nat).unwrap().1;
                        let raw=field(s@,q,size as nat).unwrap().0;
                        assert(value as int==magnitude(raw as int,size));
                        assert(magnitude(raw as int,size)==extend(raw as int,size)) by {
                            reveal(magnitude);reveal(extend);
                        }
                        assert((value*quant) as i32 as int==value as int*quant as int);
                        crate::jpeg_bits::properties(s@,prior.bits,total as nat);
                    }
                    self.coef[at]=(value*quant) as i32;self.k=k+1;self.done=self.k==64;self.bits=next;
                    proof {
                        assert(self.coef@==before.update(at as int,(value*quant) as i32));
                        assert(Seq::new(64,|i:int|self.coef@[i] as i64)
                            =~= prior.coef.update(zig(k as int),(value as int*quant as int) as i64));
                        assert(self.model()==step(s@,qt as int,dc,ac,prior).unwrap());
                        assert forall|i:int|0<=i<64 implies -524288<=#[trigger] self.coef@[i]<=524288 by {
                            if i==at {assert(self.coef@[i] as int==value as int*quant as int);}
                        };
                    }
                    return Ok(());
                }
            decode_peeked(s,self.bits,ac,ac_table,&ranges.1,w,lookahead)?
        } else {
            decode(s,self.bits,ac)?
        };
        if self.k==0 {
            if code>11 {return Err(Error::Invalid);}
            let (v,q)=amplitude(s,b,code as usize)?;
            let p=self.pred+v;
            if p < -2048 || p>2047 {return Err(Error::Invalid);}
            let quant=quant[0] as i64;
            assert(quant==s@[qt as int]);
            assert(-524288<=p as int*quant as int<=524288) by(nonlinear_arith) requires -2048<=p<=2047,0<=quant<=255;
            let ghost before=self.coef@;
            assert((p*quant) as i32 as int==p as int*quant as int);
            self.coef[0]=(p*quant) as i32;self.pred=p;self.k=1;self.bits=q;
            proof {
                assert(self.coef@==before.update(0,(p*quant) as i32));
                assert(Seq::new(64,|i:int|self.coef@[i] as i64)
                    =~= prior.coef.update(0,(p as int*quant as int) as i64));
                assert forall|i:int|0<=i<64 implies -524288<=#[trigger] self.coef@[i]<=524288 by {
                    if i==0 {assert(self.coef@[i] as int==p as int*quant as int);}
                };
                assert forall|i:int|1<=i<64 implies self.coef@[i]==0 by {};
                assert(self.model()==step(s@,qt as int,dc,ac,prior).unwrap());
            }
        } else if code==0 {
            self.bits=b;self.done=true;
            assert(self.model()==step(s@,qt as int,dc,ac,prior).unwrap());
        }
        else if code==240 {
            if self.k>48 {return Err(Error::Invalid);}
            self.k=self.k+16;self.done=self.k==64;self.bits=b;
            assert(self.model()==step(s@,qt as int,dc,ac,prior).unwrap());
        } else {
            let run=(code/16) as usize;let n=(code%16) as usize;let k=self.k+run;
            if n==0 || n>10 || k>=64 {return Err(Error::Invalid);}
            let (v,q)=amplitude(s,b,n)?;let quant=quant[k] as i64;
            assert(quant==s@[qt+k]);
            assert(-524288<=v as int*quant as int<=524288) by(nonlinear_arith) requires -2047<=v<=2047,0<=quant<=255;
            let ghost before=self.coef@;
            assert((v*quant) as i32 as int==v as int*quant as int);
            let at=zigzag(k);self.coef[at]=(v*quant) as i32;self.k=k+1;self.done=self.k==64;self.bits=q;
            proof {
                assert(self.coef@==before.update(at as int,(v*quant) as i32));
                assert(Seq::new(64,|i:int|self.coef@[i] as i64)
                    =~= prior.coef.update(zig(k as int),(v as int*quant as int) as i64));
                assert forall|i:int|0<=i<64 implies -524288<=#[trigger] self.coef@[i]<=524288 by {
                    if i==at {assert(self.coef@[i] as int==v as int*quant as int);}
                };
                assert(self.model()==step(s@,qt as int,dc,ac,prior).unwrap());
            }
        }
        assert(self.valid(s@));
        Ok(())
    }
}
pub(super) fn block(s:&[u8],bits:Bits,qt:usize,dc:Huff,ac:Huff,pred:i64,dc_table:&[u16;256],ac_table:&[u16;256],fast:&[u16;256],
    ranges:&(Ranges,Ranges)) -> (r:Result<Block,Error>)
    requires bits.valid(s@),range_ok(s.len() as int,qt as int,64),dc.valid(s@),ac.valid(s@),ready(s@,dc,dc_table@),ready(s@,ac,ac_table@),fast_ready(s@,ac,ac_table@,fast@),-2048<=pred<=2047,
        ranges.0.valid(s@,dc),ranges.1.valid(s@,ac),
    ensures r.is_ok()==finish(s@,qt as int,dc,ac,initial(bits,pred),65).is_some(),
        r.is_ok() ==> r.unwrap().valid(s@) && r.unwrap().done && r.unwrap().model()==finish(s@,qt as int,dc,ac,initial(bits,pred),65).unwrap(),
{
    let (_,tail)=s.split_at(qt);let (quant,_)=tail.split_at(64);
    assert(quant@ =~= s@.subrange(qt as int,qt as int+64));
    let mut b=Block {bits,coef:[0i32;64],pred,k:0,done:false};let mut left=65usize;
    let ghost result=finish(s@,qt as int,dc,ac,initial(bits,pred),65);
    assert(Seq::new(64,|i:int| b.coef@[i] as i64) =~= Seq::new(64,|i:int| 0i64));
    assert(b.model()==initial(bits,pred));
    while !b.done
        invariant b.valid(s@),left<=65,range_ok(s.len() as int,qt as int,64),dc.valid(s@),ac.valid(s@),ready(s@,dc,dc_table@),ready(s@,ac,ac_table@),fast_ready(s@,ac,ac_table@,fast@),
            quant@==s@.subrange(qt as int,qt as int+64),ranges.0.valid(s@,dc),ranges.1.valid(s@,ac),
            result==finish(s@,qt as int,dc,ac,initial(bits,pred),65),
            result==finish(s@,qt as int,dc,ac,b.model(),left as nat),
        decreases left,
    {
        reveal_with_fuel(finish,1);
        if left==0 {return Err(Error::Invalid);}
        b.advance(s,Ghost(qt),quant,dc,ac,dc_table,ac_table,fast,ranges)?;left=left-1;
    }
    reveal_with_fuel(finish,1);Ok(b)
}

/// Decode and transform while the coefficient block is still private.  This
/// avoids returning the 512-byte coefficient array across a function boundary
/// on production reads; validation can continue to use `block` directly.
pub(super) struct Samples {pub bits:Bits,pub values:[u8;64],pub pred:i64}
pub(super) fn samples(s:&[u8],bits:Bits,qt:usize,dc:Huff,ac:Huff,pred:i64,dc_table:&[u16;256],ac_table:&[u16;256],fast:&[u16;256],
    ranges:&(Ranges,Ranges)) -> (r:Result<Samples,Error>)
    requires bits.valid(s@),range_ok(s.len() as int,qt as int,64),dc.valid(s@),ac.valid(s@),ready(s@,dc,dc_table@),ready(s@,ac,ac_table@),fast_ready(s@,ac,ac_table@,fast@),-2048<=pred<=2047,
        ranges.0.valid(s@,dc),ranges.1.valid(s@,ac),
    ensures r.is_ok()==finish(s@,qt as int,dc,ac,initial(bits,pred),65).is_some(),
        r.is_ok() ==> r.unwrap().bits.valid(s@) && -2048<=r.unwrap().pred<=2047,
        r.is_ok() ==> r.unwrap().bits==finish(s@,qt as int,dc,ac,initial(bits,pred),65).unwrap().bits,
        r.is_ok() ==> r.unwrap().pred==finish(s@,qt as int,dc,ac,initial(bits,pred),65).unwrap().pred,
        r.is_ok() ==> forall|i:int|0<=i<64 ==> r.unwrap().values@[i]
            ==crate::jpeg_transform::sample(finish(s@,qt as int,dc,ac,initial(bits,pred),65).unwrap().coef,i),
{
    let (_,tail)=s.split_at(qt);let (quant,_)=tail.split_at(64);
    assert(quant@ =~= s@.subrange(qt as int,qt as int+64));
    let mut b=Block {bits,coef:[0i32;64],pred,k:0,done:false};let mut left=65usize;
    let ghost result=finish(s@,qt as int,dc,ac,initial(bits,pred),65);
    assert(Seq::new(64,|i:int| b.coef@[i] as i64) =~= Seq::new(64,|i:int| 0i64));
    assert(b.model()==initial(bits,pred));
    while !b.done
        invariant b.valid(s@),left<=65,range_ok(s.len() as int,qt as int,64),dc.valid(s@),ac.valid(s@),ready(s@,dc,dc_table@),ready(s@,ac,ac_table@),fast_ready(s@,ac,ac_table@,fast@),
            quant@==s@.subrange(qt as int,qt as int+64),ranges.0.valid(s@,dc),ranges.1.valid(s@,ac),
            result==finish(s@,qt as int,dc,ac,initial(bits,pred),65),
            result==finish(s@,qt as int,dc,ac,b.model(),left as nat),
        decreases left,
    {
        reveal_with_fuel(finish,1);
        if left==0 {return Err(Error::Invalid);}
        b.advance(s,Ghost(qt),quant,dc,ac,dc_table,ac_table,fast,ranges)?;left=left-1;
    }
    reveal_with_fuel(finish,1);
    let values=if b.k!=1 {crate::jpeg_transform::idct_accelerated(&b.coef)} else {
        let values=crate::jpeg_transform::idct_dc(b.coef[0]);
        assert(b.model().coef =~= Seq::new(64,|i:int|if i==0 {b.coef@[0] as i64}else{0i64}));
        values
    };
    Ok(Samples {bits:b.bits,values,pred:b.pred})
}
}
