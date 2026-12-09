//! Audited implementation of fixed-size integer operations.
//! SSE2 calls are guarded; all loads/stores are value transmutations of exactly
//! 16 bytes, or register moves of exactly four bytes. No memory overreads.
#[inline(always)]
pub fn available() -> bool {
    if cfg!(feature="force-scalar") {return false;}
    #[cfg(target_arch="x86_64")] {return true;}
    #[cfg(target_arch="x86")] {return std::is_x86_feature_detected!("sse2");}
    #[cfg(not(any(target_arch="x86",target_arch="x86_64")))] {false}
}
#[inline(always)]
pub fn avx2_available() -> bool {
    if !available() {return false;}
    #[cfg(any(target_arch="x86",target_arch="x86_64"))]
    {return std::is_x86_feature_detected!("avx2");}
    #[cfg(not(any(target_arch="x86",target_arch="x86_64")))]
    {false}
}
#[cfg(any(target_arch="x86",target_arch="x86_64"))]
mod sse2 {
    #[cfg(target_arch="x86")] use std::arch::x86::*;
    #[cfg(target_arch="x86_64")] use std::arch::x86_64::*;
    // Keep the saturation in one SSE2 instruction. Generic vector narrowing
    // can otherwise introduce a second clamp when only the low lanes are live.
    #[inline]
    #[target_feature(enable="sse2")]
    unsafe fn pack_unsigned(mut a:__m128i,b:__m128i)->__m128i {
        std::arch::asm!("packuswb {a}, {b}",a=inout(xmm_reg) a,b=in(xmm_reg) b,
            options(pure,nomem,nostack,preserves_flags));
        a
    }
    #[inline]
    #[target_feature(enable="sse2")]
    unsafe fn pack_signed(mut a:__m128i,b:__m128i)->__m128i {
        std::arch::asm!("packssdw {a}, {b}",a=inout(xmm_reg) a,b=in(xmm_reg) b,
            options(pure,nomem,nostack,preserves_flags));
        a
    }
    #[inline(always)] unsafe fn load(a:[i32;4])->__m128i {std::mem::transmute(a)}
    #[inline(always)] unsafe fn save(a:__m128i)->[i32;4] {std::mem::transmute(a)}
    #[inline(always)] unsafe fn bytes(a:[u8;4])->__m128i {_mm_cvtsi32_si128(i32::from_le_bytes(a))}
    #[inline(always)] unsafe fn low(a:__m128i)->[u8;4] {_mm_cvtsi128_si32(a).to_le_bytes()}

