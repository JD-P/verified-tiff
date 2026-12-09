// Bounded sequential scan interpreter. Mathematical history contains coefficients;
// the executable keeps only predictors and a single block.
use super::*;
use crate::jpeg_bits::Bits;
use crate::jpeg_header::*;
use crate::jpeg_huffman::{Huff,Ranges};
use crate::jpeg_block as b;
verus! {
pub(super) open spec fn across(v:Seq<usize>) -> int {(v[12]+8*v[15]-1)/(8*v[15])}
pub(super) open spec fn per_mcu(v:Seq<usize>) -> int {if v[14]==1 {1} else {v[15]*v[16]+2}}
pub(super) open spec fn total(v:Seq<usize>) -> int {across(v)*((v[13]+8*v[16]-1)/(8*v[16]))*per_mcu(v)}
pub(super) fn block_count(v:[usize;32]) -> (r:Result<usize,Error>)
    requires frame_ok(v@),ensures r.is_ok()==(total(v@)<=usize::MAX),r.is_ok() ==> r.unwrap()==total(v@),
{
    let hs=v[15]*8;let vs=v[16]*8;let x=(v[12]+hs-1)/hs;let y=(v[13]+vs-1)/vs;
    let blocks=if v[14]==1 {1} else {v[15]*v[16]+2};
    assert(x as int*y as int<=x as int*y as int*blocks as int) by(nonlinear_arith) requires blocks>=1;
    mul(mul(x,y)?,blocks)
}
pub(super) open spec fn component(v:Seq<usize>,k:int) -> int {let t=k%per_mcu(v);if t<v[15]*v[16] {0} else {t-v[15]*v[16]+1}}
pub(super) open spec fn reset(v:Seq<usize>,k:int) -> bool {
    k>0 && k%per_mcu(v)==0 && v[29]>0 && (k/per_mcu(v))%(v[29] as int)==0
}
pub(super) open spec fn padding(bits:Bits) -> bool {bits.left<=7 && (bits.byte as int)%crate::jpeg_bits::wide_pow(bits.left as int)==crate::jpeg_bits::wide_pow(bits.left as int)-1}
#[verifier::opaque]
pub(super) open spec fn restart(s:Seq<u8>,v:Seq<usize>,bits:Bits,k:int) -> Option<Bits> {
    let per=per_mcu(v);let mcu=k/per;
    if k>0 && k%per==0 && v[29]>0 && mcu%(v[29] as int)==0 {
        if !padding(bits) || bits.at as int+2>bits.end || s[bits.at as int]!=255 || s[bits.at as int+1]!=208+(mcu/(v[29] as int)-1)%8 {None}
        else {Some(Bits {at:(bits.at+2) as usize,left:0,byte:0,..bits})}
    } else {Some(bits)}
}
fn read_restart(s:&[u8],v:[usize;32],bits:Bits,k:usize) -> (r:Result<Bits,Error>)
    requires frame_ok(v@),bits.valid(s@),
    ensures r.is_ok()==restart(s@,v@,bits,k as int).is_some(),r.is_ok() ==> r.unwrap()==restart(s@,v@,bits,k as int).unwrap() && r.unwrap().valid(s@),
{
    reveal(restart);
    let per=if v[14]==1 {1} else {v[15]*v[16]+2};let mcu=k/per;
    if k>0 && k%per==0 && v[29]>0 && mcu%v[29]==0 {
        assert(mcu>0) by(nonlinear_arith) requires k>0,per>0,k%per==0,mcu==k/per;
        assert(mcu/v@[29]>0) by(nonlinear_arith) requires mcu>0,v@[29]>0,mcu%v@[29]==0;
        if bits.left>7 {return Err(Error::Invalid);}
        let modulus=crate::jpeg_bits::power(bits.left) as u64;
        if bits.byte%modulus!=modulus-1 || bits.end-bits.at<2 || s[bits.at]!=255 || s[bits.at+1] as usize!=208+(mcu/v[29]-1)%8 {return Err(Error::Invalid);}
        Ok(Bits {at:bits.at+2,left:0,byte:0,..bits})
    } else {Ok(bits)}
}
pub(super) struct Model {pub bits:Bits,pub pred:Seq<i64>,pub blocks:Seq<Seq<i64>>}
pub(super) open spec fn initial(bits:Bits) -> Model {Model {bits,pred:seq![0i64,0,0],blocks:Seq::empty()}}
#[verifier::opaque]
pub(super) open spec fn step(s:Seq<u8>,v:Seq<usize>,m:Model) -> Option<Model> {
    let k=m.blocks.len() as int;let c=component(v,k);let q=restart(s,v,m.bits,k);
    let pred=if reset(v,k) {seq![0i64,0,0]} else {m.pred};
    if q.is_none() {None} else {
        let out=b::finish(s,v[v[20+c] as int] as int,Huff {base:v[4+v[23+c]]},Huff {base:v[8+v[26+c]]},b::initial(q.unwrap(),pred[c]),65);
        if out.is_none() {None} else {let o=out.unwrap();Some(Model {bits:o.bits,pred:pred.update(c,o.pred),blocks:m.blocks.push(o.coef)})}
    }
}
pub(super) open spec fn terminated(s:Seq<u8>,bits:Bits,legacy:bool) -> bool {
    bits.left<=7 && (legacy || padding(bits)) &&
    ((legacy && bits.at==bits.end) || (bits.at as int+2==bits.end && s[bits.at as int]==255 && s[bits.at as int+1]==217))
}
#[verifier::opaque]
pub(super) open spec fn finish(s:Seq<u8>,v:Seq<usize>,m:Model,n:nat,legacy:bool) -> Option<Model> decreases n {
    if n==0 {if terminated(s,m.bits,legacy) {Some(m)} else {None}}
    else {let a=step(s,v,m);if a.is_none() {None} else {finish(s,v,a.unwrap(),(n-1) as nat,legacy)}}
}
pub(super) struct Tables {
    pub(super) dc:[[u16;256];3],pub(super) ac:[[u16;256];3],pub(super) fast:[[u16;256];3],
    pub(super) ranges:[(Ranges,Ranges);3],
}
impl Tables{
    pub(super) open spec fn valid(&self,s:Seq<u8>,v:Seq<usize>)->bool{
        forall|c:int|0<=c<v[14] ==> crate::jpeg_huffman::ready(s,Huff{base:v[4+v[23+c] as int]},self.dc@[c]@)
            && crate::jpeg_huffman::ready(s,Huff{base:v[8+v[26+c] as int]},self.ac@[c]@)
            && crate::jpeg_huffman::fast_ready(s,Huff{base:v[8+v[26+c] as int]},self.ac@[c]@,self.fast@[c]@)
            && self.ranges@[c].0.valid(s,Huff{base:v[4+v[23+c] as int]})
            && self.ranges@[c].1.valid(s,Huff{base:v[8+v[26+c] as int]})
    }
    fn new(s:&[u8],v:[usize;32],count:usize)->(r:Self)
        requires scan_ok(s@,v@),ensures r.valid(s@,v@),
    {
        let mut dc=[[0u16;256];3];let mut ac=[[0u16;256];3];let mut fast=[[0u16;256];3];let mut c=0usize;
        let empty=Ranges::empty();let mut ranges=[(empty,empty);3];
        while c<v[14] && count>=64
            invariant scan_ok(s@,v@),c<=v@[14],v@[14]<=3,
                forall|i:int|0<=i<v@[14] ==> crate::jpeg_huffman::ready(s@,Huff{base:v@[4+v@[23+i] as int]},dc@[i]@)
                    && crate::jpeg_huffman::ready(s@,Huff{base:v@[8+v@[26+i] as int]},ac@[i]@)
                    && crate::jpeg_huffman::fast_ready(s@,Huff{base:v@[8+v@[26+i] as int]},ac@[i]@,fast@[i]@)
                    && ranges@[i].0.valid(s@,Huff{base:v@[4+v@[23+i] as int]})
                    && ranges@[i].1.valid(s@,Huff{base:v@[8+v@[26+i] as int]}),
            decreases v[14]-c,
        {
            dc[c]=if c>0 && v[23+c]==v[23]{dc[0]}else if c>1 && v[23+c]==v[24]{dc[1]}
                else{crate::jpeg_huffman::prefix_table(s,Huff{base:v[4+v[23+c]]})};
            ac[c]=if c>0 && v[26+c]==v[26]{ac[0]}else if c>1 && v[26+c]==v[27]{ac[1]}
                else{crate::jpeg_huffman::prefix_table(s,Huff{base:v[8+v[26+c]]})};
            fast[c]=if c>0 && v[26+c]==v[26]{fast[0]}else if c>1 && v[26+c]==v[27]{fast[1]}
                else{crate::jpeg_huffman::fast_ac_table(s,Huff{base:v[8+v[26+c]]},&ac[c])};
            let dr=if c>0 && v[23+c]==v[23]{ranges[0].0}else if c>1 && v[23+c]==v[24]{ranges[1].0}
                else{Ranges::new(s,Huff{base:v[4+v[23+c]]})};
            let ar=if c>0 && v[26+c]==v[26]{ranges[0].1}else if c>1 && v[26+c]==v[27]{ranges[1].1}
                else{Ranges::new(s,Huff{base:v[8+v[26+c]]})};
            ranges[c]=(dr,ar);
            c=c+1;
        }
        Self{dc,ac,fast,ranges}
    }
}
pub(super) struct Cursor {pub bits:Bits,pub pred:[i64;3],pub produced:usize,pub history:Ghost<Seq<Seq<i64>>>}
impl Cursor {
    pub(super) open spec fn model(&self) -> Model {Model {bits:self.bits,pred:self.pred@,blocks:self.history@}}
    pub(super) open spec fn valid(&self,s:Seq<u8>) -> bool {
        self.bits.valid(s) && self.produced==self.history@.len() &&
        (forall|c:int| 0<=c<3 ==> -2048<=#[trigger] self.pred@[c]<=2047)
    }
    pub(super) fn new(bits:Bits) -> (r:Self)
        ensures r.model()==initial(bits),r.produced==0,r.bits==bits,
            forall|c:int| 0<=c<3 ==> r.pred@[c]==0,
    {
        let out=Cursor {bits,pred:[0i64;3],produced:0,history:Ghost(Seq::empty())};
        assert(out.pred@ =~= seq![0i64,0,0]);out
    }
    pub(super) fn next(&mut self,s:&[u8],v:[usize;32],tables:&Tables) -> (r:Result<[i64;64],Error>)
        requires old(self).valid(s@),scan_ok(s@,v@),old(self).produced<usize::MAX,tables.valid(s@,v@),
        ensures r.is_ok()==step(s@,v@,old(self).model()).is_some(),
            r.is_ok() ==> final(self).valid(s@) && final(self).model()==step(s@,v@,old(self).model()).unwrap(),
            r.is_ok() ==> final(self).produced==old(self).produced+1 && final(self).history@==old(self).history@.push(r.unwrap()@),
            r.is_ok() ==> forall|i:int| 0<=i<64 ==> -524288<=#[trigger] r.unwrap()@[i]<=524288,
    {
        reveal(step);
        let per=if v[14]==1 {1} else {v[15]*v[16]+2};let pos=self.produced%per;
        let c=if pos<v[15]*v[16] {0} else {pos-v[15]*v[16]+1};
        assert(c<v@[14]);
        let bits=read_restart(s,v,self.bits,self.produced)?;
        let dc=Huff {base:v[4+v[23+c]]};let ac=Huff {base:v[8+v[26+c]]};let qt=v[v[20+c]];
        assert(crate::jpeg_header::quant_ok(s@,qt as int,s@.len() as int));
        let mut pred=self.pred;
        if self.produced>0 && self.produced%per==0 && v[29]>0 && (self.produced/per)%v[29]==0 {pred=[0i64;3];}
        assert(pred@==if reset(v@,self.produced as int) {seq![0i64,0,0]} else {self.pred@});
        let out=b::block(s,bits,qt,dc,ac,pred[c],&tables.dc[c],&tables.ac[c],&tables.fast[c],&tables.ranges[c])?;
        let ghost decoded=out.model().coef;
        assert(decoded =~= Seq::new(64,|j:int|out.coef@[j] as i64));
        assert forall|j:int|0<=j<64 implies -524288<=#[trigger] decoded[j]<=524288 by {
            assert(-524288<=out.coef@[j]<=524288);
        };
        let mut coef=[0i64;64];let mut i=0usize;
        while i<64
            invariant i<=64,decoded.len()==64,
                forall|j:int|0<=j<64 ==> decoded[j]==out.coef@[j] as i64,
                forall|j:int|0<=j<64 ==> -524288<=#[trigger] decoded[j]<=524288,
                forall|j:int|0<=j<i ==> coef@[j]==decoded[j],
            decreases 64-i,
        {coef[i]=out.coef[i] as i64;assert(coef@[i as int]==decoded[i as int]);i=i+1;}
        assert(coef@ =~= decoded);
        self.pred=pred;
        self.bits=out.bits;self.pred[c]=out.pred;self.produced=self.produced+1;
        proof {self.history=Ghost(self.history@.push(decoded));}
        Ok(coef)
    }
    /// Decode and transform one block before publishing it. Keeping the
    /// coefficient array private avoids a 512-byte block transfer at the
    /// entropy/IDCT boundary.
    pub(super) fn next_samples(&mut self,s:&[u8],v:[usize;32],tables:&Tables) -> (r:Result<[u8;64],Error>)
        requires old(self).valid(s@),scan_ok(s@,v@),old(self).produced<usize::MAX,tables.valid(s@,v@),
        ensures r.is_ok()==step(s@,v@,old(self).model()).is_some(),
            r.is_ok() ==> final(self).valid(s@) && final(self).model()==step(s@,v@,old(self).model()).unwrap(),
            r.is_ok() ==> final(self).produced==old(self).produced+1,
            r.is_ok() ==> forall|i:int|0<=i<64 ==> r.unwrap()@[i]==crate::jpeg_transform::sample(final(self).history@[old(self).produced as int],i),
    {
        reveal(step);
        let per=if v[14]==1 {1} else {v[15]*v[16]+2};let pos=self.produced%per;
        let c=if pos<v[15]*v[16] {0} else {pos-v[15]*v[16]+1};
        assert(c<v@[14]);
        let bits=read_restart(s,v,self.bits,self.produced)?;
        let dc=Huff {base:v[4+v[23+c]]};let ac=Huff {base:v[8+v[26+c]]};let qt=v[v[20+c]];
        assert(crate::jpeg_header::quant_ok(s@,qt as int,s@.len() as int));
        let mut pred=self.pred;
        if self.produced>0 && self.produced%per==0 && v[29]>0 && (self.produced/per)%v[29]==0 {pred=[0i64;3];}
        assert(pred@==if reset(v@,self.produced as int) {seq![0i64,0,0]} else {self.pred@});
        let ghost decoded=b::finish(s@,qt as int,dc,ac,b::initial(bits,pred@[c as int]),65).unwrap();
        let out=b::samples(s,bits,qt,dc,ac,pred[c],&tables.dc[c],&tables.ac[c],&tables.fast[c],&tables.ranges[c])?;
        self.pred=pred;
        self.bits=out.bits;self.pred[c]=out.pred;self.produced=self.produced+1;
        proof {self.history=Ghost(self.history@.push(decoded.coef));}
        Ok(out.values)
    }
    pub(super) fn end(&self,s:&[u8],legacy:bool) -> (r:bool)
        requires self.valid(s@),ensures r==terminated(s@,self.bits,legacy),
    {
        let b=self.bits;if b.left>7 {return false;}
        let m=crate::jpeg_bits::power(if legacy {0}else{b.left}) as u64;
        (legacy || b.byte%m==m-1) &&
        ((legacy && b.at==b.end) || (b.end-b.at==2 && s[b.at]==255 && s[b.at+1]==217))
    }
}
pub(super) fn validate(s:&[u8],v:[usize;32],bits:Bits,count:usize,legacy:bool) -> (r:Result<(),Error>)
    requires scan_ok(s@,v@),bits.valid(s@),
    ensures r.is_ok()==finish(s@,v@,initial(bits),count as nat,legacy).is_some(),
{
    let tables=Tables::new(s,v,count);let mut c=Cursor::new(bits);let mut i=0usize;
    let ghost result=finish(s@,v@,initial(bits),count as nat,legacy);
    while i<count
        invariant c.valid(s@),i==c.produced,i<=count,scan_ok(s@,v@),tables.valid(s@,v@),
            result==finish(s@,v@,initial(bits),count as nat,legacy),
            result==finish(s@,v@,c.model(),(count-i) as nat,legacy),
        decreases count-i,
    {
        reveal_with_fuel(finish,1);c.next(s,v,&tables)?;i=i+1;
    }
    reveal_with_fuel(finish,1);
    if c.end(s,legacy) {Ok(())} else {Err(Error::Invalid)}
}
pub(super) proof fn finish_prefix(s:Seq<u8>,v:Seq<usize>,m:Model,n:nat,legacy:bool)
    requires finish(s,v,m,n,legacy).is_some(),
    ensures finish(s,v,m,n,legacy).unwrap().blocks.len()==m.blocks.len()+n,
        forall|k:int| 0<=k<m.blocks.len() ==> finish(s,v,m,n,legacy).unwrap().blocks[k]==m.blocks[k],
    decreases n,
{
    reveal_with_fuel(finish,1);
    if n>0 {
        reveal(step);
        let a=step(s,v,m).unwrap();finish_prefix(s,v,a,(n-1) as nat,legacy);
        assert forall|k:int| 0<=k<m.blocks.len() implies finish(s,v,m,n,legacy).unwrap().blocks[k]==m.blocks[k] by {
            assert(a.blocks[k]==m.blocks[k]);
            assert(finish(s,v,a,(n-1) as nat,legacy).unwrap().blocks[k]==a.blocks[k]);
        }
    }
}
pub(super) fn decode_blocks(s:&[u8],v:[usize;32],bits:Bits,count:usize,legacy:bool,output:&mut [u8]) -> (r:Result<(),Error>)
    requires scan_ok(s@,v@),bits.valid(s@),count as int*64<=old(output).len(),
        finish(s@,v@,initial(bits),count as nat,legacy).is_some(),
    ensures r.is_ok(),final(output).len()==old(output).len(),
        forall|k:int| 0<=k<count as int*64 ==> final(output)@[k]==crate::jpeg_transform::sample(finish(s@,v@,initial(bits),count as nat,legacy).unwrap().blocks[k/64],k%64),
        forall|k:int| count as int*64<=k<old(output).len() ==> final(output)@[k]==old(output)@[k],
{
    let tables=Tables::new(s,v,count);let mut c=Cursor::new(bits);let mut i=0usize;
    let ghost result=finish(s@,v@,initial(bits),count as nat,legacy);
    let outlen=output.len();
    while i<count
        invariant c.valid(s@),i==c.produced,i<=count,scan_ok(s@,v@),tables.valid(s@,v@),count as int*64<=output.len(),output.len()==old(output).len(),
            result==finish(s@,v@,initial(bits),count as nat,legacy),result.is_some(),
            result==finish(s@,v@,c.model(),(count-i) as nat,legacy),
            forall|k:int| 0<=k<i as int*64 ==> output@[k]==crate::jpeg_transform::sample(result.unwrap().blocks[k/64],k%64),
            forall|k:int| i as int*64<=k<output.len() ==> output@[k]==old(output)@[k],
        decreases count-i,
    {
        reveal_with_fuel(finish,1);
        let ghost block_index=c.produced;assert(block_index==i);
        let values=c.next_samples(s,v,&tables)?;
        assert(result==finish(s@,v@,c.model(),(count-i-1) as nat,legacy));
        proof {finish_prefix(s@,v@,c.model(),(count-i-1) as nat,legacy);}
        assert(result.unwrap().blocks[i as int]==c.history@[i as int]);
        assert forall|k:int|0<=k<64 implies values@[k]==crate::jpeg_transform::sample(result.unwrap().blocks[i as int],k) by {
            assert(values@[k]==crate::jpeg_transform::sample(c.history@[block_index as int],k));
        }
        let mut j=0usize;
        while j<64
            invariant j<=64,i<count,count as int*64<=output.len(),output.len()==old(output).len(),
                forall|k:int| 0<=k<i as int*64 ==> output@[k]==crate::jpeg_transform::sample(result.unwrap().blocks[k/64],k%64),
                forall|k:int| 0<=k<64 ==> values@[k]==crate::jpeg_transform::sample(result.unwrap().blocks[i as int],k),
                forall|k:int| 0<=k<j ==> output@[i as int*64+k]==values@[k],
                forall|k:int| i as int*64+j<=k<output.len() ==> output@[k]==old(output)@[k],
            decreases 64-j,
        {output[i*64+j]=values[j];j=j+1;}
        assert forall|k:int| 0<=k<(i as int+1)*64 implies output@[k]==crate::jpeg_transform::sample(result.unwrap().blocks[k/64],k%64) by {
            if k>=i as int*64 {
                assert(k/64==i && k%64==k-i as int*64) by(nonlinear_arith) requires i as int*64<=k<(i as int+1)*64;
                assert(0<=k-i as int*64<64);
                assert(output@[k]==values@[k-i as int*64]);
                assert(values@[k-i as int*64]==crate::jpeg_transform::sample(result.unwrap().blocks[i as int],k-i as int*64));
            }
        }
        i=i+1;
    }
    Ok(())
}
pub(super) open spec fn rgb_pixel(v:Seq<usize>,blocks:Seq<Seq<i64>>,k:int) -> u8 {
    let c=k%3;let p=k/3;let x=p%(v[12] as int);let y=p/(v[12] as int);
    let source=crate::jpeg_layout::index(v,x,y,c);
    crate::jpeg_transform::sample(blocks[source/64],source%64)
}
// Write one MCU's three decoded blocks into strided rows of private scratch.
#[verifier::spinoff_prover]
fn write_rgb_mcu(v:&[usize;32],mcu:usize,pixels:usize,red:&[u8;64],green:&[u8;64],blue:&[u8;64],
    Ghost(blocks):Ghost<Seq<Seq<i64>>>,output:&mut[u8])
    requires frame_ok(v@),v@[14]==3,v@[15]==1,v@[16]==1,v@[12]%8==0,v@[13]%8==0,
        mcu<total(v@)/3,pixels==v@[12] as int*v@[13]*3,pixels<=old(output).len(),
        3*(mcu as int)+3<=blocks.len(),
        forall|j:int|0<=j<64 ==> #[trigger] red@[j]==crate::jpeg_transform::sample(blocks[3*mcu as int],j)
            && green@[j]==crate::jpeg_transform::sample(blocks[3*mcu as int+1],j)
            && blue@[j]==crate::jpeg_transform::sample(blocks[3*mcu as int+2],j),
    ensures final(output).len()==old(output).len(),
        forall|q:int|0<=q<pixels && crate::jpeg_layout::rgb_mcu(v@[12] as int,q)==mcu
            ==> final(output)@[q]==rgb_pixel(v@,blocks,q),
        forall|q:int|0<=q<old(output).len() && (q>=pixels || crate::jpeg_layout::rgb_mcu(v@[12] as int,q)!=mcu)
            ==> final(output)@[q]==old(output)@[q],
{
    use crate::jpeg_layout as jl;
    let w=v[12];let h=v[13];let across=w/8;
    proof {jl::rgb_grid(v@);}
    let x=(mcu%across)*8;let y=(mcu/across)*8;
    assert(x as int+8<=w && y as int+8<=h) by(nonlinear_arith)
        requires x as int==(mcu as int%(across as int))*8,y as int==(mcu as int/(across as int))*8,
            w as int==across as int*8,h as int==(h as int/8)*8,across>0,mcu<(across as int)*(h as int/8);
    assert(w as int*3<=pixels) by(nonlinear_arith)
        requires pixels==w as int*h*3,w>0,h>0;
    let stride=w*3;
    let packed=verified_tiff_simd::interleave_rgb64(red,green,blue);
    assert forall|j:int,c:int|0<=j<64 && 0<=c<3 implies
        #[trigger] packed@[3*j+c]==if c==0{red@[j]}else if c==1{green@[j]}else{blue@[j]} by {};
    assert(pixels as int==h as int*stride) by(nonlinear_arith)
        requires pixels as int==w as int*h as int*3,stride as int==w as int*3;
    let mut row=0usize;
    while row<8
        invariant row<=8,frame_ok(v@),v@[14]==3,v@[15]==1,v@[16]==1,v@[12]%8==0,v@[13]%8==0,
            w==v@[12],h==v@[13],across==w/8,
            x as int==(mcu as int%(across as int))*8,y as int==(mcu as int/(across as int))*8,
            x as int+8<=w,y as int+8<=h,mcu<total(v@)/3,
            stride as int==w as int*3,pixels as int==h as int*stride,pixels==v@[12] as int*v@[13]*3,
            pixels<=output.len(),output.len()==old(output).len(),
            3*(mcu as int)+3<=blocks.len(),
            forall|j:int,c:int|0<=j<64 && 0<=c<3 ==> #[trigger] packed@[3*j+c]
                ==if c==0{red@[j]}else if c==1{green@[j]}else{blue@[j]},
            forall|j:int|0<=j<64 ==> #[trigger] red@[j]==crate::jpeg_transform::sample(blocks[3*mcu as int],j)
                && green@[j]==crate::jpeg_transform::sample(blocks[3*mcu as int+1],j)
                && blue@[j]==crate::jpeg_transform::sample(blocks[3*mcu as int+2],j),
            forall|q:int|0<=q<pixels && jl::rgb_mcu(w as int,q)==mcu && jl::rgb_row(w as int,q)<row
                ==> #[trigger] output@[q]==rgb_pixel(v@,blocks,q),
            forall|q:int|0<=q<output.len() && (q>=pixels || jl::rgb_mcu(w as int,q)!=mcu || jl::rgb_row(w as int,q)>=row)
                ==> #[trigger] output@[q]==old(output)@[q],
        decreases 8-row,
    {
        assert((y as int+row)*stride+x as int*3+24<=pixels) by(nonlinear_arith)
            requires x as int+8<=w,y as int+8<=h,row<8,stride as int==w as int*3,pixels as int==h as int*stride;
        let start=(y+row)*stride+x*3;
        assert(start==jl::rgb_span(w as int,mcu as int,row as int)) by(nonlinear_arith)
            requires start as int==(y as int+row)*stride+x as int*3,stride as int==w as int*3,
                x as int==(mcu as int%(across as int))*8,y as int==(mcu as int/(across as int))*8,across==w/8;
        let local=row*8;
        let packed_start=local*3;
        let (_,packed_tail)=packed.split_at(packed_start);let (span,_)=packed_tail.split_at(24);
        let reds:&[u8]=red;let greens:&[u8]=green;let blues:&[u8]=blue;
        let (_,r)=reds.split_at(local);let (_,g)=greens.split_at(local);let (_,b)=blues.split_at(local);
        let ghost before=output@;
        let (_,target)=output.split_at_mut(start);
        target[..24].copy_from_slice(span);
        assert forall|q:int|0<=q<pixels && jl::rgb_mcu(w as int,q)==mcu && jl::rgb_row(w as int,q)<row+1
            implies #[trigger] output@[q]==rgb_pixel(v@,blocks,q) by {
            jl::rgb_span_matches(v@,mcu as int,row as int,q);
            if start<=q<start+24 {
                let offset=q-start;
                let col=offset/3;let ch=offset%3;
                quotient_remainder(offset,3);
                assert(0<=col<8);
                assert(output@[q]==target@[offset]);
                let block=3*mcu as int+ch;
                let sample=local as int+col;
                assert(0<=sample<64);
                let src=jl::index(v@,q/3%(w as int),q/3/(w as int),ch);
                assert(src==block*64+sample);
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(src,64,block,sample);
                assert(packed_start as int+offset==3*sample+ch) by(nonlinear_arith)
                    requires packed_start as int==3*local,offset==3*col+ch,sample==local as int+col;
                assert(span@[offset]==packed@[3*sample+ch]);
                assert(r@[col]==red@[sample] && g@[col]==green@[sample] && b@[col]==blue@[sample]);
                if ch==0 {
                    assert(packed@[3*sample+ch]==red@[sample]);
                    assert(span@[offset]==r@[col]);
                    assert(block==3*mcu as int);
                } else if ch==1 {
                    assert(packed@[3*sample+ch]==green@[sample]);
                    assert(span@[offset]==g@[col]);
                    assert(block==3*mcu as int+1);
                } else {
                    assert(ch==2);assert(packed@[3*sample+ch]==blue@[sample]);
                    assert(span@[offset]==b@[col]);
                    assert(block==3*mcu as int+2);
                }
            } else {
                assert(output@[q]==before[q]);
            }
        };
        assert forall|q:int|0<=q<output.len() && (q>=pixels || jl::rgb_mcu(w as int,q)!=mcu || jl::rgb_row(w as int,q)>=row+1)
            implies #[trigger] output@[q]==old(output)@[q] by {
            if q<pixels {jl::rgb_span_matches(v@,mcu as int,row as int,q);}
            assert(q<start || q>=start+24);
            assert(output@[q]==before[q]);
        };
        row+=1;
    }
}

