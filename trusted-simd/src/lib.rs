//! TRUSTED integer lane operations. Bodies are not verified by Verus.
//! Fixed values only: no caller pointers, buffer ranges, or codec decisions.
//! See docs/webp-simd.md and audit.json.
use vstd::prelude::*;
mod cpu;
verus! {
pub open spec fn bounded(a:[i32;4],limit:int) -> bool {
    forall|j:int|0<=j<4 ==> -limit<=#[trigger] a@[j]<=limit
}
pub open spec fn clipped(v:int) -> u8 {if v<0{0}else if v>255{255}else{v as u8}}
#[verifier::external_body]
#[inline(always)]
pub fn available() -> bool { cpu::available() }

// Exact fixed-point JPEG transform used by the verified decoder. The trusted
// implementation may vectorize it, but its contract is the same two-pass
// integer matrix and clipping rule as the verified scalar implementation.
pub open spec fn jpeg_basis(k:int) -> int {seq![11585int,16069,15137,13623,11585,9102,6270,3196,11585,13623,6270,-3196,-11585,-16069,-15137,-9102,11585,9102,-6270,-16069,-11585,3196,15137,13623,11585,3196,-15137,-9102,11585,13623,-6270,-16069,11585,-3196,-15137,9102,11585,-13623,-6270,16069,11585,-9102,-6270,16069,-11585,-3196,15137,-13623,11585,-13623,6270,3196,-11585,16069,-15137,9102,11585,-16069,15137,-13623,11585,-9102,6270,-3196][k]}
pub open spec fn jpeg_row(c:Seq<i64>,v:int,x:int,n:nat) -> int decreases n {
    if n==0 {0} else {jpeg_row(c,v,x,(n-1) as nat)+c[v*8+n-1] as int*jpeg_basis(x*8+n-1)}
}
pub open spec fn jpeg_col(c:Seq<i64>,y:int,x:int,n:nat) -> int decreases n {
    if n==0 {0} else {jpeg_col(c,y,x,(n-1) as nat)+jpeg_row(c,n as int-1,x,8)*jpeg_basis(y*8+n-1)}
}
pub open spec fn jpeg_sample(c:Seq<i64>,k:int) -> u8 {
    let v=jpeg_col(c,k/8,k%8,8)+137975824384;
    if v<=0 {0u8} else if v>=273804165120 {255u8} else {(v/1073741824) as u8}
}
#[verifier::external_body]
#[inline(always)]
pub fn jpeg_idct(c:&[i32;64]) -> (r:Option<[u8;64]>)
    requires forall|k:int|0<=k<64 ==> -524288<=#[trigger] c@[k]<=524288,
    ensures r.is_some() ==> forall|k:int|0<=k<64 ==>
        r.unwrap()@[k]==jpeg_sample(Seq::new(64,|i:int|c@[i] as i64),k),
{cpu::jpeg_idct(c)}
#[verifier::external_body]
#[inline(always)]
pub fn interleave_rgb64(red:&[u8;64],green:&[u8;64],blue:&[u8;64]) -> (r:[u8;192])
    ensures forall|j:int,c:int|0<=j<64 && 0<=c<3 ==>
        #[trigger] r@[3*j+c]==if c==0{red@[j]}else if c==1{green@[j]}else{blue@[j]},
{cpu::interleave_rgb64(red,green,blue)}
#[verifier::external_body]
#[inline(always)]
pub fn add(a:[i32;4],b:[i32;4]) -> (r:[i32;4])
    requires bounded(a,4000000),bounded(b,4000000),
    ensures forall|j:int|0<=j<4 ==> #[trigger] r@[j]==a@[j] as int+b@[j] as int,
{cpu::add(a,b)}
#[verifier::external_body]
#[inline(always)]
pub fn sub(a:[i32;4],b:[i32;4]) -> (r:[i32;4])
    requires bounded(a,4000000),bounded(b,4000000),
    ensures forall|j:int|0<=j<4 ==> #[trigger] r@[j]==a@[j] as int-b@[j] as int,
{cpu::sub(a,b)}
#[verifier::external_body]
#[inline(always)]
pub fn mul_shift16(a:[i32;4],c:u32) -> (r:[i32;4])
    requires bounded(a,1000000),c<=65535,
    ensures forall|j:int|0<=j<4 ==> #[trigger] r@[j]==(a@[j] as int*c as int)/65536,
{cpu::mul_shift16(a,c)}
#[verifier::external_body]
#[inline(always)]
pub fn shift3(a:[i32;4]) -> (r:[i32;4])
    ensures forall|j:int|0<=j<4 ==> #[trigger] r@[j]==(a@[j] as int)/8,
{cpu::shift3(a)}
#[verifier::external_body]
#[inline(always)]
pub fn mul_shift8(a:[u8;4],c:u16) -> (r:[i32;4])
    ensures forall|j:int|0<=j<4 ==> #[trigger] r@[j]==(a@[j] as int*c as int)/256,
{cpu::mul_shift8(a,c)}
#[verifier::external_body]
#[inline(always)]
pub fn pack_shift6(a:[i32;4]) -> (r:[u8;4])
    ensures forall|j:int|0<=j<4 ==> #[trigger] r@[j]==clipped(a@[j] as int/64),
{cpu::pack_shift6(a)}
pub open spec fn signed_byte(x:u8) -> int {if x<128{x as int}else{x as int-256}}
#[verifier::external_body]
#[inline(always)]
pub fn add_bytes(a:[u8;4],b:[u8;4]) -> (r:[u8;4])
    ensures forall|j:int|0<=j<4 ==> #[trigger] r@[j]==((a@[j] as int+b@[j] as int)%256) as u8,
{cpu::add_bytes(a,b)}
#[verifier::external_body]
#[inline(always)]
pub fn clamp_add_sub(a:[u8;4],b:[u8;4],c:[u8;4]) -> (r:[u8;4])
    ensures forall|j:int|0<=j<4 ==> #[trigger] r@[j]==clipped(a@[j] as int+b@[j] as int-c@[j] as int),
{cpu::clamp_add_sub(a,b,c)}
#[verifier::external_body]
#[inline(always)]
pub fn signed_product_shift5(a:[u8;4],b:[u8;4]) -> (r:[i32;4])
    ensures forall|j:int|0<=j<4 ==> #[trigger] r@[j]==signed_byte(a@[j])*signed_byte(b@[j])/32 && -512<=r@[j]<=512,
{cpu::signed_product_shift5(a,b)}
#[verifier::external_body]
#[inline(always)]
pub fn wrap_bytes(a:[i32;4]) -> (r:[u8;4])
    ensures forall|j:int|0<=j<4 ==> #[trigger] r@[j]==((a@[j] as int)%256) as u8,
{cpu::wrap_bytes(a)}
#[verifier::external_body]
#[inline(always)]
pub fn add_bytes16(a:[u8;16],b:[u8;16]) -> (r:[u8;16])
    ensures forall|j:int|0<=j<16 ==> #[trigger] r@[j]==((a@[j] as int+b@[j] as int)%256) as u8,
{cpu::add_bytes16(a,b)}

pub open spec fn byte(x:u32,k:int) -> int {((x>>((8*k) as u32))&255) as int}
pub open spec fn predicted(r:u32,l:u32,t:u32,tl:u32,k:int) -> int {
    (byte(r,k)+clipped(byte(l,k)+byte(t,k)-byte(tl,k)) as int)%256
}
#[verifier::external_body]
#[inline(always)]
pub fn add_second_byte(a:[u32;4]) -> (r:[u32;4])
    ensures forall|j:int,k:int|0<=j<4 && 0<=k<4 ==> #[trigger] byte(r@[j],k)==
        (byte(a@[j],k)+if k==0 || k==2 {byte(a@[j],1)} else {0})%256,
{cpu::add_second_byte(a)}
#[verifier::external_body]
#[inline(always)]
pub fn clamp_add_sub_chain(a:[u32;4],top:[u32;4],left:u32,top_left:u32) -> (r:[u32;4])
    ensures forall|j:int,k:int|0<=j<4 && 0<=k<4 ==> #[trigger] byte(r@[j],k)==
        predicted(a@[j],if j==0{left}else{r@[j-1]},top@[j],if j==0{top_left}else{top@[j-1]},k),
{cpu::clamp_add_sub_chain(a,top,left,top_left)}

pub open spec fn yuv_component(y:u8,u:u8,v:u8,k:int) -> u8 {
    let yy=y as int*19077/256;
    if k==0{clipped((yy+v as int*26149/256-14234)/64)}
    else if k==1{clipped((yy-u as int*6419/256-v as int*13320/256+8708)/64)}
    else if k==2{clipped((yy+u as int*33050/256-17685)/64)}else{255u8}
}
#[verifier::external_body]
#[inline(always)]
pub fn yuv8(y:[u8;8],u:[u8;8],v:[u8;8]) -> (r:[[u8;4];8])
    ensures forall|j:int,k:int|0<=j<8 && 0<=k<4 ==> #[trigger] r@[j]@[k]==yuv_component(y@[j],u@[j],v@[j],k),
{cpu::yuv8(y,u,v)}

#[verifier::external_body]
#[inline(always)]
pub fn pack_clipped(a:[i32;4]) -> (r:[u8;4])
    ensures forall|j:int|0<=j<4 ==> #[trigger] r@[j]==clipped(a@[j] as int),
{cpu::pack_clipped(a)}

#[verifier::external_body]
#[inline(always)]
pub fn upsample8(top:[u8;8],bottom:[u8;8],odd:bool) -> (r:[u8;8])
    ensures forall|j:int|0<=j<8 ==> #[trigger] r@[j] as int=={
        let lo=(j+1)/2;let hi=lo+1;
        let wx=if j%2==0{1int}else{3int};let wy=if odd{3int}else{1int};
        (wx*wy*top@[lo]+(4-wx)*wy*top@[hi]+wx*(4-wy)*bottom@[lo]+(4-wx)*(4-wy)*bottom@[hi]+8)/16
    },
{cpu::upsample8(top,bottom,odd)}