    // All products and partial sums in this matrix are integral and have
    // magnitude at most 2^53. Binary64 therefore represents every operation
    // exactly; this is an exact integer implementation, not an approximate
    // floating-point IDCT.
    #[inline]
    #[target_feature(enable="avx2")]
    unsafe fn jpeg_transform_f64(c:[__m256d;8])->[__m256d;8] {
        let mul=|a:__m256d,k:f64|_mm256_mul_pd(a,_mm256_set1_pd(k));
        let a=mul(_mm256_add_pd(c[0],c[4]),11585.0);
        let b=mul(_mm256_sub_pd(c[0],c[4]),11585.0);
        let e=_mm256_add_pd(mul(c[2],15137.0),mul(c[6],6270.0));
        let f=_mm256_sub_pd(mul(c[2],6270.0),mul(c[6],15137.0));
        let e0=_mm256_add_pd(a,e);let e1=_mm256_add_pd(b,f);
        let e2=_mm256_sub_pd(b,f);let e3=_mm256_sub_pd(a,e);
        let o0=_mm256_add_pd(_mm256_add_pd(mul(c[1],16069.0),mul(c[3],13623.0)),
            _mm256_add_pd(mul(c[5],9102.0),mul(c[7],3196.0)));
        let o1=_mm256_sub_pd(_mm256_sub_pd(mul(c[1],13623.0),mul(c[3],3196.0)),
            _mm256_add_pd(mul(c[5],16069.0),mul(c[7],9102.0)));
        let o2=_mm256_add_pd(_mm256_sub_pd(mul(c[1],9102.0),mul(c[3],16069.0)),
            _mm256_add_pd(mul(c[5],3196.0),mul(c[7],13623.0)));
        let o3=_mm256_sub_pd(_mm256_sub_pd(_mm256_add_pd(mul(c[1],3196.0),mul(c[5],13623.0)),
            mul(c[3],9102.0)),mul(c[7],16069.0));
        [_mm256_add_pd(e0,o0),_mm256_add_pd(e1,o1),_mm256_add_pd(e2,o2),_mm256_add_pd(e3,o3),
         _mm256_sub_pd(e3,o3),_mm256_sub_pd(e2,o2),_mm256_sub_pd(e1,o1),_mm256_sub_pd(e0,o0)]
    }
    #[inline]
    #[target_feature(enable="avx2,fma")]
    unsafe fn jpeg_transform_fma(c:[__m256d;8])->[__m256d;8] {
        let mul=|a:__m256d,k:f64|_mm256_mul_pd(a,_mm256_set1_pd(k));
        let madd=|a:__m256d,k:f64,b:__m256d|_mm256_fmadd_pd(a,_mm256_set1_pd(k),b);
        let a=mul(_mm256_add_pd(c[0],c[4]),11585.0);
        let b=mul(_mm256_sub_pd(c[0],c[4]),11585.0);
        let e=madd(c[6],6270.0,mul(c[2],15137.0));
        let f=madd(c[6],-15137.0,mul(c[2],6270.0));
        let e0=_mm256_add_pd(a,e);let e1=_mm256_add_pd(b,f);
        let e2=_mm256_sub_pd(b,f);let e3=_mm256_sub_pd(a,e);
        let o0=madd(c[7],3196.0,madd(c[5],9102.0,madd(c[3],13623.0,mul(c[1],16069.0))));
        let o1=madd(c[7],-9102.0,madd(c[5],-16069.0,madd(c[3],-3196.0,mul(c[1],13623.0))));
        let o2=madd(c[7],13623.0,madd(c[5],3196.0,madd(c[3],-16069.0,mul(c[1],9102.0))));
        let o3=madd(c[7],-16069.0,madd(c[5],13623.0,madd(c[3],-9102.0,mul(c[1],3196.0))));
        [_mm256_add_pd(e0,o0),_mm256_add_pd(e1,o1),_mm256_add_pd(e2,o2),_mm256_add_pd(e3,o3),
         _mm256_sub_pd(e3,o3),_mm256_sub_pd(e2,o2),_mm256_sub_pd(e1,o1),_mm256_sub_pd(e0,o0)]
    }
    #[inline]
    #[target_feature(enable="avx2,fma")]
    unsafe fn jpeg_transform_fma_low4(c:[__m256d;4])->[__m256d;8] {
        let mul=|a:__m256d,k:f64|_mm256_mul_pd(a,_mm256_set1_pd(k));
        let madd=|a:__m256d,k:f64,b:__m256d|_mm256_fmadd_pd(a,_mm256_set1_pd(k),b);
        let a=mul(c[0],11585.0);
        let e=mul(c[2],15137.0);let f=mul(c[2],6270.0);
        let e0=_mm256_add_pd(a,e);let e1=_mm256_add_pd(a,f);
        let e2=_mm256_sub_pd(a,f);let e3=_mm256_sub_pd(a,e);
        let o0=madd(c[3],13623.0,mul(c[1],16069.0));
        let o1=madd(c[3],-3196.0,mul(c[1],13623.0));
        let o2=madd(c[3],-16069.0,mul(c[1],9102.0));
        let o3=madd(c[3],-9102.0,mul(c[1],3196.0));
        [_mm256_add_pd(e0,o0),_mm256_add_pd(e1,o1),_mm256_add_pd(e2,o2),_mm256_add_pd(e3,o3),
         _mm256_sub_pd(e3,o3),_mm256_sub_pd(e2,o2),_mm256_sub_pd(e1,o1),_mm256_sub_pd(e0,o0)]
    }
    #[inline]
    #[target_feature(enable="avx2")]
    unsafe fn jpeg_transpose4(a:__m256i,b:__m256i,c:__m256i,d:__m256i)->[__m256i;4] {
        let ab0=_mm256_unpacklo_epi64(a,b);let ab1=_mm256_unpackhi_epi64(a,b);
        let cd0=_mm256_unpacklo_epi64(c,d);let cd1=_mm256_unpackhi_epi64(c,d);
        [_mm256_permute2x128_si256::<0x20>(ab0,cd0),_mm256_permute2x128_si256::<0x20>(ab1,cd1),
         _mm256_permute2x128_si256::<0x31>(ab0,cd0),_mm256_permute2x128_si256::<0x31>(ab1,cd1)]
    }
    #[inline]
    #[target_feature(enable="avx2")]
    unsafe fn jpeg_transpose_input(c:&[i32;64])->[__m256i;8] {
        let p=c.as_ptr();
        let r0=_mm256_loadu_si256(p.add(0).cast());let r1=_mm256_loadu_si256(p.add(8).cast());
        let r2=_mm256_loadu_si256(p.add(16).cast());let r3=_mm256_loadu_si256(p.add(24).cast());
        let r4=_mm256_loadu_si256(p.add(32).cast());let r5=_mm256_loadu_si256(p.add(40).cast());
        let r6=_mm256_loadu_si256(p.add(48).cast());let r7=_mm256_loadu_si256(p.add(56).cast());
        let a0=_mm256_unpacklo_epi32(r0,r1);let a1=_mm256_unpackhi_epi32(r0,r1);
        let a2=_mm256_unpacklo_epi32(r2,r3);let a3=_mm256_unpackhi_epi32(r2,r3);
        let a4=_mm256_unpacklo_epi32(r4,r5);let a5=_mm256_unpackhi_epi32(r4,r5);
        let a6=_mm256_unpacklo_epi32(r6,r7);let a7=_mm256_unpackhi_epi32(r6,r7);
        let b0=_mm256_unpacklo_epi64(a0,a2);let b1=_mm256_unpackhi_epi64(a0,a2);
        let b2=_mm256_unpacklo_epi64(a1,a3);let b3=_mm256_unpackhi_epi64(a1,a3);
        let b4=_mm256_unpacklo_epi64(a4,a6);let b5=_mm256_unpackhi_epi64(a4,a6);
        let b6=_mm256_unpacklo_epi64(a5,a7);let b7=_mm256_unpackhi_epi64(a5,a7);
        [_mm256_permute2x128_si256::<0x20>(b0,b4),_mm256_permute2x128_si256::<0x20>(b1,b5),
         _mm256_permute2x128_si256::<0x20>(b2,b6),_mm256_permute2x128_si256::<0x20>(b3,b7),
         _mm256_permute2x128_si256::<0x31>(b0,b4),_mm256_permute2x128_si256::<0x31>(b1,b5),
         _mm256_permute2x128_si256::<0x31>(b2,b6),_mm256_permute2x128_si256::<0x31>(b3,b7)]
    }
    #[inline]
    #[target_feature(enable="avx2")]
    unsafe fn jpeg_low4_f64(a:__m256i)->__m256d {_mm256_cvtepi32_pd(_mm256_castsi256_si128(a))}
    #[inline]
    #[target_feature(enable="avx2")]
    unsafe fn jpeg_high4_f64(a:__m256i)->__m256d {_mm256_cvtepi32_pd(_mm256_extracti128_si256::<1>(a))}
    #[inline]
    #[target_feature(enable="avx2")]
    unsafe fn jpeg_clamp4_f64(a:__m256d)->[u8;4] {
        let shifted=_mm256_add_pd(a,_mm256_set1_pd(137975824384.0));
        let scaled=_mm256_mul_pd(shifted,_mm256_set1_pd(1.0/1073741824.0));
        let clamped=_mm256_max_pd(_mm256_setzero_pd(),_mm256_min_pd(_mm256_set1_pd(255.0),scaled));
        let lanes:[i32;4]=std::mem::transmute(_mm256_cvttpd_epi32(clamped));
        lanes.map(|v|v as u8)
    }
    #[inline]
    #[target_feature(enable="avx2")]
    unsafe fn jpeg_high_rows_zero(c:&[i32;64])->bool {
        let p=c.as_ptr().add(32);
        let a=_mm256_loadu_si256(p.cast());let b=_mm256_loadu_si256(p.add(8).cast());
        let d=_mm256_loadu_si256(p.add(16).cast());let e=_mm256_loadu_si256(p.add(24).cast());
        _mm256_testz_si256(_mm256_or_si256(_mm256_or_si256(a,b),_mm256_or_si256(d,e)),
            _mm256_set1_epi32(-1))!=0
    }
    #[inline]
    #[target_feature(enable="avx2,fma")]
    unsafe fn jpeg_idct_fma(c:&[i32;64])->[u8;64] {
        let input=jpeg_transpose_input(c);
        let right=_mm256_or_si256(_mm256_or_si256(input[4],input[5]),_mm256_or_si256(input[6],input[7]));
        let right_zero=_mm256_testz_si256(right,_mm256_set1_epi32(-1))!=0;
        let first=if right_zero {
            jpeg_transform_fma_low4([jpeg_low4_f64(input[0]),jpeg_low4_f64(input[1]),jpeg_low4_f64(input[2]),jpeg_low4_f64(input[3])])
        } else {
            jpeg_transform_fma([jpeg_low4_f64(input[0]),jpeg_low4_f64(input[1]),jpeg_low4_f64(input[2]),jpeg_low4_f64(input[3]),
                jpeg_low4_f64(input[4]),jpeg_low4_f64(input[5]),jpeg_low4_f64(input[6]),jpeg_low4_f64(input[7])])
        };
        if jpeg_high_rows_zero(c) {
            let mut out=[0u8;64];
            for group in 0..2 {
                let x=group*4;
                let low=jpeg_transpose4(_mm256_castpd_si256(first[x]),_mm256_castpd_si256(first[x+1]),
                    _mm256_castpd_si256(first[x+2]),_mm256_castpd_si256(first[x+3]));
                let transformed=jpeg_transform_fma_low4([_mm256_castsi256_pd(low[0]),_mm256_castsi256_pd(low[1]),
                    _mm256_castsi256_pd(low[2]),_mm256_castsi256_pd(low[3])]);
                for y in 0..8 {
                    let values=jpeg_clamp4_f64(transformed[y]);
                    out[y*8+x..y*8+x+4].copy_from_slice(&values);
                }
            }
            return out;
        }
        let second=if right_zero {
            jpeg_transform_fma_low4([jpeg_high4_f64(input[0]),jpeg_high4_f64(input[1]),jpeg_high4_f64(input[2]),jpeg_high4_f64(input[3])])
        } else {
            jpeg_transform_fma([jpeg_high4_f64(input[0]),jpeg_high4_f64(input[1]),jpeg_high4_f64(input[2]),jpeg_high4_f64(input[3]),
                jpeg_high4_f64(input[4]),jpeg_high4_f64(input[5]),jpeg_high4_f64(input[6]),jpeg_high4_f64(input[7])])
        };
        let mut out=[0u8;64];
        for group in 0..2 {
            let x=group*4;
            let low=jpeg_transpose4(_mm256_castpd_si256(first[x]),_mm256_castpd_si256(first[x+1]),
                _mm256_castpd_si256(first[x+2]),_mm256_castpd_si256(first[x+3]));
            let high=jpeg_transpose4(_mm256_castpd_si256(second[x]),_mm256_castpd_si256(second[x+1]),
                _mm256_castpd_si256(second[x+2]),_mm256_castpd_si256(second[x+3]));
            let transformed=jpeg_transform_fma([_mm256_castsi256_pd(low[0]),_mm256_castsi256_pd(low[1]),
                _mm256_castsi256_pd(low[2]),_mm256_castsi256_pd(low[3]),_mm256_castsi256_pd(high[0]),
                _mm256_castsi256_pd(high[1]),_mm256_castsi256_pd(high[2]),_mm256_castsi256_pd(high[3])]);
            for y in 0..8 {
                let values=jpeg_clamp4_f64(transformed[y]);
                out[y*8+x..y*8+x+4].copy_from_slice(&values);
            }
        }
        out
    }
    #[inline]
    #[target_feature(enable="avx2")]
    pub unsafe fn jpeg_idct(c:&[i32;64])->[u8;64] {
        if std::is_x86_feature_detected!("fma") {return jpeg_idct_fma(c);}
        let input=jpeg_transpose_input(c);
        let first=jpeg_transform_f64([jpeg_low4_f64(input[0]),jpeg_low4_f64(input[1]),jpeg_low4_f64(input[2]),jpeg_low4_f64(input[3]),
            jpeg_low4_f64(input[4]),jpeg_low4_f64(input[5]),jpeg_low4_f64(input[6]),jpeg_low4_f64(input[7])]);
        let second=jpeg_transform_f64([jpeg_high4_f64(input[0]),jpeg_high4_f64(input[1]),jpeg_high4_f64(input[2]),jpeg_high4_f64(input[3]),
            jpeg_high4_f64(input[4]),jpeg_high4_f64(input[5]),jpeg_high4_f64(input[6]),jpeg_high4_f64(input[7])]);
        let mut out=[0u8;64];
        for group in 0..2 {
            let x=group*4;
            let low=jpeg_transpose4(_mm256_castpd_si256(first[x]),_mm256_castpd_si256(first[x+1]),
                _mm256_castpd_si256(first[x+2]),_mm256_castpd_si256(first[x+3]));
            let high=jpeg_transpose4(_mm256_castpd_si256(second[x]),_mm256_castpd_si256(second[x+1]),
                _mm256_castpd_si256(second[x+2]),_mm256_castpd_si256(second[x+3]));
            let transformed=jpeg_transform_f64([_mm256_castsi256_pd(low[0]),_mm256_castsi256_pd(low[1]),
                _mm256_castsi256_pd(low[2]),_mm256_castsi256_pd(low[3]),_mm256_castsi256_pd(high[0]),
                _mm256_castsi256_pd(high[1]),_mm256_castsi256_pd(high[2]),_mm256_castsi256_pd(high[3])]);
            for y in 0..8 {
                let values=jpeg_clamp4_f64(transformed[y]);
                out[y*8+x..y*8+x+4].copy_from_slice(&values);
            }
        }
        out
    }
    #[cfg_attr(target_arch="x86",target_feature(enable="sse2"))]
    #[cfg_attr(target_arch="x86_64",inline(always))]
    pub unsafe fn adler16(a:[u8;16])->(u32,u32) {
        let x:__m128i=std::mem::transmute(a);let z=_mm_setzero_si128();
        let lo=_mm_unpacklo_epi8(x,z);let hi=_mm_unpackhi_epi8(x,z);
        let weights_lo=_mm_setr_epi16(16,15,14,13,12,11,10,9);
        let weights_hi=_mm_setr_epi16(8,7,6,5,4,3,2,1);
        let weighted=_mm_add_epi32(_mm_madd_epi16(lo,weights_lo),_mm_madd_epi16(hi,weights_hi));
        let weighted=_mm_add_epi32(weighted,_mm_srli_si128::<8>(weighted));
        let weighted=_mm_add_epi32(weighted,_mm_srli_si128::<4>(weighted));
        let sum=_mm_sad_epu8(x,z);
        let sum=_mm_add_epi64(sum,_mm_srli_si128::<8>(sum));
        (_mm_cvtsi128_si32(sum) as u32,_mm_cvtsi128_si32(weighted) as u32)
    }

