//! Two neighboring output rows share their seventeen-sample chroma windows.
use super::*;
use crate::vp8_color as color;
verus! {
#[inline(always)]
fn chroma_pair(p:&[u8],base:usize,stride:usize,height:usize,w:usize,h:usize,x:usize,y:usize) -> (r:[[u8;32];2])
    requires 1<=w<=16383,1<=h<=16383,x%2==1,y%2==1,x as int+32<w,y as int+1<h,
        (w+1)/2<=stride,(h+1)/2<=height,base as int+stride as int*height<=p.len(),
    ensures forall|row:int,j:int|0<=row<2 && 0<=j<32 ==> #[trigger] r@[row]@[j]==color::chroma(p@,base,stride,w,h,(x+j) as usize,(y+row) as usize),
{
    let center=x/2;let top=y/2;let bottom=top+1;
    assert(center+17<=stride && bottom<height);
    assert(base+top*stride+center+17<=p.len() && base+bottom*stride+center+17<=p.len()) by(nonlinear_arith)
        requires center+17<=stride,bottom<height,top<height,base+stride*height<=p.len(),stride>0;
    let t=base+top*stride+center;let b=base+bottom*stride+center;
    let mut upper=[0u8;17];let mut lower=[0u8;17];
    let (_,tail)=p.split_at(t);let (line,_)=tail.split_at(17);upper.copy_from_slice(line);
    let (_,tail)=p.split_at(b);let (line,_)=tail.split_at(17);lower.copy_from_slice(line);
    let r=verified_tiff_simd::upsample_pair32(upper,lower);
    assert forall|row:int,j:int|0<=row<2 && 0<=j<32 implies #[trigger] r@[row]@[j]==color::chroma(p@,base,stride,w,h,(x+j) as usize,(y+row) as usize) by {
        let xx=x as int+j;let yy=y as int+row;
        assert((xx-1)/2==center+j/2 && (xx+1)/2==center+j/2+1);
        assert((yy-1)/2==top && (yy+1)/2==bottom);
        assert(xx%2==if j%2==0{1int}else{0int});
        assert(upper@[j/2]==p@[base+top*stride+center+j/2]);
        assert(upper@[j/2+1]==p@[base+top*stride+center+j/2+1]);
        assert(lower@[j/2]==p@[base+bottom*stride+center+j/2]);
        assert(lower@[j/2+1]==p@[base+bottom*stride+center+j/2+1]);
        if row==0 {}else{}
        if j%2==0 {}else{}
    }
    r
}
#[inline(always)]
#[verifier::spinoff_prover]
fn chroma_tail(p:&[u8],base:usize,stride:usize,height:usize,w:usize,h:usize,x:usize,y:usize) -> (r:[[u8;32];2])
    requires 1<=w<=16383,1<=h<=16383,x%2==1,y%2==1,x<w,w-x<=32,y as int+1<h,
        (w+1)/2<=stride,(h+1)/2<=height,base as int+stride as int*height<=p.len(),
    ensures forall|row:int,j:int|0<=row<2 && 0<=j<w-x ==> #[trigger] r@[row]@[j]==color::chroma(p@,base,stride,w,h,(x+j) as usize,(y+row) as usize),
{
    let center=x/2;let last=(w-1)/2;let top=y/2;let bottom=top+1;
    proof {quotient_remainder(x as int,2);quotient_remainder(w as int-1,2);}
    assert(center<=last && last<stride && bottom<height && top<height);
    let count=last-center+1;assert(1<=count<=17);
    assert(base+top*stride+last+1<=p.len() && base+bottom*stride+last+1<=p.len()) by(nonlinear_arith)
        requires last<stride,bottom<height,top<height,base+stride*height<=p.len(),stride>0;
    let t=base+top*stride+center;let b=base+bottom*stride+center;
    let mut upper=[p[base+top*stride+last];17];let mut lower=[p[base+bottom*stride+last];17];
    {let (_,tail)=p.split_at(t);let (source,_)=tail.split_at(count);let (dest,_)=upper.split_at_mut(count);dest.copy_from_slice(source);}
    {let (_,tail)=p.split_at(b);let (source,_)=tail.split_at(count);let (dest,_)=lower.split_at_mut(count);dest.copy_from_slice(source);}
    assert forall|k:int|0<=k<17 implies #[trigger] upper@[k]==p@[base+top*stride+if center+k>last{last as int}else{center+k}] by {if k<count{}else{}};
    assert forall|k:int|0<=k<17 implies #[trigger] lower@[k]==p@[base+bottom*stride+if center+k>last{last as int}else{center+k}] by {if k<count{}else{}};
    let r=verified_tiff_simd::upsample_pair32(upper,lower);
    assert forall|row:int,j:int|0<=row<2 && 0<=j<w-x implies #[trigger] r@[row]@[j]==color::chroma(p@,base,stride,w,h,(x+j) as usize,(y+row) as usize) by {
        let xx=x as int+j;let yy=y as int+row;
        assert((xx-1)/2==center+j/2 && (xx+1)/2==center+j/2+1);
        assert((yy-1)/2==top && (yy+1)/2==bottom);
        assert(center+j/2<=last);
        let right=if center+j/2+1>last{last as int}else{center+j/2+1};
        assert(upper@[j/2]==p@[base+top*stride+center+j/2]);assert(upper@[j/2+1]==p@[base+top*stride+right]);
        assert(lower@[j/2]==p@[base+bottom*stride+center+j/2]);assert(lower@[j/2+1]==p@[base+bottom*stride+right]);
        if row==0{}else{}if j%2==0{}else{}
    }
    r
}
#[inline(always)]
pub(super) fn render(p:&[u8],pw:usize,ph:usize,w:usize,h:usize,x:usize,y:usize,first:&mut[[u8;4]],second:&mut[[u8;4]])
    requires 1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
        x%2==1,y%2==1,x as int+32<w,y as int+1<h,pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),
        old(first).len()==32,old(second).len()==32,
    ensures final(first).len()==32,final(second).len()==32,
        forall|j:int|0<=j<32 ==> #[trigger] final(first)@[j]==color::sample(p@,pw,ph,w,h,(y*w+x+j) as usize),
        forall|j:int|0<=j<32 ==> #[trigger] final(second)@[j]==color::sample(p@,pw,ph,w,h,((y+1)*w+x+j) as usize),
{
    assert(pw*ph<=268435456) by(nonlinear_arith) requires pw<=16384,ph<=16384;
    assert((pw/2)*(ph/2)<=67108864) by(nonlinear_arith) requires pw<=16384,ph<=16384;
    let ylen=pw*ph;let clen=(pw/2)*(ph/2);
    assert(ylen+2*clen<=p.len()) by(nonlinear_arith) requires ylen==pw*ph,clen==(pw/2)*(ph/2),pw*ph+2*(pw/2)*(ph/2)<=p.len();
    let u=chroma_pair(p,ylen,pw/2,ph/2,w,h,x,y);let v=chroma_pair(p,ylen+clen,pw/2,ph/2,w,h,x,y);
    let mut luminance=[[0u8;32];2];
    assert((y+1)*pw+x+32<=p.len()) by(nonlinear_arith)
        requires y+1<ph,x+32<=pw,pw*ph<=p.len(),pw>0;
    assert(y*pw+x<=268435456) by(nonlinear_arith) requires y<ph,ph<=16384,pw<=16384,x<pw;
    assert(y*pw+x+32<=p.len()) by(nonlinear_arith)
        requires y<ph,x+32<=pw,pw*ph<=p.len(),pw>0;
    let at=y*pw+x;
    assert(at+pw==(y+1)*pw+x) by(nonlinear_arith) requires at==y*pw+x;
    let (_,tail)=p.split_at(at);let (line,_)=tail.split_at(32);luminance[0].copy_from_slice(line);
    let (_,tail)=p.split_at(at+pw);let (line,_)=tail.split_at(32);luminance[1].copy_from_slice(line);
    let same=u[0]==u[1] && v[0]==v[1] && luminance[0]==luminance[1];
    let a=color::rgb32(luminance[0],u[0],v[0]);first.copy_from_slice(&a);
    if same {second.copy_from_slice(first);}else{let b=color::rgb32(luminance[1],u[1],v[1]);second.copy_from_slice(&b);}
    assert forall|j:int|0<=j<32 implies #[trigger] first@[j]==color::sample(p@,pw,ph,w,h,(y*w+x+j) as usize) by {
        let index=y*w+x+j;
        assert(0<=index<=268435456) by(nonlinear_arith)
            requires y<h,x+j<w,w<=16383,h<=16383,index==y*w+x+j,y>=0,x>=0,j>=0;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(index,w as int,y as int,x+j);
        assert(luminance@[0]@[j]==p@[y*pw+x+j]);
        assert(u@[0]@[j]==color::chroma(p@,ylen,pw/2,w,h,(x+j) as usize,y));
        assert(v@[0]@[j]==color::chroma(p@,(ylen+clen) as usize,pw/2,w,h,(x+j) as usize,y));
    }
    assert forall|j:int|0<=j<32 implies #[trigger] second@[j]==color::sample(p@,pw,ph,w,h,((y+1)*w+x+j) as usize) by {
        let index=(y+1)*w+x+j;
        assert(0<=index<=268435456) by(nonlinear_arith)
            requires y+1<h,x+j<w,w<=16383,h<=16383,index==(y+1)*w+x+j,y>=0,x>=0,j>=0;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(index,w as int,y as int+1,x+j);
        assert(luminance@[1]@[j]==p@[(y+1)*pw+x+j]);
        assert(u@[1]@[j]==color::chroma(p@,ylen,pw/2,w,h,(x+j) as usize,(y+1) as usize));
        assert(v@[1]@[j]==color::chroma(p@,(ylen+clen) as usize,pw/2,w,h,(x+j) as usize,(y+1) as usize));
        if same {
            assert(luminance@[0]@[j]==luminance@[1]@[j]);
            assert(u@[0]@[j]==u@[1]@[j] && v@[0]@[j]==v@[1]@[j]);
        }
    }
}#[inline(always)]
#[verifier::spinoff_prover]
pub(super) fn render_rgb(p:&[u8],pw:usize,ph:usize,w:usize,h:usize,x:usize,y:usize,first:&mut[u8],second:&mut[u8])
    requires 1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
        x%2==1,y%2==1,x as int+32<w,y as int+1<h,pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),
        old(first).len()==96,old(second).len()==96,
    ensures final(first).len()==96,final(second).len()==96,
        forall|j:int|0<=j<96 ==> #[trigger] final(first)@[j]==color::sample(p@,pw,ph,w,h,(y*w+x+j/3) as usize)@[j%3],
        forall|j:int|0<=j<96 ==> #[trigger] final(second)@[j]==color::sample(p@,pw,ph,w,h,((y+1)*w+x+j/3) as usize)@[j%3],
{
    assert(pw*ph<=268435456) by(nonlinear_arith) requires pw<=16384,ph<=16384;
    assert((pw/2)*(ph/2)<=67108864) by(nonlinear_arith) requires pw<=16384,ph<=16384;
    let ylen=pw*ph;let clen=(pw/2)*(ph/2);
    assert(ylen+2*clen<=p.len()) by(nonlinear_arith) requires ylen==pw*ph,clen==(pw/2)*(ph/2),pw*ph+2*(pw/2)*(ph/2)<=p.len();
    let u=chroma_pair(p,ylen,pw/2,ph/2,w,h,x,y);let v=chroma_pair(p,ylen+clen,pw/2,ph/2,w,h,x,y);
    let mut luminance=[[0u8;32];2];
    assert((y+1)*pw+x+32<=p.len()) by(nonlinear_arith)
        requires y+1<ph,x+32<=pw,pw*ph<=p.len(),pw>0;
    assert(y*pw+x<=268435456) by(nonlinear_arith) requires y<ph,ph<=16384,pw<=16384,x<pw;
    assert(y*pw+x+32<=p.len()) by(nonlinear_arith)
        requires y<ph,x+32<=pw,pw*ph<=p.len(),pw>0;
    let at=y*pw+x;
    assert(at+pw==(y+1)*pw+x) by(nonlinear_arith) requires at==y*pw+x;
    let (_,tail)=p.split_at(at);let (line,_)=tail.split_at(32);luminance[0].copy_from_slice(line);
    let (_,tail)=p.split_at(at+pw);let (line,_)=tail.split_at(32);luminance[1].copy_from_slice(line);
    let same=u[0]==u[1] && v[0]==v[1] && luminance[0]==luminance[1];
    let a=color::rgb32_packed(luminance[0],u[0],v[0]);first.copy_from_slice(&a);
    if same {second.copy_from_slice(first);}else{let b=color::rgb32_packed(luminance[1],u[1],v[1]);second.copy_from_slice(&b);}
    assert forall|byte:int|0<=byte<96 implies #[trigger] first@[byte]==color::sample(p@,pw,ph,w,h,(y*w+x+byte/3) as usize)@[byte%3] by {
        let j=byte/3;
        let index=y*w+x+j;
        assert(0<=index<=268435456) by(nonlinear_arith)
            requires y<h,x+j<w,w<=16383,h<=16383,index==y*w+x+j,y>=0,x>=0,j>=0;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(index,w as int,y as int,x+j);
        assert(luminance@[0]@[j]==p@[y*pw+x+j]);
        assert(u@[0]@[j]==color::chroma(p@,ylen,pw/2,w,h,(x+j) as usize,y));
        assert(v@[0]@[j]==color::chroma(p@,(ylen+clen) as usize,pw/2,w,h,(x+j) as usize,y));
    }
    assert forall|byte:int|0<=byte<96 implies #[trigger] second@[byte]==color::sample(p@,pw,ph,w,h,((y+1)*w+x+byte/3) as usize)@[byte%3] by {
        let j=byte/3;
        let index=(y+1)*w+x+j;
        assert(0<=index<=268435456) by(nonlinear_arith)
            requires y+1<h,x+j<w,w<=16383,h<=16383,index==(y+1)*w+x+j,y>=0,x>=0,j>=0;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(index,w as int,y as int+1,x+j);
        assert(luminance@[1]@[j]==p@[(y+1)*pw+x+j]);
        assert(u@[1]@[j]==color::chroma(p@,ylen,pw/2,w,h,(x+j) as usize,(y+1) as usize));
        assert(v@[1]@[j]==color::chroma(p@,(ylen+clen) as usize,pw/2,w,h,(x+j) as usize,(y+1) as usize));
        if same {
            assert(luminance@[0]@[j]==luminance@[1]@[j]);
            assert(u@[0]@[j]==u@[1]@[j] && v@[0]@[j]==v@[1]@[j]);
        }
    }
}#[inline(always)]
#[verifier::spinoff_prover]
pub(super) fn render_rgb_end(p:&[u8],pw:usize,ph:usize,w:usize,h:usize,x:usize,y:usize,first:&mut[u8],second:&mut[u8])
    requires 1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
        x%2==1,y%2==1,x<w,w-x<=32,y as int+1<h,pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),
        old(first).len()==3*(w-x),old(second).len()==3*(w-x),
    ensures final(first).len()==3*(w-x),final(second).len()==3*(w-x),
        forall|j:int|0<=j<3*(w-x) ==> #[trigger] final(first)@[j]==color::sample(p@,pw,ph,w,h,(y*w+x+j/3) as usize)@[j%3],
        forall|j:int|0<=j<3*(w-x) ==> #[trigger] final(second)@[j]==color::sample(p@,pw,ph,w,h,((y+1)*w+x+j/3) as usize)@[j%3],
{
    assert(pw*ph<=268435456) by(nonlinear_arith) requires pw<=16384,ph<=16384;
    assert((pw/2)*(ph/2)<=67108864) by(nonlinear_arith) requires pw<=16384,ph<=16384;
    let ylen=pw*ph;let clen=(pw/2)*(ph/2);
    assert(ylen+2*clen<=p.len()) by(nonlinear_arith) requires ylen==pw*ph,clen==(pw/2)*(ph/2),pw*ph+2*(pw/2)*(ph/2)<=p.len();
    let count=w-x;let u=chroma_tail(p,ylen,pw/2,ph/2,w,h,x,y);let v=chroma_tail(p,ylen+clen,pw/2,ph/2,w,h,x,y);
    let mut luminance=[[0u8;32];2];
    assert((y+1)*pw+x+count<=p.len()) by(nonlinear_arith)
        requires y+1<ph,x+count<=pw,pw*ph<=p.len(),pw>0;
    assert(y*pw+x<=268435456) by(nonlinear_arith) requires y<ph,ph<=16384,pw<=16384,x<pw;
    assert(y*pw+x+count<=p.len()) by(nonlinear_arith)
        requires y<ph,x+count<=pw,pw*ph<=p.len(),pw>0;
    let at=y*pw+x;
    assert(at+pw==(y+1)*pw+x) by(nonlinear_arith) requires at==y*pw+x;
    let (_,tail)=p.split_at(at);let (line,_)=tail.split_at(count);let (dest,_)=luminance[0].split_at_mut(count);dest.copy_from_slice(line);
    let (_,tail)=p.split_at(at+pw);let (line,_)=tail.split_at(count);let (dest,_)=luminance[1].split_at_mut(count);dest.copy_from_slice(line);
    let same=u[0]==u[1] && v[0]==v[1] && luminance[0]==luminance[1];
    let a=color::rgb32_packed(luminance[0],u[0],v[0]);let (prefix,_)=a.split_at(3*count);first.copy_from_slice(prefix);
    if same {second.copy_from_slice(first);}else{let b=color::rgb32_packed(luminance[1],u[1],v[1]);let (prefix,_)=b.split_at(3*count);second.copy_from_slice(prefix);}
    assert forall|byte:int|0<=byte<3*(w-x) implies #[trigger] first@[byte]==color::sample(p@,pw,ph,w,h,(y*w+x+byte/3) as usize)@[byte%3] by {
        let j=byte/3;
        let index=y*w+x+j;
        assert(0<=index<=268435456) by(nonlinear_arith)
            requires y<h,x+j<w,w<=16383,h<=16383,index==y*w+x+j,y>=0,x>=0,j>=0;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(index,w as int,y as int,x+j);
        assert(luminance@[0]@[j]==p@[y*pw+x+j]);
        assert(u@[0]@[j]==color::chroma(p@,ylen,pw/2,w,h,(x+j) as usize,y));
        assert(v@[0]@[j]==color::chroma(p@,(ylen+clen) as usize,pw/2,w,h,(x+j) as usize,y));
    }
    assert forall|byte:int|0<=byte<3*(w-x) implies #[trigger] second@[byte]==color::sample(p@,pw,ph,w,h,((y+1)*w+x+byte/3) as usize)@[byte%3] by {
        let j=byte/3;
        let index=(y+1)*w+x+j;
        assert(0<=index<=268435456) by(nonlinear_arith)
            requires y+1<h,x+j<w,w<=16383,h<=16383,index==(y+1)*w+x+j,y>=0,x>=0,j>=0;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(index,w as int,y as int+1,x+j);
        assert(luminance@[1]@[j]==p@[(y+1)*pw+x+j]);
        assert(u@[1]@[j]==color::chroma(p@,ylen,pw/2,w,h,(x+j) as usize,(y+1) as usize));
        assert(v@[1]@[j]==color::chroma(p@,(ylen+clen) as usize,pw/2,w,h,(x+j) as usize,(y+1) as usize));
        if same {
            assert(luminance@[0]@[j]==luminance@[1]@[j]);
            assert(u@[0]@[j]==u@[1]@[j] && v@[0]@[j]==v@[1]@[j]);
        }
    }
}
}
