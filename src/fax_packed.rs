//! Packed native CCITT rows, refined from the existing run-endpoint pixels.
use super::*;
use crate::fax as fc;
use crate::fax_frame as ff;
use crate::fax_row as fr;
verus! {
pub(super) open spec fn bit(v:u8,x:int) -> bool {(v>>((7-x) as u8))&1u8==1u8}
pub(super) open spec fn at(s:Seq<u8>,base:int,x:int) -> bool {bit(s[base+x/8],x%8)}
pub(super) open spec fn padded(s:Seq<u8>,w:usize,h:usize) -> bool {forall|r:int,x:int|0<=r<h && w<=x<8*((w as int+7)/8) ==> !#[trigger] at(s,((w as int+7)/8)*r,x)}

proof fn constant_bit(v:u8,b:u8)
    requires b<8,v==0 || v==255,
    ensures bit(v,b as int)==(v==255),
{
    assert(((v>>((7-b) as u8))&1u8==1u8)==(v==255)) by(bit_vector) requires b<8,v==0 || v==255;
}
proof fn mask_bits(v:u8,l:u8,r:u8,b:u8)
    requires l<r<=8,b<8,
    ensures bit(v|((255u8>>l)&((255u16<<((8-r) as u8)) as u8)),b as int)==(bit(v,b as int) || l<=b<r),
{
    assert(((v|((255u8>>l)&((255u16<<((8-r) as u8)) as u8)))>>((7-b) as u8))&1u8==1u8
        <==> ((v>>((7-b) as u8))&1u8==1u8 || l<=b<r)) by(bit_vector)
        requires l<r<=8,b<8;
}

#[inline(always)]
fn paint_byte(out:&mut[u8],index:usize,l:u8,r:u8)
    requires index<old(out).len()<=8192,l<r<=8,
    ensures final(out).len()==old(out).len(),
        forall|x:int|0<=x<8*old(out).len() ==> at(final(out)@,0,x)==(at(old(out)@,0,x) || 8*index+l<=x<8*index+r),
{
    let old_byte=out[index];
    out[index]=old_byte|((255u8>>l)&((255u16<<((8-r) as u8)) as u8));
    assert forall|x:int|0<=x<8*out.len() implies at(out@,0,x)==(at(old(out)@,0,x) || 8*index+l<=x<8*index+r) by {
        if x/8==index {mask_bits(old_byte,l,r,(x%8) as u8);}
        else {assert(!(8*index+l<=x<8*index+r));}
    }
}

fn paint(out:&mut[u8],lo:usize,hi:usize)
    requires lo<=hi<=8*old(out).len(),old(out).len()<=8192,
    ensures final(out).len()==old(out).len(),
        forall|x:int|0<=x<8*old(out).len() ==> at(final(out)@,0,x)==(at(old(out)@,0,x) || lo<=x<hi),
{
    if lo==hi{return;}
    let first=lo/8;let last=(hi-1)/8;
    if first==last {paint_byte(out,first,(lo%8) as u8,(hi-8*last) as u8);return;}
    paint_byte(out,first,(lo%8) as u8,8);
    let mut i=first+1;
    while i<last
        invariant first==lo/8,last==(hi-1)/8,first+1<=i<=last<out.len()<=8192,
            lo<hi<=8*out.len(),out.len()==old(out).len(),
            forall|x:int|0<=x<8*out.len() ==> at(out@,0,x)==(at(old(out)@,0,x) || lo<=x<8*i),
        decreases last-i,
    {
        let ghost before=out@;
        out[i]=255;
        assert forall|x:int|0<=x<8*out.len() implies at(out@,0,x)==(at(old(out)@,0,x) || lo<=x<8*(i+1)) by {
            assert(at(before,0,x)==(at(old(out)@,0,x) || lo<=x<8*i));
            if x/8==i {constant_bit(255,(x%8) as u8);assert(lo<=x);}
            else {assert(out@[x/8]==before[x/8]);assert(!(8*i<=x<8*(i+1)));}
        }
        i+=1;
    }
    paint_byte(out,last,0,(hi-8*last) as u8);
}

pub(super) fn render(ends:&[u32],n:usize,w:usize,base:usize,out:&mut[u8])
    requires n<=ends.len()<=65538,fc::row_ok(ends@.subrange(0,n as int),w),0<w<=65536,
        base as int+(w as int+7)/8<=old(out).len(),
    ensures final(out).len()==old(out).len(),
        forall|x:int|0<=x<w ==> at(final(out)@,base as int,x)==(fc::pixel(ends@.subrange(0,n as int),x,n as nat)==255),
        forall|x:int|w<=x<8*((w as int+7)/8) ==> !at(final(out)@,base as int,x),
        forall|i:int|0<=i<old(out).len() && !(base<=i<base as int+(w as int+7)/8) ==> final(out)@[i]==old(out)@[i],
{
    let stride=(w+7)/8;
    let ghost mut rendered=Seq::<u8>::empty();
    {
    let row=&mut out[base..base+stride];
    let mut i=0usize;
    while i<stride
        invariant i<=stride<=8192,row.len()==stride,
            forall|j:int|0<=j<i ==> row@[j]==0,
        decreases stride-i,
    {row[i]=0;i+=1;}
    let mut j=0usize;let mut x=0usize;let ghost runs=ends@.subrange(0,n as int);
    assert forall|k:int|0<=k<8*stride implies !at(row@,0,k) by {constant_bit(0,(k%8) as u8);}
    while j<n
        invariant j<=n<=ends.len()<=65538,0<w<=65536,stride==(w as int+7)/8,row.len()==stride,
            runs==ends@.subrange(0,n as int),fc::row_ok(runs,w),x<=w,j%2==0 || j==n,
            x==if j==0{0int}else{ends@[j as int-1] as int},
            forall|k:int|0<=k<x ==> at(row@,0,k)==(fc::pixel(runs,k,n as nat)==255),
            forall|k:int|x<=k<8*stride ==> !at(row@,0,k),
        decreases n-j,
    {
        let white=ends[j] as usize;
        if j>0 {assert(runs[j as int-1]<=runs[j as int]);}
        assert(x<=white<=w);
        let pair=j+1<n;
        let end=if pair {ends[j+1] as usize}else{white};
        if pair {
            assert(runs[j as int]==white && runs[j as int+1]==end);
            assert(runs[j as int]<=runs[j as int+1]<=w);
            assert(white<=end<=w);paint(row,white,end);
        }
        assert forall|k:int|0<=k<end implies at(row@,0,k)==(fc::pixel(runs,k,n as nat)==255) by {
            if k>=x {
                if k<white {fc::pixel_interval(runs,k,j as nat,n as nat);}
                else {assert(pair);fc::pixel_interval(runs,k,(j+1) as nat,n as nat);}
            }
        }
        x=end;j=if pair{j+2}else{j+1};
    }
    assert(x==w);
    assert forall|k:int|w<=k<8*stride implies !at(row@,0,k) by {}
    proof {rendered=row@;assert forall|k:int|w<=k<8*stride implies !at(rendered,0,k) by {}}
    }
    assert(out@.subrange(base as int,base as int+stride)==rendered);
    assert forall|k:int|w<=k<8*stride implies !at(out@,base as int,k) by {assert(!at(rendered,0,k));assert(out@[base as int+k/8]==rendered[k/8]);}
}
pub(super) fn process(s:&[u8],c:crate::fax_frame::Config,w:usize,h:usize,b:crate::fax_bits::Bits,output:&mut[u8]) -> (r:Result<(),Error>)
    requires b.valid(s@),b.end<usize::MAX,0<w<=65536,h>0,w as int*h<=usize::MAX,
        ((w as int+7)/8)*h<=old(output).len(),
    ensures r.is_ok()==fc::finish(s@,c,w,fc::initial(b,w),h as nat).is_some(),
        final(output).len()==old(output).len(),
        r.is_ok() ==> padded(final(output)@,w,h),
        r.is_ok() ==> forall|k:int|0<=k<w as int*h ==> at(final(output)@,((w as int+7)/8)*(k/(w as int)),k%(w as int))==(fc::output_byte(s@,c,w,b,h,k)==255),
        forall|k:int|((w as int+7)/8)*h<=k<old(output).len() ==> final(output)@[k]==old(output)@[k],
{
    match process_small(s,c,w,h,b,output)? {Some(())=>Ok(()),None=>process_full(s,c,w,h,b,output)}
}

#[inline(never)]
fn process_small(s:&[u8],c:crate::fax_frame::Config,w:usize,h:usize,b:crate::fax_bits::Bits,output:&mut[u8]) -> (r:Result<Option<()>,Error>)
    requires b.valid(s@),b.end<usize::MAX,0<w<=65536,h>0,w as int*h<=usize::MAX,
        ((w as int+7)/8)*h<=old(output).len(),
    ensures (r.is_err() || r.unwrap().is_some()) ==> r.is_ok()==fc::finish(s@,c,w,fc::initial(b,w),h as nat).is_some(),
        final(output).len()==old(output).len(),
        r.is_ok() && r.unwrap().is_some() ==> padded(final(output)@,w,h),
        r.is_ok() && r.unwrap().is_some() ==> forall|k:int|0<=k<w as int*h ==> at(final(output)@,((w as int+7)/8)*(k/(w as int)),k%(w as int))==(fc::output_byte(s@,c,w,b,h,k)==255),
        forall|k:int|((w as int+7)/8)*h<=k<old(output).len() ==> final(output)@[k]==old(output)@[k],
{
    let stride=(w+7)/8;
    assert(stride<=w);
    let mut a=[0u32;256];let mut z=[0u32;256];a[0]=w as u32;
    let mut use_a=true;let mut n=1usize;let mut bits=b;let mut row=0usize;
    let ghost result=fc::finish(s@,c,w,fc::initial(b,w),h as nat);
    let ghost mut model=fc::initial(b,w);
    assert(a@.subrange(0,1) =~= seq![w as u32]);
    while row<h
        invariant row<=h,w as int*row<=w as int*h,stride as int*row<=stride as int*h,0<w<=65536,h>0,w as int*h<=usize::MAX,bits.valid(s@),bits.end==b.end,b.end<usize::MAX,
            padded(output@,w,row),n<=256,model.bits==bits,model.history.len()==row,
            model.reference==if use_a {a@.subrange(0,n as int)} else {z@.subrange(0,n as int)},
            result==fc::finish(s@,c,w,fc::initial(b,w),h as nat),result==fc::finish(s@,c,w,model,(h-row) as nat),
            output.len()==old(output).len(),stride==(w as int+7)/8,stride<=w,stride as int*h<=output.len(),
            result.is_some() ==> forall|k:int| 0<=k<w as int*row ==> at(output@,stride as int*(k/(w as int)),k%(w as int))==(fc::output_byte(s@,c,w,b,h,k)==255),
            forall|k:int| 0<=k<output.len() && k>=stride as int*row ==> output@[k]==old(output)@[k],
        decreases h-row,
    {
        reveal_with_fuel(fc::finish,1);reveal(fc::step);
        let (q,td)=ff::begin_line(s,bits,c)?;
        if c.mixed && !c.group4 && row==0 && td {return Err(Error::Invalid);}
        let fuel=q.end-q.pos+1;
        let attempt=if use_a {if td{crate::fax_small_row::row::<true>(s,&a,n,w,q,&mut z,fuel)?}else{crate::fax_small_row::row::<false>(s,&a,n,w,q,&mut z,fuel)?}} else {if td{crate::fax_small_row::row::<true>(s,&z,n,w,q,&mut a,fuel)?}else{crate::fax_small_row::row::<false>(s,&z,n,w,q,&mut a,fuel)?}};
        let st=match attempt {Some(st)=>st,None=>return Ok(None)};
        let ghost before_output=output@;
        let ghost next=fc::step(s@,c,w,model).unwrap();
        assert(result==fc::finish(s@,c,w,next,(h-row-1) as nat));
        proof {if result.is_some() {fc::prefix(s@,c,w,next,(h-row-1) as nat);}}
        let ghost ends=if use_a {z@.subrange(0,st.n as int)} else {a@.subrange(0,st.n as int)};
        assert(next.reference==ends && next.history==model.history.push(ends));assert(fc::row_ok(ends,w));
        assert(next.history.len()==row+1 && next.history[row as int]==ends);
        proof { if result.is_some() {
            assert(fc::finish(s@,c,w,next,(h-row-1) as nat).unwrap().history[row as int]==next.history[row as int]);
            assert(result.unwrap().history[row as int]==ends);
        }}
        let base=stride*row;
        assert(base as int+stride<=stride as int*h) by(nonlinear_arith) requires base as int==stride as int*row,row<h;
        if use_a {render(&z,st.n,w,base,output);} else {render(&a,st.n,w,base,output);}
        assert forall|r:int,x:int|0<=r<row as int+1 && w<=x<8*stride implies !#[trigger] at(output@,stride as int*r,x) by {
            if r==row {assert(!at(output@,base as int,x));}
            else {
                assert(!at(before_output,stride as int*r,x));
                assert(stride as int*r+x/8<base) by(nonlinear_arith)
                    requires 0<=r<row,0<=x/8<stride,base as int==stride as int*row,stride>0;
                assert(output@[stride as int*r+x/8]==before_output[stride as int*r+x/8]);
            }
        }
        assert forall|k:int|0<=k<w as int*(row+1) && result.is_some() implies
            at(output@,stride as int*(k/(w as int)),k%(w as int))==(fc::output_byte(s@,c,w,b,h,k)==255) by {
            if k>=w as int*row {
                assert(0<=k-w as int*row<w) by(nonlinear_arith) requires w>0,w as int*row<=k<w as int*(row+1);
                assert(k==row as int*w+(k-w as int*row)) by(nonlinear_arith);
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(k,w as int,row as int,k-w as int*row);
                assert(result.unwrap().history[row as int]==ends);
            } else {
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod(k,w as int);
                assert(k/(w as int)<row) by(nonlinear_arith) requires 0<=k<w as int*row,w>0,k==w as int*(k/(w as int))+k%(w as int),0<=k%(w as int)<w;
                assert((k%(w as int))/8<stride);
                assert(stride as int*(k/(w as int))+(k%(w as int))/8<base) by(nonlinear_arith)
                    requires 0<=k/(w as int)<row,0<=k%(w as int)/8<stride,base as int==stride as int*row;
            }
        }
        assert forall|k:int|0<=k<output.len() && k>=stride as int*(row+1) implies output@[k]==old(output)@[k] by {
            assert(stride as int*(row+1)==base as int+stride) by(nonlinear_arith) requires base as int==stride as int*row;
            assert(before_output[k]==old(output)@[k]);
        }
        proof {model=next;}
        bits=st.bits;n=st.n;use_a=!use_a;row=row+1;
        assert(w as int*row<=w as int*h) by(nonlinear_arith) requires w>0,row<=h;
        assert(stride as int*row<=stride as int*h) by(nonlinear_arith) requires stride>0,row<=h;
    }
    reveal_with_fuel(fc::finish,1);
    if ff::end(s,bits,c) {Ok(Some(()))} else {Err(Error::Invalid)}
}
#[inline(never)]
fn process_full(s:&[u8],c:crate::fax_frame::Config,w:usize,h:usize,b:crate::fax_bits::Bits,output:&mut[u8]) -> (r:Result<(),Error>)
    requires b.valid(s@),b.end<usize::MAX,0<w<=65536,h>0,w as int*h<=usize::MAX,
        ((w as int+7)/8)*h<=old(output).len(),
    ensures r.is_ok()==fc::finish(s@,c,w,fc::initial(b,w),h as nat).is_some(),
        final(output).len()==old(output).len(),
        r.is_ok() ==> padded(final(output)@,w,h),
        r.is_ok() ==> forall|k:int|0<=k<w as int*h ==> at(final(output)@,((w as int+7)/8)*(k/(w as int)),k%(w as int))==(fc::output_byte(s@,c,w,b,h,k)==255),
        forall|k:int|((w as int+7)/8)*h<=k<old(output).len() ==> final(output)@[k]==old(output)@[k],
{
    let stride=(w+7)/8;
    assert(stride<=w);
    let mut a=[0u32;65538];let mut z=[0u32;65538];a[0]=w as u32;
    let mut use_a=true;let mut n=1usize;let mut bits=b;let mut row=0usize;
    let ghost result=fc::finish(s@,c,w,fc::initial(b,w),h as nat);
    let ghost mut model=fc::initial(b,w);
    assert(a@.subrange(0,1) =~= seq![w as u32]);
    while row<h
        invariant row<=h,w as int*row<=w as int*h,stride as int*row<=stride as int*h,0<w<=65536,h>0,w as int*h<=usize::MAX,bits.valid(s@),bits.end==b.end,b.end<usize::MAX,
            padded(output@,w,row),n<=65538,model.bits==bits,model.history.len()==row,
            model.reference==if use_a {a@.subrange(0,n as int)} else {z@.subrange(0,n as int)},
            result==fc::finish(s@,c,w,fc::initial(b,w),h as nat),result==fc::finish(s@,c,w,model,(h-row) as nat),
            output.len()==old(output).len(),stride==(w as int+7)/8,stride<=w,stride as int*h<=output.len(),
            result.is_some() ==> forall|k:int| 0<=k<w as int*row ==> at(output@,stride as int*(k/(w as int)),k%(w as int))==(fc::output_byte(s@,c,w,b,h,k)==255),
            forall|k:int| 0<=k<output.len() && k>=stride as int*row ==> output@[k]==old(output)@[k],
        decreases h-row,
    {
        reveal_with_fuel(fc::finish,1);reveal(fc::step);
        let (q,td)=ff::begin_line(s,bits,c)?;
        if c.mixed && !c.group4 && row==0 && td {return Err(Error::Invalid);}
        let fuel=q.end-q.pos+1;
        let st=if use_a {fr::row(s,&a,n,w,td,q,&mut z,fuel)?} else {fr::row(s,&z,n,w,td,q,&mut a,fuel)?};
        let ghost before_output=output@;
        let ghost next=fc::step(s@,c,w,model).unwrap();
        assert(result==fc::finish(s@,c,w,next,(h-row-1) as nat));
        proof {if result.is_some() {fc::prefix(s@,c,w,next,(h-row-1) as nat);}}
        let ghost ends=if use_a {z@.subrange(0,st.n as int)} else {a@.subrange(0,st.n as int)};
        assert(next.reference==ends && next.history==model.history.push(ends));assert(fc::row_ok(ends,w));
        assert(next.history.len()==row+1 && next.history[row as int]==ends);
        proof { if result.is_some() {
            assert(fc::finish(s@,c,w,next,(h-row-1) as nat).unwrap().history[row as int]==next.history[row as int]);
            assert(result.unwrap().history[row as int]==ends);
        }}
        let base=stride*row;
        assert(base as int+stride<=stride as int*h) by(nonlinear_arith) requires base as int==stride as int*row,row<h;
        if use_a {render(&z,st.n,w,base,output);} else {render(&a,st.n,w,base,output);}
        assert forall|r:int,x:int|0<=r<row as int+1 && w<=x<8*stride implies !#[trigger] at(output@,stride as int*r,x) by {
            if r==row {assert(!at(output@,base as int,x));}
            else {
                assert(!at(before_output,stride as int*r,x));
                assert(stride as int*r+x/8<base) by(nonlinear_arith)
                    requires 0<=r<row,0<=x/8<stride,base as int==stride as int*row,stride>0;
                assert(output@[stride as int*r+x/8]==before_output[stride as int*r+x/8]);
            }
        }
        assert forall|k:int|0<=k<w as int*(row+1) && result.is_some() implies
            at(output@,stride as int*(k/(w as int)),k%(w as int))==(fc::output_byte(s@,c,w,b,h,k)==255) by {
            if k>=w as int*row {
                assert(0<=k-w as int*row<w) by(nonlinear_arith) requires w>0,w as int*row<=k<w as int*(row+1);
                assert(k==row as int*w+(k-w as int*row)) by(nonlinear_arith);
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(k,w as int,row as int,k-w as int*row);
                assert(result.unwrap().history[row as int]==ends);
            } else {
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod(k,w as int);
                assert(k/(w as int)<row) by(nonlinear_arith) requires 0<=k<w as int*row,w>0,k==w as int*(k/(w as int))+k%(w as int),0<=k%(w as int)<w;
                assert((k%(w as int))/8<stride);
                assert(stride as int*(k/(w as int))+(k%(w as int))/8<base) by(nonlinear_arith)
                    requires 0<=k/(w as int)<row,0<=k%(w as int)/8<stride,base as int==stride as int*row;
            }
        }
        assert forall|k:int|0<=k<output.len() && k>=stride as int*(row+1) implies output@[k]==old(output)@[k] by {
            assert(stride as int*(row+1)==base as int+stride) by(nonlinear_arith) requires base as int==stride as int*row;
            assert(before_output[k]==old(output)@[k]);
        }
        proof {model=next;}
        bits=st.bits;n=st.n;use_a=!use_a;row=row+1;
        assert(w as int*row<=w as int*h) by(nonlinear_arith) requires w>0,row<=h;
        assert(stride as int*row<=stride as int*h) by(nonlinear_arith) requires stride>0,row<=h;
    }
    reveal_with_fuel(fc::finish,1);
    if ff::end(s,bits,c) {Ok(())} else {Err(Error::Invalid)}
}
}