    #[cfg_attr(target_arch="x86",target_feature(enable="sse2"))]
    #[cfg_attr(target_arch="x86_64",inline(always))]
    pub unsafe fn adler64(a:[u8;64])->(u32,u32) {
        let x0:__m128i=std::mem::transmute([a[0],a[1],a[2],a[3],a[4],a[5],a[6],a[7],a[8],a[9],a[10],a[11],a[12],a[13],a[14],a[15]]);
        let x1:__m128i=std::mem::transmute([a[16],a[17],a[18],a[19],a[20],a[21],a[22],a[23],a[24],a[25],a[26],a[27],a[28],a[29],a[30],a[31]]);
        let x2:__m128i=std::mem::transmute([a[32],a[33],a[34],a[35],a[36],a[37],a[38],a[39],a[40],a[41],a[42],a[43],a[44],a[45],a[46],a[47]]);
        let x3:__m128i=std::mem::transmute([a[48],a[49],a[50],a[51],a[52],a[53],a[54],a[55],a[56],a[57],a[58],a[59],a[60],a[61],a[62],a[63]]);
        let z=_mm_setzero_si128();
        let weighted0=_mm_add_epi32(
            _mm_madd_epi16(_mm_unpacklo_epi8(x0,z),_mm_setr_epi16(64,63,62,61,60,59,58,57)),
            _mm_madd_epi16(_mm_unpackhi_epi8(x0,z),_mm_setr_epi16(56,55,54,53,52,51,50,49)));
        let weighted1=_mm_add_epi32(
            _mm_madd_epi16(_mm_unpacklo_epi8(x1,z),_mm_setr_epi16(48,47,46,45,44,43,42,41)),
            _mm_madd_epi16(_mm_unpackhi_epi8(x1,z),_mm_setr_epi16(40,39,38,37,36,35,34,33)));
        let weighted2=_mm_add_epi32(
            _mm_madd_epi16(_mm_unpacklo_epi8(x2,z),_mm_setr_epi16(32,31,30,29,28,27,26,25)),
            _mm_madd_epi16(_mm_unpackhi_epi8(x2,z),_mm_setr_epi16(24,23,22,21,20,19,18,17)));
        let weighted3=_mm_add_epi32(
            _mm_madd_epi16(_mm_unpacklo_epi8(x3,z),_mm_setr_epi16(16,15,14,13,12,11,10,9)),
            _mm_madd_epi16(_mm_unpackhi_epi8(x3,z),_mm_setr_epi16(8,7,6,5,4,3,2,1)));
        let weighted=_mm_add_epi32(_mm_add_epi32(weighted0,weighted1),_mm_add_epi32(weighted2,weighted3));
        let weighted=_mm_add_epi32(weighted,_mm_srli_si128::<8>(weighted));
        let weighted=_mm_add_epi32(weighted,_mm_srli_si128::<4>(weighted));
        let sum=_mm_add_epi64(_mm_add_epi64(_mm_sad_epu8(x0,z),_mm_sad_epu8(x1,z)),
                              _mm_add_epi64(_mm_sad_epu8(x2,z),_mm_sad_epu8(x3,z)));
        let sum=_mm_add_epi64(sum,_mm_srli_si128::<8>(sum));
        (_mm_cvtsi128_si32(sum) as u32,_mm_cvtsi128_si32(weighted) as u32)
    }

    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn add(a:[i32;4],b:[i32;4])->[i32;4] {save(_mm_add_epi32(load(a),load(b)))}
    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn sub(a:[i32;4],b:[i32;4])->[i32;4] {save(_mm_sub_epi32(load(a),load(b)))}
    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn shift3(a:[i32;4])->[i32;4] {save(_mm_srai_epi32::<3>(load(a)))}
    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn mul_shift16(a:[i32;4],c:u32)->[i32;4] {
        // SSE2 multiplies unsigned even u32 lanes to u64. Correct signed
        // negatives by subtracting c*2^32; logical >>16 then retains the exact
        // low i32 floor quotient. Odd lanes use a shifted copy of the input.
        let x=load(a);let k=_mm_set1_epi32(c as i32);
        let sign=_mm_srai_epi32::<31>(x);
        let corr=_mm_and_si128(sign,k);
        let even=_mm_sub_epi64(_mm_mul_epu32(x,k),_mm_slli_epi64::<32>(corr));
        let odd=_mm_sub_epi64(_mm_mul_epu32(_mm_srli_si128::<4>(x),k),_mm_slli_epi64::<32>(_mm_srli_si128::<4>(corr)));
        let even=_mm_shuffle_epi32::<0xd8>(_mm_srli_epi64::<16>(even));
        let odd=_mm_shuffle_epi32::<0xd8>(_mm_srli_epi64::<16>(odd));
        save(_mm_unpacklo_epi32(even,odd))
    }
    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn mul_shift8(a:[u8;4],c:u16)->[i32;4] {
        let z=_mm_setzero_si128();
        let x=_mm_slli_epi16::<8>(_mm_unpacklo_epi8(bytes(a),z));
        let product=_mm_mulhi_epu16(x,_mm_set1_epi16(c as i16));
        save(_mm_unpacklo_epi16(product,z))
    }
    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn pack_shift6(a:[i32;4])->[u8;4] {
        let z=_mm_setzero_si128();
        let x=_mm_srai_epi32::<6>(load(a));
        low(pack_unsigned(pack_signed(x,z),z))
    }
    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn add_bytes(a:[u8;4],b:[u8;4])->[u8;4] {low(_mm_add_epi8(bytes(a),bytes(b)))}
    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn clamp_add_sub(a:[u8;4],b:[u8;4],c:[u8;4])->[u8;4] {
        let z=_mm_setzero_si128();
        let x=_mm_unpacklo_epi8(bytes(a),z);let y=_mm_unpacklo_epi8(bytes(b),z);let t=_mm_unpacklo_epi8(bytes(c),z);
        low(pack_unsigned(_mm_sub_epi16(_mm_add_epi16(x,y),t),z))
    }
    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn signed_product_shift5(a:[u8;4],b:[u8;4])->[i32;4] {
        let z=_mm_setzero_si128();let x=bytes(a);let y=bytes(b);
        let xx=_mm_unpacklo_epi8(x,_mm_cmpgt_epi8(z,x));
        let yy=_mm_unpacklo_epi8(y,_mm_cmpgt_epi8(z,y));
        let product=_mm_srai_epi16::<5>(_mm_mullo_epi16(xx,yy));
        save(_mm_unpacklo_epi16(product,_mm_srai_epi16::<15>(product)))
    }
    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn wrap_bytes(a:[i32;4])->[u8;4] {
        let z=_mm_setzero_si128();let low_byte=_mm_and_si128(load(a),_mm_set1_epi32(255));
        low(pack_unsigned(pack_signed(low_byte,z),z))
    }
    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn add_bytes16(a:[u8;16],b:[u8;16])->[u8;16] {
        std::mem::transmute(_mm_add_epi8(std::mem::transmute(a),std::mem::transmute(b)))
    }

    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn add_second_byte(a:[u32;4])->[u32;4] {
        let v:__m128i=std::mem::transmute(a);
        let green=_mm_and_si128(_mm_srli_epi32::<8>(v),_mm_set1_epi32(255));
        let green=_mm_or_si128(green,_mm_slli_epi32::<16>(green));
        std::mem::transmute(_mm_add_epi8(v,green))
    }
    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn clamp_add_sub_chain(a:[u32;4],top:[u32;4],left:u32,top_left:u32)->[u32;4] {
        let zero=_mm_setzero_si128();
        let t:__m128i=std::mem::transmute(top);
        if a==[0u32;4] {
            let l=_mm_unpacklo_epi8(_mm_cvtsi32_si128(left as i32),zero);
            let tl=_mm_unpacklo_epi8(_mm_cvtsi32_si128(top_left as i32),zero);
            let delta=_mm_sub_epi16(l,tl);
            let delta=_mm_unpacklo_epi64(delta,delta);
            let first=_mm_add_epi16(_mm_unpacklo_epi8(t,zero),delta);
            let second=_mm_add_epi16(_mm_unpackhi_epi8(t,zero),delta);
            let maximum=_mm_set1_epi16(255);
            let below=_mm_or_si128(_mm_cmpgt_epi16(zero,first),_mm_cmpgt_epi16(zero,second));
            let above=_mm_or_si128(_mm_cmpgt_epi16(first,maximum),_mm_cmpgt_epi16(second,maximum));
            if _mm_movemask_epi8(_mm_or_si128(below,above))==0 {
                return std::mem::transmute(pack_unsigned(first,second));
            }
        }
        let tl=_mm_or_si128(_mm_slli_si128::<4>(t),_mm_cvtsi32_si128(top_left as i32));
        let low=_mm_sub_epi16(_mm_unpacklo_epi8(t,zero),_mm_unpacklo_epi8(tl,zero));
        let high=_mm_sub_epi16(_mm_unpackhi_epi8(t,zero),_mm_unpackhi_epi8(tl,zero));
        let mut residual:__m128i=std::mem::transmute(a);
        let mut l=_mm_unpacklo_epi8(_mm_cvtsi32_si128(left as i32),zero);
        let mut result=[0u32;4];
        for i in 0..4 {
            let difference=match i {0=>low,1=>_mm_srli_si128::<8>(low),2=>high,_=>_mm_srli_si128::<8>(high)};
            let prediction=pack_unsigned(_mm_add_epi16(l,difference),zero);
            let value=_mm_add_epi8(residual,prediction);
            result[i]=_mm_cvtsi128_si32(value) as u32;
            l=_mm_unpacklo_epi8(value,zero);
            residual=_mm_srli_si128::<4>(residual);
        }
        result
    }

    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn yuv8(y:[u8;8],u:[u8;8],v:[u8;8])->[[u8;4];8] {
        let zero=_mm_setzero_si128();
        let y=_mm_slli_epi16::<8>(_mm_unpacklo_epi8(std::mem::transmute([y,[0u8;8]]),zero));
        let u=_mm_slli_epi16::<8>(_mm_unpacklo_epi8(std::mem::transmute([u,[0u8;8]]),zero));
        let v=_mm_slli_epi16::<8>(_mm_unpacklo_epi8(std::mem::transmute([v,[0u8;8]]),zero));
        let yy=_mm_mulhi_epu16(y,_mm_set1_epi16(19077));
        let vr=_mm_mulhi_epu16(v,_mm_set1_epi16(26149));
        let ug=_mm_mulhi_epu16(u,_mm_set1_epi16(6419));
        let vg=_mm_mulhi_epu16(v,_mm_set1_epi16(13320));
        let ub=_mm_mulhi_epu16(u,_mm_set1_epi16(33050u16 as i16));
        let red=_mm_subs_epu16(_mm_add_epi16(yy,vr),_mm_set1_epi16(14234));
        let green=_mm_subs_epu16(_mm_add_epi16(yy,_mm_set1_epi16(8708)),_mm_add_epi16(ug,vg));
        let blue=_mm_subs_epu16(_mm_add_epi16(yy,ub),_mm_set1_epi16(17685));
        let red=pack_unsigned(_mm_srli_epi16::<6>(red),zero);
        let green=pack_unsigned(_mm_srli_epi16::<6>(green),zero);
        let blue=pack_unsigned(_mm_srli_epi16::<6>(blue),zero);
        let rg=_mm_unpacklo_epi8(red,green);
        let ba=_mm_unpacklo_epi8(blue,_mm_set1_epi8(-1));
        std::mem::transmute([_mm_unpacklo_epi16(rg,ba),_mm_unpackhi_epi16(rg,ba)])
    }

    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn pack_clipped(a:[i32;4])->[u8;4] {
        let zero=_mm_setzero_si128();
        low(pack_unsigned(pack_signed(load(a),zero),zero))
    }

    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn upsample8(top:[u8;8],bottom:[u8;8],odd:bool)->[u8;8] {
        let zero=_mm_setzero_si128();
        let t=_mm_unpacklo_epi8(std::mem::transmute([top,[0u8;8]]),zero);
        let b=_mm_unpacklo_epi8(std::mem::transmute([bottom,[0u8;8]]),zero);
        let doubled=_mm_slli_epi16::<1>(if odd{t}else{b});
        let vertical=_mm_add_epi16(_mm_add_epi16(t,b),doubled);
        let duplicates=_mm_unpacklo_epi16(vertical,vertical);
        let duplicates_hi=_mm_unpackhi_epi16(vertical,vertical);
        let lo=_mm_or_si128(_mm_srli_si128::<2>(duplicates),_mm_slli_si128::<14>(duplicates_hi));
        let shifted=_mm_srli_si128::<2>(vertical);
        let duplicates=_mm_unpacklo_epi16(shifted,shifted);
        let duplicates_hi=_mm_unpackhi_epi16(shifted,shifted);
        let hi=_mm_or_si128(_mm_srli_si128::<2>(duplicates),_mm_slli_si128::<14>(duplicates_hi));
        let odd_lanes=_mm_set_epi16(-1,0,-1,0,-1,0,-1,0);
        let weighted=_mm_or_si128(_mm_and_si128(lo,odd_lanes),_mm_andnot_si128(odd_lanes,hi));
        let sum=_mm_add_epi16(_mm_add_epi16(lo,hi),_mm_slli_epi16::<1>(weighted));
        let rounded=_mm_srli_epi16::<4>(_mm_add_epi16(sum,_mm_set1_epi16(8)));
        let packed=pack_unsigned(rounded,zero);
        let bytes:[[u8;8];2]=std::mem::transmute(packed);
        bytes[0]
    }

    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn pack_clipped8(a:[i16;8])->[u8;8] {
        let packed=pack_unsigned(std::mem::transmute(a),_mm_setzero_si128());
        let bytes:[[u8;8];2]=std::mem::transmute(packed);
        bytes[0]
    }
    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn transpose8(a:[[u8;8];8])->[[u8;8];8] {
        let x0=_mm_unpacklo_epi8(std::mem::transmute([a[0],[0u8;8]]),std::mem::transmute([a[1],[0u8;8]]));
        let x1=_mm_unpacklo_epi8(std::mem::transmute([a[2],[0u8;8]]),std::mem::transmute([a[3],[0u8;8]]));
        let x2=_mm_unpacklo_epi8(std::mem::transmute([a[4],[0u8;8]]),std::mem::transmute([a[5],[0u8;8]]));
        let x3=_mm_unpacklo_epi8(std::mem::transmute([a[6],[0u8;8]]),std::mem::transmute([a[7],[0u8;8]]));
        let lo0=_mm_unpacklo_epi16(x0,x1);let hi0=_mm_unpackhi_epi16(x0,x1);
        let lo1=_mm_unpacklo_epi16(x2,x3);let hi1=_mm_unpackhi_epi16(x2,x3);
        std::mem::transmute([_mm_unpacklo_epi32(lo0,lo1),_mm_unpackhi_epi32(lo0,lo1),
            _mm_unpacklo_epi32(hi0,hi1),_mm_unpackhi_epi32(hi0,hi1)])
    }

    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn clamp_add_sub16(a:[u8;16],b:[u8;16],c:[u8;16])->[u8;16] {
        let a:__m128i=std::mem::transmute(a);let b:__m128i=std::mem::transmute(b);let c:__m128i=std::mem::transmute(c);
        let zero=_mm_setzero_si128();
        let lo=_mm_sub_epi16(_mm_add_epi16(_mm_unpacklo_epi8(a,zero),_mm_unpacklo_epi8(b,zero)),_mm_unpacklo_epi8(c,zero));
        let hi=_mm_sub_epi16(_mm_add_epi16(_mm_unpackhi_epi8(a,zero),_mm_unpackhi_epi8(b,zero)),_mm_unpackhi_epi8(c,zero));
        std::mem::transmute(pack_unsigned(lo,hi))
    }
    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn byte_chain16(a:[u8;16],top:[u8;16],left:u8,top_left:u8)->[u8;16] {
        if a==[0u8;16] {
            let input:__m128i=std::mem::transmute(top);let zero=_mm_setzero_si128();
            let d=_mm_set1_epi16(left as i16-top_left as i16);
            let lo=_mm_add_epi16(_mm_unpacklo_epi8(input,zero),d);
            let hi=_mm_add_epi16(_mm_unpackhi_epi8(input,zero),d);
            let high=_mm_set1_epi16(255);
            let bad=_mm_or_si128(_mm_or_si128(_mm_cmpgt_epi16(zero,lo),_mm_cmpgt_epi16(lo,high)),
                _mm_or_si128(_mm_cmpgt_epi16(zero,hi),_mm_cmpgt_epi16(hi,high)));
            if _mm_movemask_epi8(bad)==0 {return std::mem::transmute(pack_unsigned(lo,hi));}
        }
        super::scalar_byte_chain16(a,top,left,top_left)
    }
    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn add_quads16(a:[u8;16],b:[i32;4])->[u8;16] {
        if b==[0i32;4] {return a;}
        let zero=_mm_setzero_si128();let input:__m128i=std::mem::transmute(a);
        let delta=pack_signed(load(b),zero);
        let pairs=_mm_unpacklo_epi16(delta,delta);
        let lo=_mm_unpacklo_epi32(pairs,pairs);let hi=_mm_unpackhi_epi32(pairs,pairs);
        std::mem::transmute(pack_unsigned(_mm_add_epi16(_mm_unpacklo_epi8(input,zero),lo),
            _mm_add_epi16(_mm_unpackhi_epi8(input,zero),hi)))
    }
    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn prefix_bytes16(a:[u8;16],seed:u8)->[u8;16] {
        let mut v:__m128i=std::mem::transmute(a);
        v=_mm_add_epi8(v,_mm_slli_si128::<1>(v));
        v=_mm_add_epi8(v,_mm_slli_si128::<2>(v));
        v=_mm_add_epi8(v,_mm_slli_si128::<4>(v));
        v=_mm_add_epi8(v,_mm_slli_si128::<8>(v));
        std::mem::transmute(_mm_add_epi8(v,_mm_set1_epi8(seed as i8)))
    }
    // Exact bilinear weights in sixteen byte lanes. The average identities
    // and low-bit corrections avoid widening every input to two i16 vectors.
    // See libwebp's BSD-licensed derivation in dsp/upsampling_sse2.c.
    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn upsample_pair32(top:[u8;17],bottom:[u8;17])->[[u8;32];2] {
        let a:[u8;16]=top[..16].try_into().unwrap();let b:[u8;16]=top[1..].try_into().unwrap();
        let c:[u8;16]=bottom[..16].try_into().unwrap();let d:[u8;16]=bottom[1..].try_into().unwrap();
        let a:__m128i=std::mem::transmute(a);let b:__m128i=std::mem::transmute(b);
        let c:__m128i=std::mem::transmute(c);let d:__m128i=std::mem::transmute(d);
        let one=_mm_set1_epi8(1);
        if _mm_movemask_epi8(_mm_cmpeq_epi8(a,c))==65535 && top[16]==bottom[16] {
            let floor=_mm_sub_epi8(_mm_avg_epu8(a,b),_mm_and_si128(_mm_xor_si128(a,b),one));
            let first=_mm_avg_epu8(a,floor);let second=_mm_avg_epu8(b,floor);
            let row=[_mm_unpacklo_epi8(first,second),_mm_unpackhi_epi8(first,second)];
            return std::mem::transmute([row,row]);
        }
        let s=_mm_avg_epu8(a,d);let t=_mm_avg_epu8(b,c);
        let st=_mm_xor_si128(s,t);let ad=_mm_xor_si128(a,d);let bc=_mm_xor_si128(b,c);
        let k=_mm_sub_epi8(_mm_avg_epu8(s,t),_mm_and_si128(_mm_or_si128(_mm_or_si128(ad,bc),st),one));
        let diag1=_mm_sub_epi8(_mm_avg_epu8(k,t),_mm_and_si128(_mm_or_si128(_mm_and_si128(bc,st),_mm_xor_si128(k,t)),one));
        let diag2=_mm_sub_epi8(_mm_avg_epu8(k,s),_mm_and_si128(_mm_or_si128(_mm_and_si128(ad,st),_mm_xor_si128(k,s)),one));
        let first=_mm_avg_epu8(a,diag1);let second=_mm_avg_epu8(b,diag2);
        let third=_mm_avg_epu8(c,diag2);let fourth=_mm_avg_epu8(d,diag1);
        std::mem::transmute([[_mm_unpacklo_epi8(first,second),_mm_unpackhi_epi8(first,second)],
            [_mm_unpacklo_epi8(third,fourth),_mm_unpackhi_epi8(third,fourth)]])
    }

