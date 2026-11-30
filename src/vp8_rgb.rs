//! RGB output shares the existing VP8 samples without an RGBA image pass.
use super::*;
use crate::vp8_color as color;
verus! {
#[verifier::opaque]
pub(super) open spec fn component(p:Seq<u8>,pw:usize,ph:usize,w:usize,h:usize,k:usize,c:int) -> u8 {
    color::sample(p,pw,ph,w,h,k)@[c]
}
proof fn sampled_component(p:Seq<u8>,pw:usize,ph:usize,w:usize,h:usize,k:usize,pixel:[u8;4])
    requires pixel==color::sample(p,pw,ph,w,h,k),
    ensures forall|c:int|0<=c<3 ==> #[trigger] pixel@[c]==component(p,pw,ph,w,h,k,c),
{reveal(component);}
proof fn packed_components(p:Seq<u8>,pw:usize,ph:usize,w:usize,h:usize,at:int,bytes:Seq<u8>,n:int)
    requires 0<=at,0<=n,at+n<=usize::MAX,bytes.len()==3*n,
        forall|j:int,c:int|0<=j<n && 0<=c<3 ==> #[trigger] bytes[3*j+c]==color::sample(p,pw,ph,w,h,(at+j) as usize)@[c],
    ensures forall|j:int,c:int|0<=j<n && 0<=c<3 ==> #[trigger] bytes[3*j+c]==component(p,pw,ph,w,h,(at+j) as usize,c),
{reveal(component);}
#[inline(always)]
fn write_pixel(out:&mut[u8],x:usize,p:[u8;4])
    requires 3*x+3<=old(out).len(),x<=16383,
    ensures final(out).len()==old(out).len(),
        forall|c:int|0<=c<3 ==> #[trigger] final(out)@[3*x+c]==p@[c],
        forall|j:int|0<=j<old(out).len() && !(3*x<=j<3*x+3) ==> #[trigger] final(out)@[j]==old(out)@[j],
{
    out[3*x]=p[0];out[3*x+1]=p[1];out[3*x+2]=p[2];
}
#[inline(always)]
fn pack8(p:[[u8;4];8]) -> (r:[u8;24])
    ensures forall|j:int,c:int|0<=j<8 && 0<=c<3 ==> #[trigger] r@[3*j+c]==p@[j]@[c],
{
    let r=[p[0][0],p[0][1],p[0][2],p[1][0],p[1][1],p[1][2],p[2][0],p[2][1],p[2][2],p[3][0],p[3][1],p[3][2],p[4][0],p[4][1],p[4][2],p[5][0],p[5][1],p[5][2],p[6][0],p[6][1],p[6][2],p[7][0],p[7][1],p[7][2]];
    assert forall|j:int,c:int|0<=j<8 && 0<=c<3 implies #[trigger] r@[3*j+c]==p@[j]@[c] by {
        if j==0{}else if j==1{}else if j==2{}else if j==3{}else if j==4{}else if j==5{}else if j==6{}else{}
        if c==0{}else if c==1{}else{}
    }
    r
}
proof fn position(w:usize,h:usize,y:usize,x:usize)
    requires 1<=w<=16383,1<=h<=16383,y<h,x<w,
    ensures 0<=y as int*w+x<w as int*h<=268435456,0<=y as int*w<=268435456,
{assert(0<=y as int*w+x<w as int*h<=268435456) by(nonlinear_arith) requires 1<=w<=16383,1<=h<=16383,y<h,x<w;}
#[inline(always)]
#[verifier::spinoff_prover]
fn row(p:&[u8],pw:usize,ph:usize,w:usize,h:usize,y:usize,start:usize,out:&mut[u8],lanes:bool)
    requires 1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
        y<h,start<=w,old(out).len()==3*w,pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),
        forall|j:int,c:int|0<=j<start && 0<=c<3 ==> #[trigger] old(out)@[3*j+c]==component(p@,pw,ph,w,h,(y*w+j) as usize,c),
    ensures final(out).len()==3*w,
        forall|j:int,c:int|0<=j<w && 0<=c<3 ==> #[trigger] final(out)@[3*j+c]==component(p@,pw,ph,w,h,(y*w+j) as usize,c),
{
    assert(0<=y as int*w && y as int*w+w<=268435456) by(nonlinear_arith) requires y<h,h<=16383,w<=16383;
    let base=y*w;
    assert(base==w as int*y) by(nonlinear_arith) requires base==y*w;
    let mut x=start;
    if lanes && x<w && x%2!=0 {
        let pixel=color::pixel_xy(p,pw,ph,w,h,x,y);proof {sampled_component(p@,pw,ph,w,h,(y*w+x) as usize,pixel);}
        write_pixel(out,x,pixel);x+=1;
    }
    while lanes && w-x>=8
        invariant 1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,y<h,
            pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),base as int==y as int*w,base as int==w as int*y,base as int+w<=268435456,
            x<=w,out.len()==3*w,lanes && x<w ==> x%2==0,
            forall|j:int,c:int|0<=j<x && 0<=c<3 ==> #[trigger] out@[3*j+c]==component(p@,pw,ph,w,h,(y*w+j) as usize,c),
        decreases w-x,
    {
        proof {position(w,h,y,x);}
        let pixels=color::pixels8(p,pw,ph,w,h,base+x,x,y);
        proof {assert forall|j:int,c:int|0<=j<8 && 0<=c<3 implies #[trigger] pixels@[j]@[c]==component(p@,pw,ph,w,h,(base+x+j) as usize,c) by {sampled_component(p@,pw,ph,w,h,(base+x+j) as usize,pixels@[j]);}}
        let bytes=pack8(pixels);
        let (_,tail)=out.split_at_mut(3*x);let (span,_)=tail.split_at_mut(24);span.copy_from_slice(&bytes);
        assert forall|j:int,c:int|x<=j<x+8 && 0<=c<3 implies #[trigger] out@[3*j+c]==component(p@,pw,ph,w,h,(y*w+j) as usize,c) by {
            assert(bytes@[3*(j-x)+c]==pixels@[j-x]@[c]);
        }
        x+=8;
    }
    while x<w
        invariant 1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,y<h,
            pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),base as int==y as int*w,base as int==w as int*y,base as int+w<=268435456,
            x<=w,out.len()==3*w,
            forall|j:int,c:int|0<=j<x && 0<=c<3 ==> #[trigger] out@[3*j+c]==component(p@,pw,ph,w,h,(y*w+j) as usize,c),
        decreases w-x,
    {
        let pixel=color::pixel_xy(p,pw,ph,w,h,x,y);proof {sampled_component(p@,pw,ph,w,h,(y*w+x) as usize,pixel);}
        write_pixel(out,x,pixel);x+=1;
    }
}
#[inline(always)]
#[verifier::spinoff_prover]
fn group32(p:&[u8],pw:usize,ph:usize,w:usize,h:usize,x:usize,y:usize,first:&mut[u8],second:&mut[u8])
    requires 1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
        x%2==1,y%2==1,x as int+32<w,y as int+1<h,pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),old(first).len()==96,old(second).len()==96,
    ensures final(first).len()==96,final(second).len()==96,
        forall|j:int,c:int|0<=j<32 && 0<=c<3 ==> #[trigger] final(first)@[3*j+c]==component(p@,pw,ph,w,h,(y*w+x+j) as usize,c),
        forall|j:int,c:int|0<=j<32 && 0<=c<3 ==> #[trigger] final(second)@[3*j+c]==component(p@,pw,ph,w,h,((y+1)*w+x+j) as usize,c),
{
    crate::vp8_pairs::render_rgb(p,pw,ph,w,h,x,y,first,second);
    assert forall|j:int,c:int|0<=j<32 && 0<=c<3 implies #[trigger] first@[3*j+c]==color::sample(p@,pw,ph,w,h,(y*w+x+j) as usize)@[c] by {vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(3*j+c,3,j,c);}
    assert forall|j:int,c:int|0<=j<32 && 0<=c<3 implies #[trigger] second@[3*j+c]==color::sample(p@,pw,ph,w,h,((y+1)*w+x+j) as usize)@[c] by {vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(3*j+c,3,j,c);}
    assert(y*w+x+32<=268435456 && (y+1)*w+x+32<=268435456) by(nonlinear_arith) requires y+2<=h,h<=16383,w<=16383,x+32<w;
    proof {packed_components(p@,pw,ph,w,h,y*w+x,first@,32);packed_components(p@,pw,ph,w,h,(y+1)*w+x,second@,32);}
}
#[inline(always)]
#[verifier::spinoff_prover]
fn group_end(p:&[u8],pw:usize,ph:usize,w:usize,h:usize,x:usize,y:usize,first:&mut[u8],second:&mut[u8])
    requires 1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
        x%2==1,y%2==1,x<w,w-x<=32,y as int+1<h,pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),old(first).len()==3*(w-x),old(second).len()==3*(w-x),
    ensures final(first).len()==3*(w-x),final(second).len()==3*(w-x),
        forall|j:int,c:int|0<=j<w-x && 0<=c<3 ==> #[trigger] final(first)@[3*j+c]==component(p@,pw,ph,w,h,(y*w+x+j) as usize,c),
        forall|j:int,c:int|0<=j<w-x && 0<=c<3 ==> #[trigger] final(second)@[3*j+c]==component(p@,pw,ph,w,h,((y+1)*w+x+j) as usize,c),
{
    crate::vp8_pairs::render_rgb_end(p,pw,ph,w,h,x,y,first,second);
    assert forall|j:int,c:int|0<=j<w-x && 0<=c<3 implies #[trigger] first@[3*j+c]==color::sample(p@,pw,ph,w,h,(y*w+x+j) as usize)@[c] by {vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(3*j+c,3,j,c);}
    assert forall|j:int,c:int|0<=j<w-x && 0<=c<3 implies #[trigger] second@[3*j+c]==color::sample(p@,pw,ph,w,h,((y+1)*w+x+j) as usize)@[c] by {vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(3*j+c,3,j,c);}
    assert(y*w+x+(w-x)<=268435456 && (y+1)*w+x+(w-x)<=268435456) by(nonlinear_arith) requires y+2<=h,h<=16383,w<=16383,x<w;
    proof {packed_components(p@,pw,ph,w,h,y*w+x,first@,(w-x) as int);packed_components(p@,pw,ph,w,h,(y+1)*w+x,second@,(w-x) as int);}
}
#[inline(always)]
#[verifier::spinoff_prover]
fn pair_rows(p:&[u8],pw:usize,ph:usize,w:usize,h:usize,y:usize,first:&mut[u8],second:&mut[u8])
    requires 34<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
        y%2==1,y as int+1<h,old(first).len()==3*w,old(second).len()==3*w,pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),
    ensures final(first).len()==3*w,final(second).len()==3*w,
        forall|j:int,c:int|0<=j<w && 0<=c<3 ==> #[trigger] final(first)@[3*j+c]==component(p@,pw,ph,w,h,(y*w+j) as usize,c),
        forall|j:int,c:int|0<=j<w && 0<=c<3 ==> #[trigger] final(second)@[3*j+c]==component(p@,pw,ph,w,h,((y+1)*w+j) as usize,c),
{
    assert(0<=y as int*w && (y as int+2)*w<=268435456 && (y as int+1)*w<=268435456) by(nonlinear_arith) requires y+2<=h,h<=16383,w<=16383;
    let a=color::pixel_xy(p,pw,ph,w,h,0,y);let b=color::pixel_xy(p,pw,ph,w,h,0,y+1);
    proof {sampled_component(p@,pw,ph,w,h,(y*w) as usize,a);sampled_component(p@,pw,ph,w,h,((y+1)*w) as usize,b);}
    write_pixel(first,0,a);write_pixel(second,0,b);
    let mut x=1usize;
    while w-x>32
        invariant (y+2)*w<=268435456,34<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,y%2==1,y+1<h,
            pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),1<=x<w,x%2==1,first.len()==3*w,second.len()==3*w,
            forall|j:int,c:int|0<=j<x && 0<=c<3 ==> #[trigger] first@[3*j+c]==component(p@,pw,ph,w,h,(y*w+j) as usize,c),
            forall|j:int,c:int|0<=j<x && 0<=c<3 ==> #[trigger] second@[3*j+c]==component(p@,pw,ph,w,h,((y+1)*w+j) as usize,c),
        decreases w-x,
    {
        let ghost before_a=first@;let ghost before_b=second@;
        assert forall|j:int,c:int|0<=j<x && 0<=c<3 implies #[trigger] before_a[3*j+c]==component(p@,pw,ph,w,h,(y*w+j) as usize,c) && before_b[3*j+c]==component(p@,pw,ph,w,h,((y+1)*w+j) as usize,c) by {};
        let ghost mut a=Seq::<u8>::empty();let ghost mut b=Seq::<u8>::empty();
        {
            let target_a=&mut first[3*x..3*x+96];let target_b=&mut second[3*x..3*x+96];
            group32(p,pw,ph,w,h,x,y,target_a,target_b);
            proof {a=target_a@;b=target_b@;}
        }
        assert(first@.subrange(3*x as int,3*x+96)==a && second@.subrange(3*x as int,3*x+96)==b);
        assert forall|j:int,c:int|0<=j<x+32 && 0<=c<3 implies #[trigger] first@[3*j+c]==component(p@,pw,ph,w,h,(y*w+j) as usize,c) && second@[3*j+c]==component(p@,pw,ph,w,h,((y+1)*w+j) as usize,c) by {
            if j<x {assert(first@[3*j+c]==before_a[3*j+c] && second@[3*j+c]==before_b[3*j+c]);}
            else {
                assert(first@[3*j+c]==a[3*(j-x)+c] && second@[3*j+c]==b[3*(j-x)+c]);
                assert(a[3*(j-x)+c]==component(p@,pw,ph,w,h,(y*w+x+(j-x)) as usize,c));
                assert(b[3*(j-x)+c]==component(p@,pw,ph,w,h,((y+1)*w+x+(j-x)) as usize,c));
            }
        }
        // Give each row its own trigger; callers can query either independently.
        assert forall|j:int,c:int|0<=j<x+32 && 0<=c<3 implies #[trigger] second@[3*j+c]==component(p@,pw,ph,w,h,((y+1)*w+j) as usize,c) by {
            assert(first@[3*j+c]==component(p@,pw,ph,w,h,(y*w+j) as usize,c));
        }
        x+=32;
    }
    let ghost before_a=first@;let ghost before_b=second@;
    assert forall|j:int,c:int|0<=j<x && 0<=c<3 implies #[trigger] before_a[3*j+c]==component(p@,pw,ph,w,h,(y*w+j) as usize,c) && before_b[3*j+c]==component(p@,pw,ph,w,h,((y+1)*w+j) as usize,c) by {};
    let ghost mut a=Seq::<u8>::empty();let ghost mut b=Seq::<u8>::empty();
    {
        let target_a=&mut first[3*x..3*w];let target_b=&mut second[3*x..3*w];
        group_end(p,pw,ph,w,h,x,y,target_a,target_b);
        proof {a=target_a@;b=target_b@;}
    }
    assert(first@.subrange(3*x as int,3*w as int)==a && second@.subrange(3*x as int,3*w as int)==b);
    assert forall|j:int,c:int|0<=j<w && 0<=c<3 implies #[trigger] first@[3*j+c]==component(p@,pw,ph,w,h,(y*w+j) as usize,c) && second@[3*j+c]==component(p@,pw,ph,w,h,((y+1)*w+j) as usize,c) by {
        if j<x {assert(first@[3*j+c]==before_a[3*j+c] && second@[3*j+c]==before_b[3*j+c]);}
        else {
            assert(first@[3*j+c]==a[3*(j-x)+c] && second@[3*j+c]==b[3*(j-x)+c]);
            assert(a[3*(j-x)+c]==component(p@,pw,ph,w,h,(y*w+x+(j-x)) as usize,c));
            assert(b[3*(j-x)+c]==component(p@,pw,ph,w,h,((y+1)*w+x+(j-x)) as usize,c));
        }
    }
    assert forall|j:int,c:int|0<=j<w && 0<=c<3 implies #[trigger] second@[3*j+c]==component(p@,pw,ph,w,h,((y+1)*w+j) as usize,c) by {
        assert(first@[3*j+c]==component(p@,pw,ph,w,h,(y*w+j) as usize,c));
    }
}
#[inline(always)]
#[verifier::spinoff_prover]
fn pair(p:&[u8],pw:usize,ph:usize,w:usize,h:usize,y:usize,out:&mut[u8])
    requires 34<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
        y%2==1,y as int+1<h,old(out).len()==6*w,pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),
    ensures final(out).len()==6*w,
        forall|j:int,c:int|0<=j<w && 0<=c<3 ==> #[trigger] final(out)@[3*j+c]==component(p@,pw,ph,w,h,(y*w+j) as usize,c),
        forall|j:int,c:int|0<=j<w && 0<=c<3 ==> #[trigger] final(out)@[3*w+3*j+c]==component(p@,pw,ph,w,h,((y+1)*w+j) as usize,c),
{
    let ghost mut a=Seq::<u8>::empty();let ghost mut b=Seq::<u8>::empty();
    {let (first,second)=out.split_at_mut(3*w);pair_rows(p,pw,ph,w,h,y,first,second);proof {a=first@;b=second@;}}
    assert(out@.subrange(0,3*w as int)==a && out@.subrange(3*w as int,6*w as int)==b);
    assert forall|j:int,c:int|0<=j<w && 0<=c<3 implies #[trigger] out@[3*j+c]==component(p@,pw,ph,w,h,(y*w+j) as usize,c) by {assert(out@[3*j+c]==a[3*j+c]);}
    assert forall|j:int,c:int|0<=j<w && 0<=c<3 implies #[trigger] out@[3*w+3*j+c]==component(p@,pw,ph,w,h,((y+1)*w+j) as usize,c) by {assert(out@[3*w+3*j+c]==b[3*j+c]);}
}