// Capture aligned 4:4:4 RGB in row order during entropy validation. The
// caller publishes these private bytes only after stream termination passes.
#[verifier::spinoff_prover]
pub(super) fn decode_rgb_checked(s:&[u8],v:[usize;32],bits:Bits,count:usize,legacy:bool,pixels:usize,
    output:&mut[u8]) -> (r:Result<(),Error>)
    requires scan_ok(s@,v@),bits.valid(s@),v@[14]==3,v@[15]==1,v@[16]==1,v@[12]%8==0,v@[13]%8==0,
        count==total(v@),pixels==v@[12] as int*v@[13]*3,pixels<=old(output).len(),
    ensures r.is_ok()==finish(s@,v@,initial(bits),count as nat,legacy).is_some(),
        final(output).len()==old(output).len(),
        r.is_ok() ==> forall|q:int|0<=q<pixels ==> final(output)@[q]
            ==rgb_pixel(v@,finish(s@,v@,initial(bits),count as nat,legacy).unwrap().blocks,q),
        forall|q:int|pixels<=q<old(output).len() ==> final(output)@[q]==old(output)@[q],
{
    use crate::jpeg_layout as jl;
    let tables=Tables::new(s,v,count);let mut cursor=Cursor::new(bits);let mut mcu=0usize;
    proof {jl::rgb_grid(v@);}
    let full=count/3;
    let ghost result=finish(s@,v@,initial(bits),count as nat,legacy);
    while mcu<full
        invariant scan_ok(s@,v@),tables.valid(s@,v@),cursor.valid(s@),
            v@[14]==3,v@[15]==1,v@[16]==1,v@[12]%8==0,v@[13]%8==0,
            count as int==3*full,count==total(v@),mcu<=full,cursor.produced==3*mcu,
            pixels==v@[12] as int*v@[13]*3,pixels<=output.len(),output.len()==old(output).len(),
            result==finish(s@,v@,initial(bits),count as nat,legacy),
            result==finish(s@,v@,cursor.model(),(count-cursor.produced) as nat,legacy),
            result.is_some() ==> forall|q:int|0<=q<pixels && jl::rgb_mcu(v@[12] as int,q)<mcu
                ==> #[trigger] output@[q]==rgb_pixel(v@,result.unwrap().blocks,q),
            forall|q:int|pixels<=q<output.len() ==> #[trigger] output@[q]==old(output)@[q],
        decreases full-mcu,
    {
        reveal_with_fuel(finish,1);
        let ghost start=cursor.produced;
        let red=cursor.next_samples(s,v,&tables)?;
        assert(result==finish(s@,v@,cursor.model(),(count-start-1) as nat,legacy));
        let ghost after_red=cursor.model();
        let green=cursor.next_samples(s,v,&tables)?;
        assert(result==finish(s@,v@,cursor.model(),(count-start-2) as nat,legacy));
        let ghost after_green=cursor.model();
        let blue=cursor.next_samples(s,v,&tables)?;
        assert(result==finish(s@,v@,cursor.model(),(count-start-3) as nat,legacy));
        proof {
            reveal(step);
            assert(cursor.history@[start as int]==after_red.blocks[start as int]);
            assert(cursor.history@[start as int+1]==after_green.blocks[start as int+1]);
            assert forall|j:int|0<=j<64 implies #[trigger] red@[j]==crate::jpeg_transform::sample(cursor.history@[start as int],j)
                && green@[j]==crate::jpeg_transform::sample(cursor.history@[start as int+1],j)
                && blue@[j]==crate::jpeg_transform::sample(cursor.history@[start as int+2],j) by {};
        }
        let ghost before=output@;
        write_rgb_mcu(&v,mcu,pixels,&red,&green,&blue,Ghost(cursor.history@),output);
        proof {
            if result.is_some() {
                finish_prefix(s@,v@,cursor.model(),(count-start-3) as nat,legacy);
                assert forall|q:int|0<=q<pixels && jl::rgb_mcu(v@[12] as int,q)<mcu+1
                    implies #[trigger] output@[q]==rgb_pixel(v@,result.unwrap().blocks,q) by {
                    let w=v@[12] as int;let which=jl::rgb_mcu(w,q);
                    if which==mcu {
                        jl::rgb_pixel_mcu(v@,q);
                        let ch=q%3;let x=q/3%w;let y=q/3/w;
                        jl::rgb_index_formula(v@,x,y,ch);
                        let block=3*mcu as int+ch;
                        let local=(y%8)*8+x%8;
                        assert(0<=local<64);
                        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
                            jl::index(v@,x,y,ch),64,block,local);
                        assert(result.unwrap().blocks[block]==cursor.history@[block]);
                    } else {assert(output@[q]==before[q]);}
                };
            }
        }
        mcu+=1;
    }
    reveal_with_fuel(finish,1);
    if !cursor.end(s,legacy) {return Err(Error::Invalid);}
    assert forall|q:int|0<=q<pixels implies #[trigger] output@[q]==rgb_pixel(v@,result.unwrap().blocks,q) by {
        jl::rgb_pixel_mcu(v@,q);
    };
    Ok(())
}
// Retain IDCT samples while validating; a later stream failure may change scratch.
pub(super) fn decode_checked(s:&[u8],v:[usize;32],bits:Bits,count:usize,legacy:bool,output:&mut [u8]) -> (r:Result<(),Error>)
    requires scan_ok(s@,v@),bits.valid(s@),count as int*64<=old(output).len(),
    ensures r.is_ok()==finish(s@,v@,initial(bits),count as nat,legacy).is_some(),final(output).len()==old(output).len(),
        r.is_ok() ==> forall|k:int| 0<=k<count as int*64 ==> final(output)@[k]==crate::jpeg_transform::sample(finish(s@,v@,initial(bits),count as nat,legacy).unwrap().blocks[k/64],k%64),
        forall|k:int| count as int*64<=k<old(output).len() ==> final(output)@[k]==old(output)@[k],
{
    let tables=Tables::new(s,v,count);let mut c=Cursor::new(bits);let mut i=0usize;
    let ghost result=finish(s@,v@,initial(bits),count as nat,legacy);
    let outlen=output.len();
    while i<count
        invariant c.valid(s@),i==c.produced,i<=count,scan_ok(s@,v@),tables.valid(s@,v@),count as int*64<=output.len(),output.len()==old(output).len(),
            result==finish(s@,v@,initial(bits),count as nat,legacy),
            result==finish(s@,v@,c.model(),(count-i) as nat,legacy),
            result.is_some() ==> forall|k:int| 0<=k<i as int*64 ==> output@[k]==crate::jpeg_transform::sample(result.unwrap().blocks[k/64],k%64),
            forall|k:int| i as int*64<=k<output.len() ==> output@[k]==old(output)@[k],
        decreases count-i,
    {
        reveal_with_fuel(finish,1);
        let ghost block_index=c.produced;assert(block_index==i);
        let values=c.next_samples(s,v,&tables)?;
        assert(result==finish(s@,v@,c.model(),(count-i-1) as nat,legacy));
        proof{if result.is_some(){
            finish_prefix(s@,v@,c.model(),(count-i-1) as nat,legacy);
            assert(result.unwrap().blocks[i as int]==c.history@[i as int]);
            assert forall|k:int|0<=k<64 implies values@[k]==crate::jpeg_transform::sample(result.unwrap().blocks[i as int],k) by {
                assert(values@[k]==crate::jpeg_transform::sample(c.history@[block_index as int],k));
            }
        }}
        let mut j=0usize;
        while j<64
            invariant j<=64,i<count,count as int*64<=output.len(),output.len()==old(output).len(),
                result.is_some() ==> forall|k:int| 0<=k<i as int*64 ==> output@[k]==crate::jpeg_transform::sample(result.unwrap().blocks[k/64],k%64),
                result.is_some() ==> forall|k:int| 0<=k<64 ==> values@[k]==crate::jpeg_transform::sample(result.unwrap().blocks[i as int],k),
                forall|k:int| 0<=k<j ==> output@[i as int*64+k]==values@[k],
                forall|k:int| i as int*64+j<=k<output.len() ==> output@[k]==old(output)@[k],
            decreases 64-j,
        {output[i*64+j]=values[j];j=j+1;}
        assert forall|k:int| result.is_some() && 0<=k<(i as int+1)*64 implies output@[k]==crate::jpeg_transform::sample(result.unwrap().blocks[k/64],k%64) by {
            if k>=i as int*64 {
                assert(k/64==i && k%64==k-i as int*64) by(nonlinear_arith) requires i as int*64<=k<(i as int+1)*64;
                assert(0<=k-i as int*64<64);
                assert(output@[k]==values@[k-i as int*64]);
                assert(values@[k-i as int*64]==crate::jpeg_transform::sample(result.unwrap().blocks[i as int],k-i as int*64));
            }
        }
        i=i+1;
    }
    reveal_with_fuel(finish,1);
    if c.end(s,legacy){Ok(())}else{Err(Error::Invalid)}
}
}