    #[inline(always)]
    unsafe fn absolute_bytes(a:__m128i,b:__m128i)->__m128i {
        _mm_or_si128(_mm_subs_epu8(a,b),_mm_subs_epu8(b,a))
    }
    #[inline(always)]
    unsafe fn signed_shift3(a:__m128i)->__m128i {
        let biased=_mm_xor_si128(a,_mm_set1_epi8(-128));
        _mm_sub_epi8(_mm_and_si128(_mm_srli_epi16::<3>(biased),_mm_set1_epi8(31)),_mm_set1_epi8(16))
    }
    #[inline(always)]
    unsafe fn signed_shift1(a:__m128i)->__m128i {
        let biased=_mm_xor_si128(a,_mm_set1_epi8(-128));
        _mm_sub_epi8(_mm_and_si128(_mm_srli_epi16::<1>(biased),_mm_set1_epi8(127)),_mm_set1_epi8(64))
    }
    #[inline(always)]
    unsafe fn edge_scale(a:__m128i,coefficient:i16)->__m128i {
        let sign=_mm_cmpgt_epi8(_mm_setzero_si128(),a);let c=_mm_set1_epi16(coefficient);let bias=_mm_set1_epi16(63);
        let lo=_mm_srai_epi16::<7>(_mm_add_epi16(_mm_mullo_epi16(_mm_unpacklo_epi8(a,sign),c),bias));
        let hi=_mm_srai_epi16::<7>(_mm_add_epi16(_mm_mullo_epi16(_mm_unpackhi_epi8(a,sign),c),bias));
        _mm_packs_epi16(lo,hi)
    }
    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn edge16(t:[[u8;16];8],simple:bool,outer:bool,limit:u8,inner:u8,threshold:u8)->[[u8;16];8] {
        let x:[__m128i;8]=std::mem::transmute(t);let zero=_mm_setzero_si128();let all=_mm_set1_epi8(-1);
        let d=absolute_bytes(x[3],x[4]);let sides=absolute_bytes(x[2],x[5]);
        let score=_mm_adds_epu8(_mm_adds_epu8(d,d),_mm_and_si128(_mm_srli_epi16::<1>(sides),_mm_set1_epi8(127)));
        let mut mask=_mm_cmpeq_epi8(_mm_subs_epu8(score,_mm_set1_epi8(limit as i8)),zero);
        let near=_mm_max_epu8(absolute_bytes(x[2],x[3]),absolute_bytes(x[5],x[4]));
        let hev=if simple{all}else{_mm_xor_si128(_mm_cmpeq_epi8(_mm_subs_epu8(near,_mm_set1_epi8(threshold as i8)),zero),all)};
        if !simple {
            let far=_mm_max_epu8(_mm_max_epu8(absolute_bytes(x[0],x[1]),absolute_bytes(x[1],x[2])),
                _mm_max_epu8(absolute_bytes(x[7],x[6]),absolute_bytes(x[6],x[5])));
            let smooth=_mm_cmpeq_epi8(_mm_subs_epu8(_mm_max_epu8(near,far),_mm_set1_epi8(inner as i8)),zero);
            mask=_mm_and_si128(mask,smooth);
        }
        if _mm_movemask_epi8(mask)==0 {return t;}
        let bias=_mm_set1_epi8(-128);
        let p2=_mm_xor_si128(x[1],bias);let p1=_mm_xor_si128(x[2],bias);let p0=_mm_xor_si128(x[3],bias);
        let q0=_mm_xor_si128(x[4],bias);let q1=_mm_xor_si128(x[5],bias);let q2=_mm_xor_si128(x[6],bias);
        let correction=_mm_subs_epi8(p1,q1);let d=_mm_subs_epi8(q0,p0);
        let initial=if outer || simple{correction}else{_mm_and_si128(correction,hev)};
        let a=_mm_and_si128(_mm_adds_epi8(_mm_adds_epi8(_mm_adds_epi8(initial,d),d),d),mask);
        let half1=signed_shift3(_mm_adds_epi8(a,_mm_set1_epi8(4)));
        let half2=signed_shift3(_mm_adds_epi8(a,_mm_set1_epi8(3)));
        let mut out=x;
        if simple {
            out[3]=_mm_xor_si128(_mm_adds_epi8(p0,half2),bias);out[4]=_mm_xor_si128(_mm_subs_epi8(q0,half1),bias);
        }else if outer {
            let wide1=edge_scale(a,27);let wide2=_mm_andnot_si128(hev,edge_scale(a,18));let wide3=_mm_andnot_si128(hev,edge_scale(a,9));
            let pa=_mm_or_si128(_mm_and_si128(hev,half2),_mm_andnot_si128(hev,wide1));
            let qa=_mm_or_si128(_mm_and_si128(hev,half1),_mm_andnot_si128(hev,wide1));
            out[1]=_mm_xor_si128(_mm_adds_epi8(p2,wide3),bias);out[2]=_mm_xor_si128(_mm_adds_epi8(p1,wide2),bias);
            out[3]=_mm_xor_si128(_mm_adds_epi8(p0,pa),bias);out[4]=_mm_xor_si128(_mm_subs_epi8(q0,qa),bias);
            out[5]=_mm_xor_si128(_mm_subs_epi8(q1,wide2),bias);out[6]=_mm_xor_si128(_mm_subs_epi8(q2,wide3),bias);
        }else{
            let middle=_mm_andnot_si128(hev,signed_shift1(_mm_add_epi8(half1,_mm_set1_epi8(1))));
            out[2]=_mm_xor_si128(_mm_adds_epi8(p1,middle),bias);out[3]=_mm_xor_si128(_mm_adds_epi8(p0,half2),bias);
            out[4]=_mm_xor_si128(_mm_subs_epi8(q0,half1),bias);out[5]=_mm_xor_si128(_mm_subs_epi8(q1,middle),bias);
        }
        std::mem::transmute(out)
    }