#[verifier::spinoff_prover]
pub(super) fn render(p:&[u8],pw:usize,ph:usize,w:usize,h:usize,out:&mut[u8])
    requires 1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
        old(out).len()>=3*w*h,pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),
    ensures final(out).len()==old(out).len(),
        forall|j:int,c:int|0<=j<w as int*h && 0<=c<3 ==> #[trigger] final(out)@[3*j+c]==component(p@,pw,ph,w,h,j as usize,c),
        forall|j:int|3*w*h<=j<old(out).len() ==> #[trigger] final(out)@[j]==old(out)@[j],
{
    assert(w*h<=268435456) by(nonlinear_arith) requires w<=16383,h<=16383;
    let n=w*h;let lanes=verified_tiff_simd::available();let mut y=0usize;let mut base=0usize;
    assert(3*n==3*w*h) by(nonlinear_arith) requires n==w*h;
    while y<h
        invariant 1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
            pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),
            y<=h,base==y as int*w,base<=n,n==w*h,n<=268435456,out.len()==old(out).len(),out.len()>=3*n,
            forall|j:int,c:int|0<=j<base && 0<=c<3 ==> #[trigger] out@[3*j+c]==component(p@,pw,ph,w,h,j as usize,c),
            forall|j:int|3*n<=j<out.len() ==> #[trigger] out@[j]==old(out)@[j],
        decreases h-y,
    {
        if lanes && y%2==1 && y+1<h && w>=34 {
            assert(base+2*w<=n) by(nonlinear_arith) requires base==y*w,y+2<=h,n==w*h,w>0;
            let ghost before=out@;
            assert forall|j:int,c:int|0<=j<base && 0<=c<3 implies #[trigger] before[3*j+c]==component(p@,pw,ph,w,h,j as usize,c) by {};
            let ghost mut written=Seq::<u8>::empty();
            {
            let span=&mut out[3*base..3*base+6*w];
            pair(p,pw,ph,w,h,y,span);
            assert forall|j:int,c:int|base<=j<base+2*w && 0<=c<3 implies #[trigger] span@[3*(j-base)+c]==component(p@,pw,ph,w,h,j as usize,c) by {
                if j<base+w {
                    assert(y*w+(j-base)==j);
                    assert(span@[3*(j-base)+c]==component(p@,pw,ph,w,h,(y*w+(j-base)) as usize,c));
                }else{
                    assert((y+1)*w+(j-base-w)==j) by(nonlinear_arith) requires base==y*w;
                    assert(span@[3*w+3*(j-base-w)+c]==component(p@,pw,ph,w,h,((y+1)*w+(j-base-w)) as usize,c));
                }
            }
            proof {written=span@;}
            }
            assert(out@.subrange(3*base as int,3*base+6*w)==written);
            assert forall|j:int,c:int|0<=j<base+2*w && 0<=c<3 implies #[trigger] out@[3*j+c]==component(p@,pw,ph,w,h,j as usize,c) by {
                if j<base {assert(out@[3*j+c]==before[3*j+c]);assert(before[3*j+c]==component(p@,pw,ph,w,h,j as usize,c));}
                else {assert(out@[3*j+c]==written[3*(j-base)+c]);assert(written[3*(j-base)+c]==component(p@,pw,ph,w,h,j as usize,c));}
            }
            assert(base+2*w==(y as int+2)*w) by(nonlinear_arith) requires base==y*w;
            base+=2*w;y+=2;
        }else{
            assert(base+w<=n) by(nonlinear_arith) requires base==y*w,y<h,n==w*h,w>0;
            let ghost before=out@;
            assert forall|j:int,c:int|0<=j<base && 0<=c<3 implies #[trigger] before[3*j+c]==component(p@,pw,ph,w,h,j as usize,c) by {};
            let ghost mut written=Seq::<u8>::empty();
            {
            let span=&mut out[3*base..3*base+3*w];
            row(p,pw,ph,w,h,y,0,span,lanes);
            assert forall|j:int,c:int|base<=j<base+w && 0<=c<3 implies #[trigger] span@[3*(j-base)+c]==component(p@,pw,ph,w,h,j as usize,c) by {
                assert(y*w+(j-base)==j);
            }
            proof {written=span@;}
            }
            assert(out@.subrange(3*base as int,3*base+3*w)==written);
            assert forall|j:int,c:int|0<=j<base+w && 0<=c<3 implies #[trigger] out@[3*j+c]==component(p@,pw,ph,w,h,j as usize,c) by {
                if j<base {assert(out@[3*j+c]==before[3*j+c]);assert(before[3*j+c]==component(p@,pw,ph,w,h,j as usize,c));}
                else {assert(out@[3*j+c]==written[3*(j-base)+c]);assert(written[3*(j-base)+c]==component(p@,pw,ph,w,h,j as usize,c));}
            }
            assert(base+w==(y as int+1)*w) by(nonlinear_arith) requires base==y*w;
            base+=w;y+=1;
        }
    }
    assert(base==n) by(nonlinear_arith) requires base==y*w,y==h,n==w*h;
}
}
