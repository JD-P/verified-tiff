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
fn rgb4(y:[u8;4],u:[u8;4],v:[u8;4]) -> (r:[[u8;4];4])
    ensures forall|j:int|0<=j<4 ==> #[trigger] r@[j]==color(y@[j],u@[j],v@[j]),
{
    use verified_tiff_simd::{mul_shift8,add,sub,pack_shift6};
    let yy=mul_shift8(y,19077);let vr=mul_shift8(v,26149);
    let ug=mul_shift8(u,6419);let vg=mul_shift8(v,13320);let ub=mul_shift8(u,33050);
    let red=pack_shift6(sub(add(yy,vr),[14234;4]));
    let green=pack_shift6(add(sub(sub(yy,ug),vg),[8708;4]));
    let blue=pack_shift6(sub(add(yy,ub),[17685;4]));
    [[red[0],green[0],blue[0],255],[red[1],green[1],blue[1],255],
     [red[2],green[2],blue[2],255],[red[3],green[3],blue[3],255]]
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
        assert(wx*lo+(4-wx)*hi==wx*wy*aa+(4-wx)*wy*bb+wx*(4-wy)*cc+(4-wx)*(4-wy)*dd)
            by(nonlinear_arith) requires lo==wy*aa+(4-wy)*cc,hi==wy*bb+(4-wy)*dd;
    }
    lanes
}

#[inline(always)]
pub(super) fn pixels4(p:&[u8],pw:usize,ph:usize,w:usize,h:usize,k:usize,x:usize,y:usize) -> (r:[[u8;4];4])
    requires 1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
        k as int==w as int*y+x,x%2==0,x as int+4<=w,y<h,pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),
    ensures forall|j:int|0<=j<4 ==> #[trigger] r@[j]==sample(p@,pw,ph,w,h,(k+j) as usize),
{
    assert(pw*ph<=268435456) by(nonlinear_arith) requires pw<=16384,ph<=16384;
    assert((pw/2)*(ph/2)<=67108864) by(nonlinear_arith) requires pw<=16384,ph<=16384;
    let ylen=pw*ph;let clen=(pw/2)*(ph/2);
    assert(ylen+2*clen<=p.len()) by(nonlinear_arith) requires ylen==pw*ph,clen==(pw/2)*(ph/2),pw*ph+2*(pw/2)*(ph/2)<=p.len();
    let yy=[at(p,0,pw,ph,x,y),at(p,0,pw,ph,x+1,y),at(p,0,pw,ph,x+2,y),at(p,0,pw,ph,x+3,y)];
    let u=chroma4(p,ylen,pw/2,ph/2,w,h,x,y);
    let v=chroma4(p,ylen+clen,pw/2,ph/2,w,h,x,y);
    let r=rgb4(yy,u,v);
    assert forall|j:int|0<=j<4 implies #[trigger] r@[j]==sample(p@,pw,ph,w,h,(k+j) as usize) by {
        assert(k as int+j<w as int*h) by(nonlinear_arith) requires k==w*y+x,y<h,x+4<=w,0<=j<4,w>0;
        assert(w as int*h<=268435456) by(nonlinear_arith) requires w<=16383,h<=16383;
        assert(y as int*pw+x+j<p.len()) by(nonlinear_arith) requires y<h,h<=ph,x+4<=w,w<=pw,0<=j<4,pw*ph<=p.len();
        assert(k as int+j==y as int*w+(x as int+j)) by(nonlinear_arith) requires k==w*y+x;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(k as int+j,w as int,y as int,x as int+j);
        assert(((k+j) as usize)/w==y && ((k+j) as usize)%w==x+j);
        assert(r@[j]==color(yy@[j],u@[j],v@[j]));
        assert(yy@[j]==p@[y*pw+x+j]) by {if j==0 {} else if j==1 {} else if j==2 {} else {}};
        assert(u@[j]==chroma(p@,ylen,(pw/2) as usize,w,h,(x+j) as usize,y));
        assert(v@[j]==chroma(p@,(ylen+clen) as usize,(pw/2) as usize,w,h,(x+j) as usize,y));
    }
    r
}

}