    #[inline]
    #[target_feature(enable="avx2")]
    unsafe fn yuv16_avx(y:[u8;16],u:[u8;16],v:[u8;16])->[[u8;4];16] {
        let yy=_mm256_mulhi_epu16(_mm256_slli_epi16::<8>(_mm256_cvtepu8_epi16(std::mem::transmute(y))),_mm256_set1_epi16(19077));
        let uu=_mm256_slli_epi16::<8>(_mm256_cvtepu8_epi16(std::mem::transmute(u)));
        let vv=_mm256_slli_epi16::<8>(_mm256_cvtepu8_epi16(std::mem::transmute(v)));
        let red=_mm256_subs_epu16(_mm256_add_epi16(yy,_mm256_mulhi_epu16(vv,_mm256_set1_epi16(26149))),_mm256_set1_epi16(14234));
        let green=_mm256_subs_epu16(_mm256_add_epi16(yy,_mm256_set1_epi16(8708)),_mm256_add_epi16(
            _mm256_mulhi_epu16(uu,_mm256_set1_epi16(6419)),_mm256_mulhi_epu16(vv,_mm256_set1_epi16(13320))));
        let blue=_mm256_subs_epu16(_mm256_add_epi16(yy,_mm256_mulhi_epu16(uu,_mm256_set1_epi16(33050u16 as i16))),_mm256_set1_epi16(17685));
        let red=_mm256_srli_epi16::<6>(red);let green=_mm256_srli_epi16::<6>(green);let blue=_mm256_srli_epi16::<6>(blue);
        let red=_mm_packus_epi16(_mm256_castsi256_si128(red),_mm256_extracti128_si256::<1>(red));
        let green=_mm_packus_epi16(_mm256_castsi256_si128(green),_mm256_extracti128_si256::<1>(green));
        let blue=_mm_packus_epi16(_mm256_castsi256_si128(blue),_mm256_extracti128_si256::<1>(blue));
        let rg0=_mm_unpacklo_epi8(red,green);let rg1=_mm_unpackhi_epi8(red,green);
        let ba0=_mm_unpacklo_epi8(blue,_mm_set1_epi8(-1));let ba1=_mm_unpackhi_epi8(blue,_mm_set1_epi8(-1));
        std::mem::transmute([_mm_unpacklo_epi16(rg0,ba0),_mm_unpackhi_epi16(rg0,ba0),_mm_unpacklo_epi16(rg1,ba1),_mm_unpackhi_epi16(rg1,ba1)])
    }
    #[inline]
    #[target_feature(enable="avx2")]
    pub unsafe fn yuv32_avx(y:[u8;32],u:[u8;32],v:[u8;32])->[[u8;4];32] {
        let y:[[u8;16];2]=std::mem::transmute(y);let u:[[u8;16];2]=std::mem::transmute(u);let v:[[u8;16];2]=std::mem::transmute(v);
        std::mem::transmute([yuv16_avx(y[0],u[0],v[0]),yuv16_avx(y[1],u[1],v[1])])
    }

