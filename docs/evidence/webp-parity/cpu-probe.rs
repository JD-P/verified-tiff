fn main() {
    let expected=std::env::args().nth(1).unwrap()=="1";
    let detected=std::is_x86_feature_detected!("sse2");let dispatched=verified_tiff_simd::available();
    let avx2=std::is_x86_feature_detected!("avx2");let ssse3=std::is_x86_feature_detected!("ssse3");
    println!("CPUID SSE2 = {detected}, decoder SSE2 dispatch = {dispatched}, SSSE3 = {ssse3}, AVX2 = {avx2}");
    assert_eq!(detected,expected);assert_eq!(dispatched,expected);assert!(!avx2);
}
