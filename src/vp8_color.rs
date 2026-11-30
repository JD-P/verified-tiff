//! Centered bilinear chroma upsampling and fixed-point BT.601 RGB conversion.
//! Integer rounding matches libwebp 1.6.0, including image-edge replication.
use super::*;
verus! {
pub(super) open spec fn clipped(v:int) -> u8 {if v<0{0u8}else if v>=16384{255u8}else{(v/64) as u8}}
#[inline(always)]
fn clip(v:i32) -> (r:u8) ensures r==clipped(v as int),
{if v<0{0}else if v>=16384{255}else{(v/64) as u8}}
pub(super) open spec fn color(y:u8,u:u8,v:u8) -> [u8;4] {
    let yy=(y as int*19077)/256;
    [clipped(yy+(v as int*26149)/256-14234),clipped(yy-(u as int*6419)/256-(v as int*13320)/256+8708),clipped(yy+(u as int*33050)/256-17685),255u8]
}
#[inline(always)]
fn rgb(y:u8,u:u8,v:u8) -> (r:[u8;4]) ensures r==color(y,u,v),
{
    let yy=y as i32*19077/256;
    [clip(yy+v as i32*26149/256-14234),clip(yy-u as i32*6419/256-v as i32*13320/256+8708),clip(yy+u as i32*33050/256-17685),255]
}
#[inline(always)]
fn at(p:&[u8],base:usize,stride:usize,height:usize,x:usize,y:usize) -> (r:u8)
    requires stride>0,x<stride,y<height,base as int+stride as int*height<=p.len(),
    ensures r==p@[base+y*stride+x],
{
    assert(base+y*stride+x<p.len()) by(nonlinear_arith) requires stride>0,x<stride,y<height,base+stride*height<=p.len();
    assert(y*stride<=base+y*stride+x) by(nonlinear_arith) requires stride>0,y>=0,base>=0,x>=0;
    p[base+y*stride+x]
}
pub(super) open spec fn chroma(p:Seq<u8>,base:usize,stride:usize,w:usize,h:usize,x:usize,y:usize) -> u8 {
    let x0=if x==0{0int}else{(x-1)/2};let x1=if (x+1)/2>(w-1)/2{(w-1)/2}else{(x+1)/2};
    let y0=if y==0{0int}else{(y-1)/2};let y1=if (y+1)/2>(h-1)/2{(h-1)/2}else{(y+1)/2};
    let wx=if x%2==0{1int}else{3int};let wy=if y%2==0{1int}else{3int};
    let a=p[base+y0*stride+x0] as int;let b=p[base+y0*stride+x1] as int;let c=p[base+y1*stride+x0] as int;let d=p[base+y1*stride+x1] as int;
    ((wx*wy*a+(4-wx)*wy*b+wx*(4-wy)*c+(4-wx)*(4-wy)*d+8)/16) as u8
}
#[inline(always)]
fn interpolate(p:&[u8],base:usize,stride:usize,height:usize,w:usize,h:usize,x:usize,y:usize) -> (r:u8)
    requires 1<=w<=16383,1<=h<=16383,x<w,y<h,(w+1)/2<=stride,(h+1)/2<=height,base as int+stride as int*height<=p.len(),
    ensures r==chroma(p@,base,stride,w,h,x,y),
{
    let x0=if x==0{0}else{(x-1)/2};let x1=if (x+1)/2>(w-1)/2{(w-1)/2}else{(x+1)/2};
    let y0=if y==0{0}else{(y-1)/2};let y1=if (y+1)/2>(h-1)/2{(h-1)/2}else{(y+1)/2};
    let wx=if x%2==0{1u32}else{3u32};let wy=if y%2==0{1u32}else{3u32};
    let a=at(p,base,stride,height,x0,y0) as u32;let b=at(p,base,stride,height,x1,y0) as u32;
    let c=at(p,base,stride,height,x0,y1) as u32;let d=at(p,base,stride,height,x1,y1) as u32;
    assert(wx*wy*a+(4-wx)*wy*b+wx*(4-wy)*c+(4-wx)*(4-wy)*d<=4080) by(nonlinear_arith) requires 1<=wx<=3,1<=wy<=3,a<=255,b<=255,c<=255,d<=255;
    ((wx*wy*a+(4-wx)*wy*b+wx*(4-wy)*c+(4-wx)*(4-wy)*d+8)/16) as u8
}
pub(super) open spec fn sample(p:Seq<u8>,pw:usize,ph:usize,w:usize,h:usize,k:usize) -> [u8;4] {
    let x=k%w;let y=k/w;let ylen=pw*ph;let clen=(pw/2)*(ph/2);
    color(p[y*pw+x],chroma(p,ylen as usize,(pw/2) as usize,w,h,x,y),chroma(p,(ylen+clen) as usize,(pw/2) as usize,w,h,x,y))
}
#[inline(always)]
pub(super) fn pixel(p:&[u8],pw:usize,ph:usize,w:usize,h:usize,k:usize) -> (r:[u8;4])
    requires 1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,k<w as int*h,
        pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),
    ensures r==sample(p@,pw,ph,w,h,k),
{
    let x=k%w;let y=k/w;
    proof{vstd::arithmetic::div_mod::lemma_fundamental_div_mod(k as int,w as int);}
    assert(y<h) by(nonlinear_arith) requires k==w*y+x,0<=x<w,k<w*h,w>0;
    assert(pw*ph<=268435456) by(nonlinear_arith) requires pw<=16384,ph<=16384;
    assert((pw/2)*(ph/2)<=67108864) by(nonlinear_arith) requires pw<=16384,ph<=16384;
    let ylen=pw*ph;let clen=(pw/2)*(ph/2);
    assert(ylen+2*clen<=p.len()) by(nonlinear_arith) requires ylen==pw*ph,clen==(pw/2)*(ph/2),pw*ph+2*(pw/2)*(ph/2)<=p.len();
    let yy=at(p,0,pw,ph,x,y);
    let u=interpolate(p,ylen,pw/2,ph/2,w,h,x,y);let v=interpolate(p,ylen+clen,pw/2,ph/2,w,h,x,y);rgb(yy,u,v)
}