    #[inline]
    #[target_feature(enable="avx2,ssse3")]
    pub unsafe fn yuv32_rgb(y:[u8;32],u:[u8;32],v:[u8;32])->[u8;96] {
        let rgba=yuv32_avx(y,u,v);let bytes:[u8;128]=std::mem::transmute(rgba);
        let first=compact_rgb16(bytes[..64].try_into().unwrap());let second=compact_rgb16(bytes[64..].try_into().unwrap());
        let mut out=[0u8;96];out[..48].copy_from_slice(&first);out[48..].copy_from_slice(&second);out
    }
    #[inline]
    #[target_feature(enable="ssse3")]
    pub unsafe fn compact_rgb16(a:[u8;64])->[u8;48] {
        let source:[__m128i;4]=std::mem::transmute(a);
        let mask=_mm_set_epi8(-1,-1,-1,-1,14,13,12,10,9,8,6,5,4,2,1,0);
        let a=_mm_shuffle_epi8(source[0],mask);let b=_mm_shuffle_epi8(source[1],mask);
        let c=_mm_shuffle_epi8(source[2],mask);let d=_mm_shuffle_epi8(source[3],mask);
        std::mem::transmute([_mm_or_si128(a,_mm_slli_si128::<12>(b)),
            _mm_or_si128(_mm_srli_si128::<4>(b),_mm_slli_si128::<8>(c)),
            _mm_or_si128(_mm_srli_si128::<8>(c),_mm_slli_si128::<4>(d))])
    }
    #[inline]
    #[target_feature(enable="ssse3")]
    pub unsafe fn compact_rgb64(a:[u8;256])->[u8;192] {
        let mut out=[0u8;192];
        for i in 0..4 {
            let input=a[64*i..64*i+64].try_into().unwrap();
            out[48*i..48*i+48].copy_from_slice(&compact_rgb16(input));
        }
        out
    }
    #[inline]
    #[target_feature(enable="ssse3")]
    pub unsafe fn interleave_rgb64(red:&[u8;64],green:&[u8;64],blue:&[u8;64])->[u8;192] {
        let r0:__m128i=std::mem::transmute([0u8,128,128,1,128,128,2,128,128,3,128,128,4,128,128,5]);
        let g0:__m128i=std::mem::transmute([128u8,0,128,128,1,128,128,2,128,128,3,128,128,4,128,128]);
        let b0:__m128i=std::mem::transmute([128u8,128,0,128,128,1,128,128,2,128,128,3,128,128,4,128]);
        let r1:__m128i=std::mem::transmute([128u8,128,6,128,128,7,128,128,128,128,128,128,128,128,128,128]);
        let g1:__m128i=std::mem::transmute([5u8,128,128,6,128,128,7,128,128,128,128,128,128,128,128,128]);
        let b1:__m128i=std::mem::transmute([128u8,5,128,128,6,128,128,7,128,128,128,128,128,128,128,128]);
        let mut out=[0u8;192];
        for row in 0..8 {
            let r=_mm_loadl_epi64(red.as_ptr().add(row*8).cast());
            let g=_mm_loadl_epi64(green.as_ptr().add(row*8).cast());
            let b=_mm_loadl_epi64(blue.as_ptr().add(row*8).cast());
            let first=_mm_or_si128(_mm_or_si128(_mm_shuffle_epi8(r,r0),_mm_shuffle_epi8(g,g0)),_mm_shuffle_epi8(b,b0));
            let second=_mm_or_si128(_mm_or_si128(_mm_shuffle_epi8(r,r1),_mm_shuffle_epi8(g,g1)),_mm_shuffle_epi8(b,b1));
            let target=out.as_mut_ptr().add(row*24);
            _mm_storeu_si128(target.cast(),first);_mm_storel_epi64(target.add(16).cast(),second);
        }
        out
    }
    #[inline]
    #[target_feature(enable="sse2")]
    pub unsafe fn premultiply4(a:[u8;16])->[u8;16] {
        let zero=_mm_setzero_si128();
        let input:__m128i=std::mem::transmute(a);
        let alpha=_mm_srli_epi32::<24>(input);
        let alpha=_mm_or_si128(alpha,_mm_slli_epi32::<8>(alpha));
        let alpha=_mm_or_si128(alpha,_mm_slli_epi32::<16>(alpha));
        let low=_mm_mullo_epi16(_mm_unpacklo_epi8(input,zero),_mm_unpacklo_epi8(alpha,zero));
        let high=_mm_mullo_epi16(_mm_unpackhi_epi8(input,zero),_mm_unpackhi_epi8(alpha,zero));
        let low=_mm_add_epi16(low,_mm_set1_epi16(128));
        let high=_mm_add_epi16(high,_mm_set1_epi16(128));
        let low=_mm_srli_epi16::<8>(_mm_add_epi16(low,_mm_srli_epi16::<8>(low)));
        let high=_mm_srli_epi16::<8>(_mm_add_epi16(high,_mm_srli_epi16::<8>(high)));
        let colors=pack_unsigned(low,high);
        let mask=_mm_set1_epi32(0xff000000u32 as i32);
        std::mem::transmute(_mm_or_si128(_mm_andnot_si128(mask,colors),_mm_and_si128(mask,input)))
    }

}
#[inline(always)]
pub fn jpeg_idct(c:&[i32;64])->Option<[u8;64]> {
    #[cfg(any(target_arch="x86",target_arch="x86_64"))]
    if avx2_available() {return Some(unsafe{sse2::jpeg_idct(c)});}
    None
}
macro_rules! dispatch {
    ($op:ident, $($arg:ident),+) => {
        #[cfg(any(target_arch="x86",target_arch="x86_64"))]
        if available() {return unsafe{sse2::$op($($arg),+)};}
    }
}
#[inline(always)] pub fn add(a:[i32;4],b:[i32;4])->[i32;4] {dispatch!(add,a,b);std::array::from_fn(|i|a[i]+b[i])}
#[inline(always)] pub fn sub(a:[i32;4],b:[i32;4])->[i32;4] {dispatch!(sub,a,b);std::array::from_fn(|i|a[i]-b[i])}
#[inline(always)] pub fn mul_shift16(a:[i32;4],c:u32)->[i32;4] {dispatch!(mul_shift16,a,c);std::array::from_fn(|i|((a[i] as i64*c as i64)>>16) as i32)}
#[inline(always)] pub fn shift3(a:[i32;4])->[i32;4] {dispatch!(shift3,a);a.map(|v|v>>3)}
#[inline(always)] pub fn mul_shift8(a:[u8;4],c:u16)->[i32;4] {dispatch!(mul_shift8,a,c);a.map(|v|v as i32*c as i32/256)}
#[inline(always)] pub fn pack_shift6(a:[i32;4])->[u8;4] {dispatch!(pack_shift6,a);a.map(|v|(v>>6).clamp(0,255) as u8)}