#[verifier::external_body]
#[inline(always)]
pub fn pack_clipped8(a:[i16;8]) -> (r:[u8;8])
    ensures forall|j:int|0<=j<8 ==> #[trigger] r@[j]==clipped(a@[j] as int),
{cpu::pack_clipped8(a)}
#[verifier::external_body]
#[inline(always)]
pub fn transpose8(a:[[u8;8];8]) -> (r:[[u8;8];8])
    ensures forall|i:int,j:int|0<=i<8 && 0<=j<8 ==> #[trigger] r@[i]@[j]==a@[j]@[i],
{cpu::transpose8(a)}

#[verifier::external_body]
#[inline(always)]
pub fn compact_rgb16(a:[u8;64]) -> (r:[u8;48])
    ensures forall|j:int|0<=j<48 ==> #[trigger] r@[j]==a@[(j/3)*4+j%3],
{cpu::compact_rgb16(a)}
#[verifier::external_body]
#[inline(always)]
pub fn premultiply4(a:[u8;16]) -> (r:[u8;16])
    ensures forall|j:int|0<=j<16 ==> #[trigger] r@[j]==
        if j%4==3{a@[j]}else{((a@[j] as int*a@[(j/4)*4+3] as int+127)/255) as u8},
{cpu::premultiply4(a)}

