//! Lane composition for VP8L spans; codec semantics remain checked here.
use super::*;
use crate::webp_pixels::Pixel;
use crate::webp_predict as pred;
verus! {
#[inline(always)]
pub(super) fn predict12(residual:Pixel,left:Pixel,top:Pixel,top_left:Pixel) -> (r:Pixel)
    ensures r==pred::sum(residual,pred::prediction(12,left,top,top_left,[0u8,0,0,0])),
{
    let p=verified_tiff_simd::clamp_add_sub(left,top,top_left);
    verified_tiff_simd::add_bytes(residual,p)
}
#[inline(always)]
fn widen(a:[u8;4]) -> (r:[i32;4])
    ensures forall|j:int|0<=j<4 ==> #[trigger] r@[j]==a@[j] as int,
{[a[0] as i32,a[1] as i32,a[2] as i32,a[3] as i32]}
#[inline(always)]
pub(super) fn color4(p:[Pixel;4],m:Pixel) -> (r:[Pixel;4])
    ensures forall|j:int|0<=j<4 ==> #[trigger] r@[j]==pred::color(p@[j],m),
{
    use verified_tiff_simd::{add,signed_product_shift5,wrap_bytes};
    let g=[p[0][1],p[1][1],p[2][1],p[3][1]];
    let red=[p[0][0],p[1][0],p[2][0],p[3][0]];let blue=[p[0][2],p[1][2],p[2][2],p[3][2]];
    let dr=signed_product_shift5([m[2];4],g);
    let red=wrap_bytes(add(widen(red),dr));
    let db=signed_product_shift5([m[1];4],g);let rb=signed_product_shift5([m[0];4],red);
    let blue=wrap_bytes(add(add(widen(blue),db),rb));
    [[red[0],p[0][1],blue[0],p[0][3]],[red[1],p[1][1],blue[1],p[1][3]],
     [red[2],p[2][1],blue[2],p[2][3]],[red[3],p[3][1],blue[3],p[3][3]]]
}
#[inline(always)]
pub(super) fn green4(p:[Pixel;4]) -> (r:[Pixel;4])
    ensures forall|j:int|0<=j<4 ==> #[trigger] r@[j]==pred::green(p@[j]),
{
    let a=[packed(p[0]),packed(p[1]),packed(p[2]),packed(p[3])];
    let v=verified_tiff_simd::add_second_byte(a);
    let r=[unpack(v[0]),unpack(v[1]),unpack(v[2]),unpack(v[3])];
    assert forall|j:int|0<=j<4 implies #[trigger] r@[j]==pred::green(p@[j]) by {
        assert(r@[j]@ =~= pred::green(p@[j])@);
    }
    r
}
#[inline(always)]
pub(super) fn packed(p:Pixel) -> (v:u32)
    ensures forall|k:int|0<=k<4 ==> #[trigger] verified_tiff_simd::byte(v,k)==p@[k] as int,
{
    let v=p[0] as u32 | (p[1] as u32)<<8 | (p[2] as u32)<<16 | (p[3] as u32)<<24;
    assert forall|k:int|0<=k<4 implies #[trigger] verified_tiff_simd::byte(v,k)==p@[k] as int by {
        let a=p[0];let b=p[1];let c=p[2];let d=p[3];let j=k as u32;
        assert(((v>>(8*j))&255)==(if j==0{a as u32}else if j==1{b as u32}else if j==2{c as u32}else{d as u32}))
            by(bit_vector) requires j<4,v==(a as u32|(b as u32)<<8|(c as u32)<<16|(d as u32)<<24);
    }
    v
}
#[inline(always)]
pub(super) fn unpack(v:u32) -> (p:Pixel)
    ensures forall|k:int|0<=k<4 ==> #[trigger] p@[k] as int==verified_tiff_simd::byte(v,k),
{
    let p=[v as u8,(v>>8) as u8,(v>>16) as u8,(v>>24) as u8];
    assert forall|k:int|0<=k<4 implies #[trigger] p@[k] as int==verified_tiff_simd::byte(v,k) by {
        let j=k as u32;
        assert((if j==0{v as u8}else if j==1{(v>>8) as u8}else if j==2{(v>>16) as u8}else{(v>>24) as u8}) as u32
            ==(v>>(8*j))&255) by(bit_vector) requires j<4;
    }
    p
}
#[verifier::opaque]
pub(super) open spec fn chain12(p:[Pixel;4],top:[Pixel;4],left:Pixel,tl:Pixel) -> [Pixel;4] {
    let a=pred::sum(p[0],pred::prediction(12,left,top[0],tl,[0u8,0,0,0]));
    let b=pred::sum(p[1],pred::prediction(12,a,top[1],top[0],[0u8,0,0,0]));
    let c=pred::sum(p[2],pred::prediction(12,b,top[2],top[1],[0u8,0,0,0]));
    let d=pred::sum(p[3],pred::prediction(12,c,top[3],top[2],[0u8,0,0,0]));
    [a,b,c,d]
}
pub(super) proof fn chain12_at(p:[Pixel;4],top:[Pixel;4],left:Pixel,tl:Pixel,r:[Pixel;4],j:int)
    requires 0<=j<4,r==chain12(p,top,left,tl),
    ensures r@[j]==pred::sum(p@[j],pred::prediction(12,if j==0{left}else{r@[j-1]},top@[j],if j==0{tl}else{top@[j-1]},[0u8,0,0,0])),
{reveal(chain12);if j==0 {}else if j==1 {}else if j==2 {}else{}}
#[inline(always)]
pub(super) fn predict12x4(p:[Pixel;4],top:[Pixel;4],left:Pixel,tl:Pixel) -> (r:[Pixel;4])
    ensures r==chain12(p,top,left,tl),
{
    let a=[packed(p[0]),packed(p[1]),packed(p[2]),packed(p[3])];
    let t=[packed(top[0]),packed(top[1]),packed(top[2]),packed(top[3])];
    let l=packed(left);let b=packed(tl);
    let v=verified_tiff_simd::clamp_add_sub_chain(a,t,l,b);
    let r=[unpack(v[0]),unpack(v[1]),unpack(v[2]),unpack(v[3])];
    assert forall|j:int|0<=j<4 implies #[trigger] r@[j]==pred::sum(p@[j],pred::prediction(12,
        if j==0{left}else{r@[j-1]},top@[j],if j==0{tl}else{top@[j-1]},[0u8,0,0,0])) by {
        assert forall|k:int|0<=k<4 implies r@[j]@[k]==pred::sum(p@[j],pred::prediction(12,
            if j==0{left}else{r@[j-1]},top@[j],if j==0{tl}else{top@[j-1]},[0u8,0,0,0]))@[k] by {};
        assert(r@[j]@ =~= pred::sum(p@[j],pred::prediction(12,if j==0{left}else{r@[j-1]},top@[j],if j==0{tl}else{top@[j-1]},[0u8,0,0,0]))@);
    }
    reveal(chain12);
    let ghost model=chain12(p,top,left,tl);
    assert(r@[0]==model@[0]);assert(r@[1]==model@[1]);assert(r@[2]==model@[2]);assert(r@[3]==model@[3]);
    assert(r@ =~= model@);
    r
}

}