#[inline(always)] pub fn add_bytes(a:[u8;4],b:[u8;4])->[u8;4] {dispatch!(add_bytes,a,b);std::array::from_fn(|i|a[i].wrapping_add(b[i]))}
#[inline(always)] pub fn clamp_add_sub(a:[u8;4],b:[u8;4],c:[u8;4])->[u8;4] {dispatch!(clamp_add_sub,a,b,c);std::array::from_fn(|i|(a[i] as i32+b[i] as i32-c[i] as i32).clamp(0,255) as u8)}
#[inline(always)] pub fn signed_product_shift5(a:[u8;4],b:[u8;4])->[i32;4] {dispatch!(signed_product_shift5,a,b);std::array::from_fn(|i|(a[i] as i8 as i32*b[i] as i8 as i32)>>5)}
#[inline(always)] pub fn wrap_bytes(a:[i32;4])->[u8;4] {dispatch!(wrap_bytes,a);a.map(|v|v as u8)}
#[inline(always)] pub fn add_bytes16(a:[u8;16],b:[u8;16])->[u8;16] {dispatch!(add_bytes16,a,b);std::array::from_fn(|i|a[i].wrapping_add(b[i]))}

#[inline(always)]
pub fn add_second_byte(a:[u32;4])->[u32;4] {
    dispatch!(add_second_byte,a);
    a.map(|v|{
        let b=v.to_le_bytes();
        u32::from_le_bytes([b[0].wrapping_add(b[1]),b[1],b[2].wrapping_add(b[1]),b[3]])
    })
}
#[inline(always)]
pub fn clamp_add_sub_chain(a:[u32;4],top:[u32;4],left:u32,top_left:u32)->[u32;4] {
    dispatch!(clamp_add_sub_chain,a,top,left,top_left);
    let mut l=left.to_le_bytes();
    let mut tl=top_left.to_le_bytes();
    std::array::from_fn(|i|{
        let t=top[i].to_le_bytes();
        let residual=a[i].to_le_bytes();
        let v=std::array::from_fn(|k|residual[k].wrapping_add((l[k] as i32+t[k] as i32-tl[k] as i32).clamp(0,255) as u8));
        l=v;tl=t;
        u32::from_le_bytes(v)
    })
}

#[inline(always)]
pub fn yuv8(y:[u8;8],u:[u8;8],v:[u8;8])->[[u8;4];8] {
    dispatch!(yuv8,y,u,v);
    std::array::from_fn(|i|{
        let yy=y[i] as i32*19077/256;
        let clip=|n:i32|((n>>6).clamp(0,255)) as u8;
        [clip(yy+v[i] as i32*26149/256-14234),
         clip(yy-u[i] as i32*6419/256-v[i] as i32*13320/256+8708),
         clip(yy+u[i] as i32*33050/256-17685),255]
    })
}

#[inline(always)]
pub fn pack_clipped(a:[i32;4])->[u8;4] {dispatch!(pack_clipped,a);a.map(|v|v.clamp(0,255) as u8)}

#[inline(always)]
pub fn upsample8(top:[u8;8],bottom:[u8;8],odd:bool)->[u8;8] {
    dispatch!(upsample8,top,bottom,odd);
    let wy=if odd{3u32}else{1u32};
    std::array::from_fn(|j|{
        let lo=(j+1)/2;let hi=lo+1;let wx=if j%2==0{1u32}else{3u32};
        ((wx*wy*top[lo] as u32+(4-wx)*wy*top[hi] as u32+
            wx*(4-wy)*bottom[lo] as u32+(4-wx)*(4-wy)*bottom[hi] as u32+8)/16) as u8
    })
}