#[verifier::external_body]
#[inline(always)]
pub fn upsample_pair32(top:[u8;17],bottom:[u8;17]) -> (r:[[u8;32];2])
    ensures forall|row:int,j:int|0<=row<2 && 0<=j<32 ==> #[trigger] r@[row]@[j] as int=={
        let lo=j/2;let wx=if j%2==0{3int}else{1int};let wy=if row==0{3int}else{1int};
        (wx*wy*top@[lo]+(4-wx)*wy*top@[lo+1]+wx*(4-wy)*bottom@[lo]+(4-wx)*(4-wy)*bottom@[lo+1]+8)/16
    },
{cpu::upsample_pair32(top,bottom)}

#[verifier::external_body]
#[inline(always)]
pub fn clamp_add_sub16(a:[u8;16],b:[u8;16],c:[u8;16]) -> (r:[u8;16])
    ensures forall|j:int|0<=j<16 ==> #[trigger] r@[j]==clipped(a@[j] as int+b@[j] as int-c@[j] as int),
{cpu::clamp_add_sub16(a,b,c)}

#[verifier::external_body]
#[inline(always)]
pub fn byte_chain16(a:[u8;16],top:[u8;16],left:u8,top_left:u8) -> (r:[u8;16])
    ensures forall|j:int|0<=j<16 ==> #[trigger] r@[j]==((a@[j] as int+clipped(
        (if j==0{left as int}else{r@[j-1] as int})+top@[j] as int-(if j==0{top_left as int}else{top@[j-1] as int})) as int)%256) as u8,
{cpu::byte_chain16(a,top,left,top_left)}

