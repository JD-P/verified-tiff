//! TRUSTED: native IEEE-754 primitives, not a verified implementation.
//! See docs/native-float.md for the platform/environment assumptions and audit.
//! No input buffers, allocation, or codec logic lives here. The unchecked
//! numerical conversions have explicit runtime range guards; scalar conversion
//! also has a verified caller precondition. None can access memory.
#![deny(unsafe_op_in_unsafe_fn)]
use vstd::prelude::*;
pub mod model;
mod cpu;
use model::*;
verus! {
/// A zero-sized capability, constructible only by the platform detector.
#[derive(Clone,Copy)]
pub struct Hardware {_private:()}
#[verifier::external_body]
#[inline(always)]
pub fn detect() -> Option<Hardware> {
    if cpu::available(){Some(Hardware{_private:()})}else{None}
}
#[verifier::external_body]
#[inline(always)]
pub fn add(_hardware:Hardware,a:u64,b:u64) -> (r:u64)
    requires finite(a),finite(b),
    ensures r==sum(a,b),
{
    (f64::from_bits(a)+f64::from_bits(b)).to_bits()
}
#[verifier::external_body]
#[inline(always)]
pub fn mul_twice_u32(_hardware:Hardware,a:u64,q:u32) -> (r:u64)
    requires finite(a),
    ensures r==scaled(a,q),
{
    // q and 2*q both convert exactly. Forming the exact factor in binary64
    // exposes four adjacent calls to vector conversion/multiplication.
    // The only rounded operation is the final multiply, as before.
    (f64::from_bits(a)*((q as f64)*2.0)).to_bits()
}
#[verifier::external_body]
#[inline(always)]
pub fn narrow(_hardware:Hardware,a:u64) -> (r:u32)
    requires finite(a),
    ensures r==narrowed(a),
{
    (f64::from_bits(a) as f32).to_bits()
}
#[verifier::external_body]
#[inline(always)]
pub fn widen(_hardware:Hardware,a:u32) -> (r:u64)
    requires (a/8388608)%256!=255,
    ensures r==value(a as u64,6),
{
    (f32::from_bits(a) as f64).to_bits()
}
#[verifier::external_body]
#[inline(always)]
pub fn from_magnitude(_hardware:Hardware,a:u32,negative:bool) -> (r:u64)
    ensures r==packed(negative,a as u128,0),
{
    let value=a as f64;
    (if negative{-value}else{value}).to_bits()
}
#[verifier::external_body]
#[inline(always)]
pub fn truncate_magnitude(_hardware:Hardware,a:u64) -> (r:u32)
    requires 0x3ff0000000000000u64<=a<0x41e0000000000000u64,
    ensures r<=0x7fffffffu32,r as u128==mantissa(a)>>((-exponent(a)) as u32),
{
    // The precondition is 1 <= value < 2^31. Signed conversion exposes
    // native packed truncation without Rust's out-of-range saturation path.
    if 0x3ff0000000000000u64<=a && a<0x41e0000000000000u64 {
        // The integer bit interval is exactly finite binary64 [1, 2^31).
        // Checking it here also keeps ordinary, unverified Rust callers safe.
        unsafe { f64::from_bits(a).to_int_unchecked::<i32>() as u32 }
    }else{
        (f64::from_bits(a) as i32) as u32
    }
}
/// Four independent finite multiply/add/minimum operations, with separately
/// rounded products and sums. No codec, length, or resource decisions.
#[verifier::external_body]
#[inline(always)]
pub fn reconstruct4(_hardware:Hardware,error:u64,offset:u64,maximum:u64,q:[u32;4]) -> (r:Option<[u64;4]>)
    requires finite(error),finite(offset),finite(maximum),
    ensures r.is_some() ==> forall|j:int|0<=j<4 ==> finite(r.unwrap()@[j]) && r.unwrap()@[j]=={
        let b=sum(offset,scaled(error,q@[j]));if less(b,maximum){b}else{maximum}
    },
{
    let e=f64::from_bits(error);let o=f64::from_bits(offset);let m=f64::from_bits(maximum);
    // Quantized LERC fields fit signed 31 bits. This runtime test also keeps
    // the numerical primitive correct for arbitrary uint32 callers, while
    // exposing packed signed conversion on the usual inputs.
    let f=if q.iter().all(|&v|v<=i32::MAX as u32) {
        [(q[0] as i32) as f64,(q[1] as i32) as f64,(q[2] as i32) as f64,(q[3] as i32) as f64]
    }else{[q[0] as f64,q[1] as f64,q[2] as f64,q[3] as f64]};
    let a=[e*(f[0]*2.0),e*(f[1]*2.0),e*(f[2]*2.0),e*(f[3]*2.0)];
    let b=[o+a[0],o+a[1],o+a[2],o+a[3]];
    let v=[if b[0]<m{b[0]}else{m},if b[1]<m{b[1]}else{m},if b[2]<m{b[2]}else{m},if b[3]<m{b[3]}else{m}];
    // |error|, |offset| < 2^900 and q <= 2^32-1 imply a finite
    // product below 2^933 and finite sum below 2^934. This fixed numerical
    // bound avoids repeated intermediate checks on ordinary magnitudes.
    let bounded=error&0x7fffffffffffffff<0x7830000000000000 && offset&0x7fffffffffffffff<0x7830000000000000;
    if bounded || a.iter().all(|x|x.is_finite()) && b.iter().all(|x|x.is_finite()) {
        Some([v[0].to_bits(),v[1].to_bits(),v[2].to_bits(),v[3].to_bits()])
    }else{None}
}
/// Optional four-lane signed/unsigned 16-bit truncation. The executable
/// floating range test establishes every unchecked i32 conversion's range.
#[verifier::external_body]
#[inline(always)]
pub fn integers16(_hardware:Hardware,v:[u64;4],signed:bool) -> (r:Option<[u64;4]>)
    ensures r.is_some() ==> forall|j:int|0<=j<4 ==> integer(v@[j],if signed{2usize}else{3usize})==Some(r.unwrap()@[j]),
{
    let a=[f64::from_bits(v[0]),f64::from_bits(v[1]),f64::from_bits(v[2]),f64::from_bits(v[3])];
    if let Some(result)=cpu::integers16(a,signed){return Some(result);}
    let (lo,hi)=if signed{(-32768.0,32768.0)}else{(0.0,65536.0)};
    if a.iter().all(|&x|x>=lo && x<hi) {
        // Both admitted intervals fit i32; NaNs and infinities fail the test.
        unsafe {Some([a[0].to_int_unchecked::<i32>() as u16 as u64,a[1].to_int_unchecked::<i32>() as u16 as u64,
            a[2].to_int_unchecked::<i32>() as u16 as u64,a[3].to_int_unchecked::<i32>() as u16 as u64])}
    }else{None}
}
#[verifier::external_body]
#[inline(always)]
pub fn reconstruct4_f32(_hardware:Hardware,error:u64,offset:u64,maximum:u64,q:[u32;4]) -> (r:Option<[u32;4]>)
    requires finite(error),finite(offset),finite(maximum),
    ensures r.is_some() ==> forall|j:int|0<=j<4 ==> r.unwrap()@[j]=={
        let b=sum(offset,scaled(error,q@[j]));narrowed(if less(b,maximum){b}else{maximum})
    },
{
    let bounded=error&0x7fffffffffffffff<0x7830000000000000 && offset&0x7fffffffffffffff<0x7830000000000000;
    if bounded && q.iter().all(|&v|v<=i32::MAX as u32) {
        if let Some(v)=cpu::reconstruct4_f32(f64::from_bits(error),f64::from_bits(offset),f64::from_bits(maximum),q){return Some(v);}
    }
    let v=match reconstruct4(_hardware,error,offset,maximum,q){Some(v)=>v,None=>return None};
    Some([narrow(_hardware,v[0]),narrow(_hardware,v[1]),narrow(_hardware,v[2]),narrow(_hardware,v[3])])
}
}