#[inline(always)]
#[verifier::spinoff_prover]
pub(super) fn pixel_xy(p:&[u8],pw:usize,ph:usize,w:usize,h:usize,x:usize,y:usize) -> (r:[u8;4])
    requires 1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,x<w,y<h,
        pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),
    ensures r==sample(p@,pw,ph,w,h,(y*w+x) as usize),
{
    assert(0<=y as int*w+x<268435456) by(nonlinear_arith)
        requires 1<=w<=16383,1<=h<=16383,x<w,y<h;
    proof {vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(y as int*w+x,w as int,y as int,x as int);}
    assert(pw*ph<=268435456) by(nonlinear_arith) requires pw<=16384,ph<=16384;
    assert((pw/2)*(ph/2)<=67108864) by(nonlinear_arith) requires pw<=16384,ph<=16384;
    let ylen=pw*ph;let clen=(pw/2)*(ph/2);
    assert(ylen+2*clen<=p.len()) by(nonlinear_arith) requires ylen==pw*ph,clen==(pw/2)*(ph/2),pw*ph+2*(pw/2)*(ph/2)<=p.len();
    let yy=at(p,0,pw,ph,x,y);
    let u=interpolate(p,ylen,pw/2,ph/2,w,h,x,y);let v=interpolate(p,ylen+clen,pw/2,ph/2,w,h,x,y);rgb(yy,u,v)
}

// Each chroma column contributes the same vertical sum to adjacent pixels.
// Keep the full precision until the single rounding step in each output lane.
#[inline(always)]
fn column(p:&[u8],base:usize,stride:usize,height:usize,x:usize,top:usize,bottom:usize,wy:u32) -> (r:u32)
    requires x<stride,top<height,bottom<height,1<=wy<=3,base as int+stride as int*height<=p.len(),
    ensures r<=1020,r as int==wy*p@[base+top*stride+x]+(4-wy)*p@[base+bottom*stride+x],
{
    let a=at(p,base,stride,height,x,top) as u32;
    let b=at(p,base,stride,height,x,bottom) as u32;
    assert(wy*a+(4-wy)*b<=1020) by(nonlinear_arith) requires 1<=wy<=3,a<=255,b<=255;
    wy*a+(4-wy)*b
}








