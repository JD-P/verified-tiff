//! Trusted fixed-value SSE2 arithmetic; no pointers or codec state.
#[inline(always)]
pub(super) fn available()->bool{
    // x87 can retain excess precision across binary64 operations. A generic
    // 32-bit build therefore uses the verified integer decoder fallback.
    #[cfg(any(target_arch="x86_64",target_arch="aarch64"))]
    {true}
    #[cfg(target_arch="x86")]
    {cfg!(target_feature="sse2") && std::arch::is_x86_feature_detected!("sse2")}
    #[cfg(not(any(target_arch="x86_64",target_arch="aarch64",target_arch="x86")))]
    {false}
}
#[cfg(target_arch="x86")]
use std::arch::x86::*;
#[cfg(target_arch="x86_64")]
use std::arch::x86_64::*;

#[cfg(any(target_arch="x86",target_arch="x86_64"))]
#[cfg_attr(target_arch="x86",target_feature(enable="sse2"))]
#[cfg_attr(target_arch="x86_64",inline(always))]
unsafe fn lanes(e:f64,o:f64,m:f64,q:[u32;4])->[u32;4]{
    unsafe {
        let a=_mm_setr_epi32(q[0] as i32,q[1] as i32,q[2] as i32,q[3] as i32);
        let lo=_mm_cvtepi32_pd(a);let hi=_mm_cvtepi32_pd(_mm_srli_si128(a,8));
        let error=_mm_set1_pd(e);let offset=_mm_set1_pd(o);let maximum=_mm_set1_pd(m);
        // Separate intrinsics retain both binary64 rounding steps.
        let lo=_mm_mul_pd(_mm_add_pd(lo,lo),error);
        let hi=_mm_mul_pd(_mm_add_pd(hi,hi),error);
        let lo=_mm_min_pd(_mm_add_pd(offset,lo),maximum);
        let hi=_mm_min_pd(_mm_add_pd(offset,hi),maximum);
        let packed=_mm_movelh_ps(_mm_cvtpd_ps(lo),_mm_cvtpd_ps(hi));
        std::mem::transmute::<__m128,[u32;4]>(packed)
    }
}

#[inline(always)]
pub(super) fn reconstruct4_f32(e:f64,o:f64,m:f64,q:[u32;4])->Option<[u32;4]>{
    if cfg!(feature="force-scalar"){return None;}
    #[cfg(target_arch="x86_64")]
    {Some(unsafe{lanes(e,o,m,q)})}
    #[cfg(target_arch="x86")]
    {if std::arch::is_x86_feature_detected!("sse2"){Some(unsafe{lanes(e,o,m,q)})}else{None}}
    #[cfg(not(any(target_arch="x86",target_arch="x86_64")))]
    {let _=(e,o,m,q);None}
}

#[cfg(any(target_arch="x86",target_arch="x86_64"))]
#[cfg_attr(target_arch="x86",target_feature(enable="sse2"))]
#[cfg_attr(target_arch="x86_64",inline(always))]
unsafe fn integer_lanes(a:[f64;4],signed:bool)->Option<[u64;4]>{
    unsafe {
        let x=_mm_setr_pd(a[0],a[1]);let y=_mm_setr_pd(a[2],a[3]);
        let (lo,hi)=if signed{(-32768.0,32768.0)}else{(0.0,65536.0)};
        let lo=_mm_set1_pd(lo);let hi=_mm_set1_pd(hi);
        let first=_mm_and_pd(_mm_cmple_pd(lo,x),_mm_cmplt_pd(x,hi));
        let second=_mm_and_pd(_mm_cmple_pd(lo,y),_mm_cmplt_pd(y,hi));
        if _mm_movemask_pd(first)&_mm_movemask_pd(second)!=3{return None;}
        let first=_mm_cvttpd_epi32(x);let second=_mm_cvttpd_epi32(y);
        let values=std::mem::transmute::<__m128i,[i32;4]>(_mm_unpacklo_epi64(first,second));
        Some([values[0] as u16 as u64,values[1] as u16 as u64,values[2] as u16 as u64,values[3] as u16 as u64])
    }
}
#[inline(always)]
pub(super) fn integers16(a:[f64;4],signed:bool)->Option<[u64;4]>{
    if cfg!(feature="force-scalar"){return None;}
    #[cfg(target_arch="x86_64")]
    {unsafe{integer_lanes(a,signed)}}
    #[cfg(target_arch="x86")]
    {if std::arch::is_x86_feature_detected!("sse2"){unsafe{integer_lanes(a,signed)}}else{None}}
    #[cfg(not(any(target_arch="x86",target_arch="x86_64")))]
    {let _=(a,signed);None}
}
