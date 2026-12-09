// Mapping an image coordinate into MCU-ordered 8x8 component blocks.
use super::*;
use crate::jpeg_scan::*;
use crate::jpeg_header::*;
verus! {
pub(super) open spec fn index(v:Seq<usize>,x:int,y:int,c:int) -> int {
    let h=v[15] as int;let t=v[16] as int;let mx=x/(8*h);let my=y/(8*t);let rx=x%(8*h);let ry=y%(8*t);
    let b=(my*across(v)+mx)*per_mcu(v);
    if c==0 {(b+(ry/8)*h+rx/8)*64+(ry%8)*8+rx%8}
    else {(b+h*t+c-1)*64+(ry/t)*8+rx/h}
}
pub(super) fn source(v:&[usize;32],x:usize,y:usize,c:usize) -> (r:usize)
    requires frame_ok(v@),x<v@[12],y<v@[13],c<v@[14],total(v@)*64<=usize::MAX,
    ensures r as int==index(v@,x as int,y as int,c as int),(r as int)<total(v@)*64,
{
    let h=v[15];let t=v[16];let mw=h*8;let mh=t*8;
    let a=(v[12]+mw-1)/mw;let down=(v[13]+mh-1)/mh;
    let mx=x/mw;let my=y/mh;let rx=x%mw;let ry=y%mh;
    let per=if v[14]==1 {1usize} else {h*t+2};
    assert(mx<a) by(nonlinear_arith) requires x<v@[12],mw>0,mx==x/mw,a==(v@[12]+mw-1)/(mw as int);
    assert(my<down) by(nonlinear_arith) requires y<v@[13],mh>0,my==y/mh,down==(v@[13]+mh-1)/(mh as int);
    assert((my as int*a+mx)*per+per<=a as int*down*per) by(nonlinear_arith)
        requires mx<a,my<down,per>0;
    assert(a as int*down*per==total(v@));
    assert(total(v@)>=0 && total(v@)<=usize::MAX) by(nonlinear_arith) requires total(v@)==a as int*down*per,total(v@)*64<=usize::MAX;
    assert(my as int*a+mx<=total(v@)) by(nonlinear_arith) requires per>=1,(my as int*a+mx)*per+per<=total(v@);
    let base=(my*a+mx)*per;
    if c==0 {
        let bx=rx/8;let by=ry/8;
        assert(bx<h && by<t) by(nonlinear_arith) requires rx<mw,ry<mh,mw==h*8,mh==t*8,bx==rx/8,by==ry/8;
        assert(by as int*h+bx<h*t) by(nonlinear_arith) requires bx<h,by<t,h>0;
        assert(h*t<=per);
        let b=base+(ry/8)*h+rx/8;
        assert(b as int*64+(ry%8)*8+rx%8<total(v@)*64) by(nonlinear_arith)
            requires b<total(v@),ry%8<8,rx%8<8;
        b*64+(ry%8)*8+rx%8
    } else {
        assert(c<=2 && per==h*t+2);
        assert(ry/t<8 && rx/h<8) by(nonlinear_arith) requires ry<t*8,rx<h*8,t>0,h>0;
        let b=base+h*t+c-1;
        assert(b as int*64+(ry/t)*8+rx/h<total(v@)*64) by(nonlinear_arith)
            requires b<total(v@),ry/t<8,rx/h<8;
        b*64+(ry/t)*8+rx/h
    }
}
// Within an aligned eight-pixel run, component samples are contiguous or
// repeated by the horizontal chroma factor. Compute the expensive base once.
pub(super) proof fn run_index(v:Seq<usize>,x:int,y:int,c:int,i:int)
    requires frame_ok(v),0<=x<v[12],0<=y<v[13],0<=c<v[14],x%8==0,
        0<=i<8,x+i<v[12],
    ensures index(v,x+i,y,c)==index(v,x,y,c)+(if c==0 {i} else {((x%(8*(v[15] as int)))%(v[15] as int)+i)/(v[15] as int)}),
{
    let h=v[15] as int;let mw=8*h;
    quotient_remainder(x,mw);quotient_remainder(x,8);
    let q=x/mw;let rx=x%mw;
    assert(rx==8*(x/8-h*q)) by(nonlinear_arith)
        requires x==mw*q+rx,mw==8*h,x==8*(x/8);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(rx,8,x/8-h*q,0);
    quotient_remainder(rx,8);
    assert(rx+i<mw) by(nonlinear_arith)
        requires rx==8*(rx/8),rx<mw,mw==8*h,0<=i<8;
    assert(x+i==q*mw+(rx+i)) by(nonlinear_arith) requires x==mw*q+rx;
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(x+i,mw,q,rx+i);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(rx+i,8,rx/8,i);
    if c>0 {
        quotient_remainder(rx,h);quotient_remainder(rx%h+i,h);
        let q=(rx%h+i)/h;let r=(rx%h+i)%h;
        assert(rx+i==h*(rx/h+q)+r) by(nonlinear_arith)
            requires rx==h*(rx/h)+rx%h,rx%h+i==h*q+r;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(rx+i,h,rx/h+q,r);
    }
}

// For the common non-subsampled RGB layout, one MCU contains three adjacent
// blocks.  Expose that simple address calculation to the renderer so its hot
// loop does not repeat the generic coordinate mapping for every component.
pub(super) proof fn rgb_run(v:Seq<usize>,x:int,y:int)
    requires frame_ok(v),v[14]==3,v[15]==1,v[16]==1,
        0<=x<v[12],0<=y<v[13],x%8==0,x+8<=v[12],
    ensures {
        let a=across(v);let base=((y/8)*a+x/8)*192+(y%8)*8;
        &&& index(v,x,y,0)==base
        &&& index(v,x,y,1)==base+64
        &&& index(v,x,y,2)==base+128
        &&& base+136<=total(v)*64
    },
{
    let a=across(v);let down=(v[13]+7)/8;let mx=x/8;let my=y/8;
    assert(mx<a) by(nonlinear_arith)
        requires x<v[12],mx==x/8,a==(v[12]+7)/8;
    assert(my<down) by(nonlinear_arith)
        requires y<v[13],my==y/8,down==(v[13]+7)/8;
    assert((my*a+mx)*3+3<=a*down*3) by(nonlinear_arith)
        requires 0<=mx<a,0<=my<down,a>0,down>0;
    quotient_remainder(x,8);quotient_remainder(y,8);
    assert(x%8==0);
    assert(total(v)==a*down*3);
    assert((y%8)*8+8<=64) by(nonlinear_arith) requires 0<=y%8<8;
}

pub(super) open spec fn rgb_mcu(w:int,k:int)->int {
    let p=k/3;
    (p/w/8)*(w/8)+(p%w)/8
}

pub(super) open spec fn rgb_row(w:int,k:int)->int {(k/3/w)%8}

pub(super) open spec fn rgb_span(w:int,mcu:int,row:int)->int {
    ((mcu/(w/8)*8+row)*w+(mcu%(w/8))*8)*3
}

pub(super) proof fn rgb_grid(v:Seq<usize>)
    requires frame_ok(v),v[14]==3,v[15]==1,v[16]==1,v[12]%8==0,v[13]%8==0,
    ensures across(v)==v[12] as int/8,0<across(v),
        total(v)==3*(v[12] as int/8)*(v[13] as int/8),
        total(v)/3==(v[12] as int/8)*(v[13] as int/8),
        64*total(v)==v[12] as int*v[13]*3,
{
    let w=v[12] as int;let h=v[13] as int;
    quotient_remainder(w,8);quotient_remainder(h,8);
    assert(w==8*(w/8) && h==8*(h/8));
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(w+7,8,w/8,7);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(h+7,8,h/8,7);
    assert(per_mcu(v)==3);
    assert(total(v)==(w/8)*(h/8)*3);
    assert(total(v)==3*(w/8)*(h/8)) by(nonlinear_arith)
        requires total(v)==(w/8)*(h/8)*3;
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(total(v),3,(w/8)*(h/8),0);
    assert(64*total(v)==w*h*3) by(nonlinear_arith)
        requires total(v)==3*(w/8)*(h/8),w==8*(w/8),h==8*(h/8);
}

pub(super) proof fn rgb_index_formula(v:Seq<usize>,x:int,y:int,c:int)
    requires frame_ok(v),v[14]==3,v[15]==1,v[16]==1,
        0<=x<v[12],0<=y<v[13],0<=c<3,
    ensures index(v,x,y,c)==(((y/8)*across(v)+x/8)*3+c)*64+(y%8)*8+x%8,
{
    quotient_remainder(x,8);quotient_remainder(y,8);
    if c==0 {} else if c==1 {} else {assert(c==2);}
}

pub(super) proof fn rgb_pixel_mcu(v:Seq<usize>,k:int)
    requires frame_ok(v),v[14]==3,v[15]==1,v[16]==1,
        v[12]%8==0,v[13]%8==0,0<=k<v[12]*v[13]*3,
    ensures 0<=rgb_mcu(v[12] as int,k)<total(v)/3,
        0<=k/3%(v[12] as int)<v[12],0<=k/3/(v[12] as int)<v[13],
{
    rgb_grid(v);
    let w=v[12] as int;let h=v[13] as int;
    let p=k/3;let x=p%w;let y=p/w;
    quotient_remainder(k,3);quotient_remainder(p,w);
    assert(0<=y<h) by(nonlinear_arith)
        requires p==y*w+x,w>0,0<=x<w,k==p*3+k%3,0<=k<w*h*3,0<=k%3<3;
    quotient_remainder(w,8);quotient_remainder(h,8);
    quotient_remainder(x,8);quotient_remainder(y,8);
    assert(0<=x/8<w/8 && 0<=y/8<h/8);
    assert(0<=(y/8)*(w/8)+x/8<(w/8)*(h/8)) by(nonlinear_arith)
        requires 0<=x/8<w/8,0<=y/8<h/8,w/8>0;
}

// A row of an aligned MCU spans exactly eight interleaved RGB pixels.
pub(super) proof fn rgb_span_matches(v:Seq<usize>,mcu:int,row:int,k:int)
    requires frame_ok(v),v[14]==3,v[15]==1,v[16]==1,
        v[12]%8==0,v[13]%8==0,0<=mcu<total(v)/3,0<=row<8,0<=k<v[12]*v[13]*3,
    ensures {
        let w=v[12] as int;let start=rgb_span(w,mcu,row);
        &&& (start<=k<start+24)==(rgb_mcu(w,k)==mcu && rgb_row(w,k)==row)
        &&& start<=k<start+24 ==> {
            let offset=k-start;let c=offset%3;
            &&& k%3==c
            &&& index(v,k/3%w,k/3/w,c)==(mcu*3+c)*64+row*8+offset/3
        }
    },
{
    rgb_grid(v);rgb_pixel_mcu(v,k);
    let w=v[12] as int;let a=w/8;let h=v[13] as int;
    let my=mcu/a;let mx=mcu%a;
    let x0=mx*8;let y0=my*8+row;
    let start=rgb_span(w,mcu,row);
    quotient_remainder(mcu,a);quotient_remainder(w,8);quotient_remainder(h,8);
    assert(my<h/8) by(nonlinear_arith)
        requires mcu<a*(h/8),a>0,mcu==my*a+mx,0<=mx<a;
    let p=k/3;let x=p%w;let y=p/w;let c=k%3;
    quotient_remainder(k,3);quotient_remainder(p,w);quotient_remainder(x,8);quotient_remainder(y,8);
    if start<=k<start+24 {
        let offset=k-start;
        let dx=offset/3;let c0=offset%3;
        quotient_remainder(offset,3);
        assert(0<=dx<8);
        assert(k==((y0*w+x0)+dx)*3+c0) by(nonlinear_arith)
            requires k==start+offset,start==(y0*w+x0)*3,offset==dx*3+c0;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(k,3,y0*w+x0+dx,c0);
        assert(x0+dx<w) by(nonlinear_arith)
            requires x0==mx*8,mx<a,w==8*a,0<=dx<8;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(p,w,y0,x0+dx);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(x,8,mx,dx);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(y,8,my,row);
        rgb_index_formula(v,x,y,c);
    } else if rgb_mcu(w,k)==mcu && rgb_row(w,k)==row {
        assert(0<=x/8<a);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(mcu,a,y/8,x/8);
        assert(x==x0+x%8 && y==y0);
        assert(k==start+3*(x%8)+c) by(nonlinear_arith)
            requires k==p*3+c,p==y*w+x,x==x0+x%8,y==y0,start==(y0*w+x0)*3;
        assert(false);
    }
}

}