proof fn bilinear(wx:int,wy:int,a:int,b:int,c:int,d:int)
    requires wx==1 || wx==3,wy==1 || wy==3,
    ensures wx*(wy*a+(4-wy)*c)+(4-wx)*(wy*b+(4-wy)*d)==
        wx*wy*a+(4-wx)*wy*b+wx*(4-wy)*c+(4-wx)*(4-wy)*d,
{
    if wx==1 {
        if wy==1 {
            assert(wx*(wy*a+(4-wy)*c)+(4-wx)*(wy*b+(4-wy)*d)==
                wx*wy*a+(4-wx)*wy*b+wx*(4-wy)*c+(4-wx)*(4-wy)*d)
                by(nonlinear_arith) requires wx==1,wy==1;
        }else{
            assert(wx*(wy*a+(4-wy)*c)+(4-wx)*(wy*b+(4-wy)*d)==
                wx*wy*a+(4-wx)*wy*b+wx*(4-wy)*c+(4-wx)*(4-wy)*d)
                by(nonlinear_arith) requires wx==1,wy==3;
        }
    }else{
        if wy==1 {
            assert(wx*(wy*a+(4-wy)*c)+(4-wx)*(wy*b+(4-wy)*d)==
                wx*wy*a+(4-wx)*wy*b+wx*(4-wy)*c+(4-wx)*(4-wy)*d)
                by(nonlinear_arith) requires wx==3,wy==1;
        }else{
            assert(wx*(wy*a+(4-wy)*c)+(4-wx)*(wy*b+(4-wy)*d)==
                wx*wy*a+(4-wx)*wy*b+wx*(4-wy)*c+(4-wx)*(4-wy)*d)
                by(nonlinear_arith) requires wx==3,wy==3;
        }
    }
}
proof fn clipping(v:int)
    ensures clipped(v)==verified_tiff_simd::clipped(v/64),
{
    if v<0 {}else if v>=16384 {}else{}
}
#[inline(always)]
pub(super) fn rgb8(y:[u8;8],u:[u8;8],v:[u8;8]) -> (r:[[u8;4];8])
    ensures forall|j:int|0<=j<8 ==> #[trigger] r@[j]==color(y@[j],u@[j],v@[j]),
{
    let r=verified_tiff_simd::yuv8(y,u,v);
    assert forall|j:int|0<=j<8 implies #[trigger] r@[j]==color(y@[j],u@[j],v@[j]) by {
        let yy=y@[j] as int*19077/256;
        clipping(yy+v@[j] as int*26149/256-14234);
        clipping(yy-u@[j] as int*6419/256-v@[j] as int*13320/256+8708);
        clipping(yy+u@[j] as int*33050/256-17685);
        assert(r@[j]@ =~= color(y@[j],u@[j],v@[j])@);
    }
    r
}
#[inline(always)]
pub(super) fn rgb32(y:[u8;32],u:[u8;32],v:[u8;32]) -> (r:[[u8;4];32])
    ensures forall|j:int|0<=j<32 ==> #[trigger] r@[j]==color(y@[j],u@[j],v@[j]),
{
    let r=verified_tiff_simd::yuv32(y,u,v);
    assert forall|j:int|0<=j<32 implies #[trigger] r@[j]==color(y@[j],u@[j],v@[j]) by {
        let yy=y@[j] as int*19077/256;
        clipping(yy+v@[j] as int*26149/256-14234);
        clipping(yy-u@[j] as int*6419/256-v@[j] as int*13320/256+8708);
        clipping(yy+u@[j] as int*33050/256-17685);
        assert(r@[j]@ =~= color(y@[j],u@[j],v@[j])@);
    }
    r
}
#[inline(always)]
#[verifier::spinoff_prover]
pub(super) fn rgb32_packed(y:[u8;32],u:[u8;32],v:[u8;32]) -> (r:[u8;96])
    ensures forall|j:int|0<=j<96 ==> #[trigger] r@[j]==color(y@[j/3],u@[j/3],v@[j/3])@[j%3],
{
    let r=verified_tiff_simd::yuv32_rgb(y,u,v);
    assert forall|j:int|0<=j<96 implies #[trigger] r@[j]==color(y@[j/3],u@[j/3],v@[j/3])@[j%3] by {
        let k=j/3;let yy=y@[k] as int*19077/256;
        clipping(yy+v@[k] as int*26149/256-14234);clipping(yy-u@[k] as int*6419/256-v@[k] as int*13320/256+8708);clipping(yy+u@[k] as int*33050/256-17685);
        assert(verified_tiff_simd::yuv_pixel(y@[k],u@[k],v@[k])@ =~= color(y@[k],u@[k],v@[k])@);
    }
    r
}
#[inline(always)]
fn chroma4(p:&[u8],base:usize,stride:usize,height:usize,w:usize,h:usize,x:usize,y:usize) -> (r:[u8;4])
    requires 1<=w<=16383,1<=h<=16383,x%2==0,x as int+4<=w,y<h,
        (w+1)/2<=stride,(h+1)/2<=height,base as int+stride as int*height<=p.len(),
    ensures forall|j:int| 0<=j<4 ==> #[trigger] r@[j]==chroma(p@,base,stride,w,h,(x+j) as usize,y),
{
    let center=x/2;
    let left=if center==0 {0} else {center-1};
    let right=(center+2).min((w-1)/2);
    let top=if y==0 {0} else {(y-1)/2};
    let bottom=((y+1)/2).min((h-1)/2);
    let wy=if y%2==0 {1u32} else {3u32};
    let a=column(p,base,stride,height,left,top,bottom,wy);
    let b=column(p,base,stride,height,center,top,bottom,wy);
    let c=column(p,base,stride,height,center+1,top,bottom,wy);
    let d=column(p,base,stride,height,right,top,bottom,wy);
    let lanes=[((a+3*b+8)/16) as u8,((3*b+c+8)/16) as u8,
               ((b+3*c+8)/16) as u8,((3*c+d+8)/16) as u8];
    assert forall|j:int| 0<=j<4 implies #[trigger] lanes@[j]==chroma(p@,base,stride,w,h,(x+j) as usize,y) by {
        let xx=x as int+j;
        let x0=if xx==0 {0int} else {(xx-1)/2};
        let x1=if (xx+1)/2>(w-1)/2 {(w-1)/2} else {(xx+1)/2};
        let wx=if xx%2==0 {1int} else {3int};
        let aa=p@[base+top*stride+x0] as int;let bb=p@[base+top*stride+x1] as int;
        let cc=p@[base+bottom*stride+x0] as int;let dd=p@[base+bottom*stride+x1] as int;
        let lo=wy*aa+(4-wy)*cc;let hi=wy*bb+(4-wy)*dd;
        assert(lanes@[j]==((wx*lo+(4-wx)*hi+8)/16) as u8) by {
            if j==0 {
                assert(x0==left && x1==center && wx==1 && lo==a && hi==b);
                assert(wx*lo+(4-wx)*hi==(1int)*a+(3int)*b) by(nonlinear_arith)
                    requires wx==1,lo==a,hi==b;
            }
            else if j==1 {
                assert(x0==center && x1==center+1 && wx==3 && lo==b && hi==c);
                assert(wx*lo+(4-wx)*hi==(3int)*b+(1int)*c) by(nonlinear_arith)
                    requires wx==3,lo==b,hi==c;
            }
            else if j==2 {
                assert(x0==center && x1==center+1 && wx==1 && lo==b && hi==c);
                assert(wx*lo+(4-wx)*hi==(1int)*b+(3int)*c) by(nonlinear_arith)
                    requires wx==1,lo==b,hi==c;
            }
            else {
                assert(x0==center+1 && x1==right && wx==3 && lo==c && hi==d);
                assert(wx*lo+(4-wx)*hi==(3int)*c+(1int)*d) by(nonlinear_arith)
                    requires wx==3,lo==c,hi==d;
            }
        }
        bilinear(wx,wy as int,aa,bb,cc,dd);
    }
    lanes
}