#[verifier::external_body]
#[inline(always)]
pub fn add_quads16(a:[u8;16],b:[i32;4]) -> (r:[u8;16])
    requires bounded(b,4096),
    ensures forall|j:int|0<=j<16 ==> #[trigger] r@[j]==clipped(a@[j] as int+b@[j/4] as int),
{cpu::add_quads16(a,b)}

#[verifier::external_body]
#[inline(always)]
pub fn prefix_bytes16(a:[u8;16],seed:u8) -> (r:[u8;16])
    ensures forall|j:int|0<=j<16 ==> #[trigger] r@[j]==((a@[j] as int+(if j==0{seed as int}else{r@[j-1] as int}))%256) as u8,
{cpu::prefix_bytes16(a,seed)}

pub open spec fn edge_abs(v:int) -> int {if v<0{-v}else{v}}
pub open spec fn edge_bound(v:int,lo:int,hi:int) -> int {if v<lo{lo}else if v>hi{hi}else{v}}
pub open spec fn edge_div(v:int,d:int) -> int {(v+1048576)/d-1048576int/d}
pub open spec fn edge_component(t:[[u8;16];8],j:int,k:int,simple:bool,outer:bool,limit:u8,inner:u8,threshold:u8) -> u8 {
    let p3=t[0][j] as int;let p2=t[1][j] as int;let p1=t[2][j] as int;let p0=t[3][j] as int;
    let q0=t[4][j] as int;let q1=t[5][j] as int;let q2=t[6][j] as int;let q3=t[7][j] as int;
    let ok=4*edge_abs(p0-q0)+edge_abs(p1-q1)<=2*limit as int+1;
    let smooth=edge_abs(p3-p2)<=inner as int && edge_abs(p2-p1)<=inner as int && edge_abs(p1-p0)<=inner as int &&
        edge_abs(q3-q2)<=inner as int && edge_abs(q2-q1)<=inner as int && edge_abs(q1-q0)<=inner as int;
    if !ok || (!simple && !smooth){t[k][j]}else{
        let hev=edge_abs(p1-p0)>threshold as int || edge_abs(q1-q0)>threshold as int;
        if simple || hev {
            let a=3*(q0-p0)+edge_bound(p1-q1,-128,127);
            let a1=edge_bound(edge_div(a+4,8),-16,15);let a2=edge_bound(edge_div(a+3,8),-16,15);
            if k==3{clipped(p0+a2)}else if k==4{clipped(q0-a1)}else{t[k][j]}
        }else if outer{
            let a=edge_bound(3*(q0-p0)+edge_bound(p1-q1,-128,127),-128,127);
            let a1=edge_div(27*a+63,128);let a2=edge_div(18*a+63,128);let a3=edge_div(9*a+63,128);
            if k==1{clipped(p2+a3)}else if k==2{clipped(p1+a2)}else if k==3{clipped(p0+a1)}
            else if k==4{clipped(q0-a1)}else if k==5{clipped(q1-a2)}else if k==6{clipped(q2-a3)}else{t[k][j]}
        }else{
            let a=3*(q0-p0);let a1=edge_bound(edge_div(a+4,8),-16,15);let a2=edge_bound(edge_div(a+3,8),-16,15);let a3=edge_div(a1+1,2);
            if k==2{clipped(p1+a3)}else if k==3{clipped(p0+a2)}else if k==4{clipped(q0-a1)}else if k==5{clipped(q1-a3)}else{t[k][j]}
        }
    }
}
#[verifier::external_body]
#[inline(always)]
pub fn edge16(t:[[u8;16];8],simple:bool,outer:bool,limit:u8,inner:u8,threshold:u8) -> (r:[[u8;16];8])
    requires limit<255,
    ensures forall|k:int,j:int|0<=k<8 && 0<=j<16 ==> #[trigger] r@[k]@[j]==edge_component(t,j,k,simple,outer,limit,inner,threshold),
{cpu::edge16(t,simple,outer,limit,inner,threshold)}
#[verifier::external_body]
#[inline(always)]
pub fn yuv32(y:[u8;32],u:[u8;32],v:[u8;32]) -> (r:[[u8;4];32])
    ensures forall|j:int|0<=j<32 ==> #[trigger] r@[j]==[
        clipped((y@[j] as int*19077/256+v@[j] as int*26149/256-14234)/64),
        clipped((y@[j] as int*19077/256-u@[j] as int*6419/256-v@[j] as int*13320/256+8708)/64),
        clipped((y@[j] as int*19077/256+u@[j] as int*33050/256-17685)/64),255u8],
{cpu::yuv32(y,u,v)}