#[inline(always)]
pub fn pack_clipped8(a:[i16;8])->[u8;8] {dispatch!(pack_clipped8,a);a.map(|v|v.clamp(0,255) as u8)}
#[inline(always)]
pub fn transpose8(a:[[u8;8];8])->[[u8;8];8] {dispatch!(transpose8,a);std::array::from_fn(|i|std::array::from_fn(|j|a[j][i]))}

#[inline(always)]
pub fn compact_rgb16(a:[u8;64])->[u8;48] {
    #[cfg(any(target_arch="x86",target_arch="x86_64"))]
    if available() && std::is_x86_feature_detected!("ssse3") {return unsafe{sse2::compact_rgb16(a)};}
    std::array::from_fn(|j|a[j/3*4+j%3])
}
#[inline(always)]
pub fn premultiply4(a:[u8;16])->[u8;16] {
    dispatch!(premultiply4,a);
    std::array::from_fn(|j|if j%4==3{a[j]}else{((u32::from(a[j])*u32::from(a[j/4*4+3])+127)/255) as u8})
}

#[inline(always)]
pub fn upsample_pair32(top:[u8;17],bottom:[u8;17])->[[u8;32];2] {
    dispatch!(upsample_pair32,top,bottom);
    std::array::from_fn(|row|std::array::from_fn(|j|{
        let wx=if j%2==0{3u32}else{1u32};let wy=if row==0{3u32}else{1u32};let lo=j/2;
        ((wx*wy*top[lo] as u32+(4-wx)*wy*top[lo+1] as u32+wx*(4-wy)*bottom[lo] as u32+(4-wx)*(4-wy)*bottom[lo+1] as u32+8)/16) as u8
    }))
}

#[inline(always)]
pub fn clamp_add_sub16(a:[u8;16],b:[u8;16],c:[u8;16])->[u8;16] {
    dispatch!(clamp_add_sub16,a,b,c);
    std::array::from_fn(|j|(a[j] as i32+b[j] as i32-c[j] as i32).clamp(0,255) as u8)
}

#[inline(always)]
fn scalar_byte_chain16(a:[u8;16],top:[u8;16],left:u8,top_left:u8)->[u8;16] {
    let mut result=[0u8;16];let mut left=left;let mut top_left=top_left;
    for j in 0..16 {
        let predicted=(left as i32+top[j] as i32-top_left as i32).clamp(0,255) as u8;
        let value=a[j].wrapping_add(predicted);result[j]=value;left=value;top_left=top[j];
    }
    result
}
#[inline(always)]
pub fn byte_chain16(a:[u8;16],top:[u8;16],left:u8,top_left:u8)->[u8;16] {
    dispatch!(byte_chain16,a,top,left,top_left);
    scalar_byte_chain16(a,top,left,top_left)
}

#[inline(always)]
pub fn add_quads16(a:[u8;16],b:[i32;4])->[u8;16] {
    dispatch!(add_quads16,a,b);
    std::array::from_fn(|j|(a[j] as i32+b[j/4]).clamp(0,255) as u8)
}

#[inline(always)]
pub fn prefix_bytes16(a:[u8;16],seed:u8)->[u8;16] {
    dispatch!(prefix_bytes16,a,seed);
    let mut result=a;let mut value=seed;
    for j in 0..16 {value=value.wrapping_add(a[j]);result[j]=value;}
    result
}

#[inline(never)]
fn edge16_scalar(t:[[u8;16];8],simple:bool,outer:bool,limit:u8,inner:u8,threshold:u8)->[[u8;16];8] {
    let mut out=t;
    for j in 0..16 {
        let p3=t[0][j] as i32;let p2=t[1][j] as i32;let p1=t[2][j] as i32;let p0=t[3][j] as i32;
        let q0=t[4][j] as i32;let q1=t[5][j] as i32;let q2=t[6][j] as i32;let q3=t[7][j] as i32;
        let ok=4*(p0-q0).abs()+(p1-q1).abs()<=2*limit as i32+1;
        let smooth=(p3-p2).abs()<=inner as i32 && (p2-p1).abs()<=inner as i32 && (p1-p0).abs()<=inner as i32 &&
            (q3-q2).abs()<=inner as i32 && (q2-q1).abs()<=inner as i32 && (q1-q0).abs()<=inner as i32;
        if ok && (simple || smooth) {
            let hev=(p1-p0).abs()>threshold as i32 || (q1-q0).abs()>threshold as i32;
            let mut delta=[0i32;8];
            if simple || hev {
                let a=3*(q0-p0)+(p1-q1).clamp(-128,127);delta[3]=((a+3)>>3).clamp(-16,15);delta[4]=-((a+4)>>3).clamp(-16,15);
            }else if outer{
                let a=(3*(q0-p0)+(p1-q1).clamp(-128,127)).clamp(-128,127);
                delta=[0,(9*a+63)>>7,(18*a+63)>>7,(27*a+63)>>7,-((27*a+63)>>7),-((18*a+63)>>7),-((9*a+63)>>7),0];
            }else{
                let a=3*(q0-p0);let a1=((a+4)>>3).clamp(-16,15);let a2=((a+3)>>3).clamp(-16,15);let a3=(a1+1)>>1;
                delta=[0,0,a3,a2,-a1,-a3,0,0];
            }
            for k in 0..8 {out[k][j]=(t[k][j] as i32+delta[k]).clamp(0,255) as u8;}
        }
    }
    out
}
#[inline(always)]
pub fn edge16(t:[[u8;16];8],simple:bool,outer:bool,limit:u8,inner:u8,threshold:u8)->[[u8;16];8] {
    if limit==255{return edge16_scalar(t,simple,outer,limit,inner,threshold);}
    dispatch!(edge16,t,simple,outer,limit,inner,threshold);
    edge16_scalar(t,simple,outer,limit,inner,threshold)
}
#[inline(always)]
pub fn yuv32(y:[u8;32],u:[u8;32],v:[u8;32])->[[u8;4];32] {
    #[cfg(any(target_arch="x86",target_arch="x86_64"))]
    if available() && std::is_x86_feature_detected!("avx2") {return unsafe{sse2::yuv32_avx(y,u,v)};}
    let mut out=[[0u8;4];32];
    for i in 0..4 {
        let a=y[8*i..8*i+8].try_into().unwrap();let b=u[8*i..8*i+8].try_into().unwrap();let c=v[8*i..8*i+8].try_into().unwrap();
        out[8*i..8*i+8].copy_from_slice(&yuv8(a,b,c));
    }
    out
}

#[inline(always)]
pub fn compact_rgb64(a:[u8;256])->[u8;192] {
    #[cfg(any(target_arch="x86",target_arch="x86_64"))]
    if available() && std::is_x86_feature_detected!("ssse3"){return unsafe{sse2::compact_rgb64(a)};}
    std::array::from_fn(|j|a[j/3*4+j%3])
}

#[inline(always)]
pub fn interleave_rgb64(red:&[u8;64],green:&[u8;64],blue:&[u8;64])->[u8;192] {
    #[cfg(any(target_arch="x86",target_arch="x86_64"))]
    if available() && std::is_x86_feature_detected!("ssse3") {return unsafe{sse2::interleave_rgb64(red,green,blue)};}
    std::array::from_fn(|j|match j%3 {0=>red[j/3],1=>green[j/3],_=>blue[j/3]})
}

#[inline(always)]
pub fn yuv32_rgb(y:[u8;32],u:[u8;32],v:[u8;32])->[u8;96] {
    #[cfg(any(target_arch="x86",target_arch="x86_64"))]
    if available() && std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("ssse3"){return unsafe{sse2::yuv32_rgb(y,u,v)};}
    let rgba=yuv32(y,u,v);std::array::from_fn(|j|rgba[j/3][j%3])
}

#[inline(always)]
pub fn adler16(a:[u8;16])->(u32,u32) {
    #[cfg(any(target_arch="x86",target_arch="x86_64"))]
    if available(){return unsafe{sse2::adler16(a)};}
    let mut sum=0u32;let mut weighted=0u32;
    for v in a {sum+=u32::from(v);weighted+=sum;}
    (sum,weighted)
}

#[inline(always)]
pub fn adler64(a:[u8;64])->(u32,u32) {
    #[cfg(any(target_arch="x86",target_arch="x86_64"))]
    if available(){return unsafe{sse2::adler64(a)};}
    let mut sum=0u32;let mut weighted=0u32;
    for v in a {sum+=u32::from(v);weighted+=sum;}
    (sum,weighted)
}