spec fn weighted(p:Seq<u8>,base:usize,stride:usize,top:usize,bottom:usize,col:usize,odd:bool,j:int) -> int {
    let lo=col as int+(j+1)/2;let hi=lo+1;
    let wx=if j%2==0{1int}else{3int};let wy=if odd{3int}else{1int};
    (wx*wy*p[base+top*stride+lo]+(4-wx)*wy*p[base+top*stride+hi]+
        wx*(4-wy)*p[base+bottom*stride+lo]+(4-wx)*(4-wy)*p[base+bottom*stride+hi]+8)/16
}
#[inline(always)]
fn interior8(p:&[u8],base:usize,stride:usize,height:usize,top:usize,bottom:usize,center:usize,odd:bool) -> (r:[u8;8])
    requires top<height,bottom<height,center>0,center+7<stride,base as int+stride as int*height<=p.len(),
    ensures forall|j:int|0<=j<8 ==> #[trigger] r@[j] as int==weighted(p@,base,stride,top,bottom,(center-1) as usize,odd,j),
{
    assert(base+top*stride+center-1+8<=p.len() && base+bottom*stride+center-1+8<=p.len()) by(nonlinear_arith)
        requires top<height,bottom<height,center>0,center+7<stride,base+stride*height<=p.len(),stride>0;
    let t=base+top*stride+center-1;let b=base+bottom*stride+center-1;
    let mut upper=[0u8;8];let mut lower=[0u8;8];
    let (_,tail)=p.split_at(t);let (line,_)=tail.split_at(8);upper.copy_from_slice(line);
    let (_,tail)=p.split_at(b);let (line,_)=tail.split_at(8);lower.copy_from_slice(line);
    let r=verified_tiff_simd::upsample8(upper,lower,odd);
    assert forall|j:int|0<=j<8 implies #[trigger] r@[j] as int==weighted(p@,base,stride,top,bottom,(center-1) as usize,odd,j) by {
        assert(upper@[(j+1)/2]==p@[base+top*stride+center-1+(j+1)/2]);
        assert(upper@[(j+1)/2+1]==p@[base+top*stride+center+(j+1)/2]);
        assert(lower@[(j+1)/2]==p@[base+bottom*stride+center-1+(j+1)/2]);
        assert(lower@[(j+1)/2+1]==p@[base+bottom*stride+center+(j+1)/2]);
    }
    r
}
#[inline(always)]
#[verifier::spinoff_prover]
fn chroma8(p:&[u8],base:usize,stride:usize,height:usize,w:usize,h:usize,x:usize,y:usize) -> (r:[u8;8])
    requires 1<=w<=16383,1<=h<=16383,x%2==0,x as int+8<=w,y<h,
        (w+1)/2<=stride,(h+1)/2<=height,base as int+stride as int*height<=p.len(),
    ensures forall|j:int| 0<=j<8 ==> #[trigger] r@[j]==chroma(p@,base,stride,w,h,(x+j) as usize,y),
{
    let center=x/2;
    if center>0 && x+8<w && center+7<stride {
        let top=if y==0{0}else{(y-1)/2};
        let bottom=((y+1)/2).min((h-1)/2);
        let r=interior8(p,base,stride,height,top,bottom,center,y%2!=0);
        assert forall|j:int|0<=j<8 implies #[trigger] r@[j]==chroma(p@,base,stride,w,h,(x+j) as usize,y) by {
            let xx=x as int+j;
            assert((xx-1)/2==center-1+(j+1)/2);
            assert((xx+1)/2==center+(j+1)/2);
            assert((xx+1)/2<=(w-1)/2);
            assert((xx%2==0)==(j%2==0));
        }
        return r;
    }
    let a=chroma4(p,base,stride,height,w,h,x,y);
    let b=chroma4(p,base,stride,height,w,h,x+4,y);
    let r=[a[0],a[1],a[2],a[3],b[0],b[1],b[2],b[3]];
    assert forall|j:int|0<=j<8 implies #[trigger] r@[j]==chroma(p@,base,stride,w,h,(x+j) as usize,y) by {
        if j<4 {assert(r@[j]==a@[j]);}else{assert(r@[j]==b@[j-4]);}
    }
    r
}
#[inline(always)]
pub(super) fn pixels8(p:&[u8],pw:usize,ph:usize,w:usize,h:usize,k:usize,x:usize,y:usize) -> (r:[[u8;4];8])
    requires 1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
        k as int==w as int*y+x,x%2==0,x as int+8<=w,y<h,pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),
    ensures forall|j:int|0<=j<8 ==> #[trigger] r@[j]==sample(p@,pw,ph,w,h,(k+j) as usize),
{
    assert(pw*ph<=268435456) by(nonlinear_arith) requires pw<=16384,ph<=16384;
    assert((pw/2)*(ph/2)<=67108864) by(nonlinear_arith) requires pw<=16384,ph<=16384;
    let ylen=pw*ph;let clen=(pw/2)*(ph/2);
    assert(ylen+2*clen<=p.len()) by(nonlinear_arith) requires ylen==pw*ph,clen==(pw/2)*(ph/2),pw*ph+2*(pw/2)*(ph/2)<=p.len();
    assert(y*pw+x+8<=p.len()) by(nonlinear_arith) requires y<h,h<=ph,x+8<=w,w<=pw,pw*ph<=p.len();
    let mut yy=[0u8;8];let (head,_)=p.split_at(y*pw+x+8);let (_,line)=head.split_at(y*pw+x);yy.copy_from_slice(line);
    let u=chroma8(p,ylen,pw/2,ph/2,w,h,x,y);
    let v=chroma8(p,ylen+clen,pw/2,ph/2,w,h,x,y);
    let r=rgb8(yy,u,v);
    assert forall|j:int|0<=j<8 implies #[trigger] r@[j]==sample(p@,pw,ph,w,h,(k+j) as usize) by {
        assert(k as int+j<w as int*h) by(nonlinear_arith) requires k==w*y+x,y<h,x+8<=w,0<=j<8,w>0;
        assert(w as int*h<=268435456) by(nonlinear_arith) requires w<=16383,h<=16383;
        assert(y as int*pw+x+j<p.len()) by(nonlinear_arith) requires y<h,h<=ph,x+8<=w,w<=pw,0<=j<8,pw*ph<=p.len();
        assert(k as int+j==y as int*w+(x as int+j));
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(k as int+j,w as int,y as int,x as int+j);
        assert(yy@[j]==p@[y*pw+x+j]);
        assert(r@[j]@ =~= color(yy@[j],u@[j],v@[j])@);
    }
    r
}

}