#[verifier::external_body]
#[inline(always)]
pub fn compact_rgb64(a:[u8;256]) -> (r:[u8;192])
    ensures forall|j:int|0<=j<192 ==> #[trigger] r@[j]==a@[(j/3)*4+j%3],
{cpu::compact_rgb64(a)}

pub open spec fn yuv_pixel(y:u8,u:u8,v:u8) -> [u8;4] {
    [clipped((y as int*19077/256+v as int*26149/256-14234)/64),
     clipped((y as int*19077/256-u as int*6419/256-v as int*13320/256+8708)/64),
     clipped((y as int*19077/256+u as int*33050/256-17685)/64),255u8]
}
#[verifier::external_body]
#[inline(always)]
pub fn yuv32_rgb(y:[u8;32],u:[u8;32],v:[u8;32]) -> (r:[u8;96])
    ensures forall|j:int|0<=j<96 ==> #[trigger] r@[j]==yuv_pixel(y@[j/3],u@[j/3],v@[j/3])@[j%3],
{cpu::yuv32_rgb(y,u,v)}

/// Exact ordinary and descending-weighted byte sums for sixteen values.
#[verifier::opaque]
pub open spec fn byte_sum(a:Seq<u8>,n:nat) -> int decreases n {
    if n==0{0}else{byte_sum(a,(n-1) as nat)+a[n as int-1] as int}
}
#[verifier::opaque]
pub open spec fn weighted_sum(a:Seq<u8>,n:nat) -> int decreases n {
    if n==0{0}else{weighted_sum(a,(n-1) as nat)+byte_sum(a,n)}
}
#[verifier::external_body]
#[inline(always)]
pub fn adler16(a:[u8;16]) -> (r:(u32,u32))
    ensures r.0<=4080,r.1<=34680,r.0 as int==byte_sum(a@,16),r.1 as int==weighted_sum(a@,16),
{cpu::adler16(a)}

#[verifier::external_body]
#[inline(always)]
pub fn adler64(a:[u8;64]) -> (r:(u32,u32))
    ensures r.0<=16320,r.1<=530400,r.0 as int==byte_sum(a@,64),r.1 as int==weighted_sum(a@,64),
{cpu::adler64(a)}

}
