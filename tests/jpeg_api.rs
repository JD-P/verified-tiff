use verified_tiff::{inspect_jpeg_tiff, inspect_raster, jpeg_inspection_work_limit, raster_inspection_work_limit, Budget, Error, Limits};
const CASES:&[(&[u8],&[u8])]=&[
(include_bytes!("fixtures/jpeg-witness.tif"),include_bytes!("fixtures/jpeg-witness.pixels")),
(include_bytes!("fixtures/jpeg-gray.tif"),include_bytes!("fixtures/jpeg-gray.pixels")),
(include_bytes!("fixtures/jpeg-rgb.tif"),include_bytes!("fixtures/jpeg-rgb.pixels")),
(include_bytes!("fixtures/jpeg-ycbcr.tif"),include_bytes!("fixtures/jpeg-ycbcr.pixels")),
(include_bytes!("fixtures/jpeg-tile.tif"),include_bytes!("fixtures/jpeg-tile.pixels")),
(include_bytes!("fixtures/ojpeg-tables.tif"),include_bytes!("fixtures/ojpeg-tables.pixels")),
(include_bytes!("fixtures/ojpeg-header.tif"),include_bytes!("fixtures/ojpeg-header.pixels")),
];
#[test]
fn jpeg_pixels_exact_quotas_and_buffer_frames() {
    for &(source,expected) in CASES {
        let lim=Limits::conservative();
        let mut ib=Budget{remaining:jpeg_inspection_work_limit(0,&lim).unwrap()};
        let direct=inspect_jpeg_tiff(source,0,&lim,&mut ib).unwrap();
        let mut ib=Budget{remaining:raster_inspection_work_limit(0,&lim).unwrap()};
        let image=inspect_raster(source,0,&lim,&mut ib).unwrap();
        assert_eq!(image.output_len(),expected.len());
        assert_eq!(image.output_len(),direct.output_len());
        assert_eq!(image.scratch_len(),direct.scratch_len());
        let mut out=vec![0xa5;image.output_len()+11];let mut scratch=vec![0x5a;image.scratch_len()+13];
        let quota=image.decode_work_limit();
        for (o,s,b,e) in [(image.output_len()-1,image.scratch_len(),quota,Error::OutputTooSmall),(image.output_len(),image.scratch_len()-1,quota,Error::OutputTooSmall),(image.output_len(),image.scratch_len(),quota-1,Error::Limit)] {
            let mut budget=Budget{remaining:b};
            assert_eq!(image.decode_with_scratch(&mut out[..o],&mut scratch[..s],&mut budget),Err(e));
            assert_eq!(budget.remaining,b);assert!(out.iter().all(|v|*v==0xa5));assert!(scratch.iter().all(|v|*v==0x5a));
        }
        let mut budget=Budget{remaining:quota};image.decode_with_scratch(&mut out,&mut scratch,&mut budget).unwrap();
        assert_eq!(budget.remaining,0);
        assert!(out[..expected.len()].iter().zip(expected).all(|(a,b)|a.abs_diff(*b)<=3));
        assert!(out[expected.len()..].iter().all(|v|*v==0xa5));assert!(scratch[image.scratch_len()..].iter().all(|v|*v==0x5a));
    }
}
#[test]
fn jpeg_budget_formula_and_overflow() {
    let l=Limits{max_input:300,max_output:65,max_dimension:1,max_tags:10,max_segments:1,max_directories:1};
    assert_eq!(jpeg_inspection_work_limit(0,&l),Ok(205910));
    assert_eq!(jpeg_inspection_work_limit(usize::MAX,&l),Err(Error::Limit));
    assert_eq!(jpeg_inspection_work_limit(0,&Limits{max_input:usize::MAX,..l}),Err(Error::Limit));
    assert_eq!(jpeg_inspection_work_limit(0,&Limits{max_output:usize::MAX,max_segments:0,..l}),Ok(1339));
}

#[test]
fn concrete_gray_witness_is_exact() {
    let source=include_bytes!("fixtures/jpeg-witness.tif");
    let l=Limits{max_input:271,max_output:65,max_dimension:1,max_tags:10,max_segments:1,max_directories:1};
    let mut budget=Budget{remaining:jpeg_inspection_work_limit(0,&l).unwrap()};
    let image=inspect_jpeg_tiff(source,0,&l,&mut budget).unwrap();
    assert_eq!(image.decode_work_limit(),3413);assert_eq!(image.scratch_len(),65);
    let mut out=[0];let mut scratch=[0;65];let mut work=Budget{remaining:3413};
    image.decode_with_scratch(&mut out,&mut scratch,&mut work).unwrap();assert_eq!(out,[128]);
}

#[test]
fn combined_jpeg_matches_existing_decoder_and_keeps_failure_output_atomic() {
    use verified_tiff::{decode_jpeg_into,jpeg_decode_work_limit};
    for &(source,_) in CASES {
        let lim=Limits::conservative();let mut probe=Budget{remaining:jpeg_inspection_work_limit(0,&lim).unwrap()};
        let old=inspect_jpeg_tiff(source,0,&lim,&mut probe).unwrap();let inspection_cost=jpeg_inspection_work_limit(0,&lim).unwrap()-probe.remaining;
        let lim=Limits{max_output:old.scratch_len().max(old.output_len())+31,..lim};
        let quota=inspection_cost+old.decode_work_limit();
        let mut reference=vec![0;old.output_len()];let mut temp=vec![0;old.scratch_len()];
        old.decode_with_scratch(&mut reference,&mut temp,&mut Budget{remaining:old.decode_work_limit()}).unwrap();
        for capacity in [old.scratch_len(),lim.max_output]{
            let mut out=vec![0xa5;old.output_len()+17];let mut scratch=vec![0x5a;capacity+13];let mut budget=Budget{remaining:quota};
            let image=decode_jpeg_into(source,0,&lim,&mut out,&mut scratch,&mut budget).unwrap();
            assert_eq!((image.width(),image.height(),image.channels()),(old.width(),old.height(),old.channels()));
            assert_eq!(&out[..reference.len()],reference);assert!(out[reference.len()..].iter().all(|&b|b==0xa5));
            assert!(scratch[capacity..].iter().all(|&b|b==0x5a));assert_eq!(budget.remaining,0);
        }
        for (o,s,b) in [(old.output_len()-1,old.scratch_len(),quota),(old.output_len(),old.scratch_len()-1,quota),(old.output_len(),old.scratch_len(),quota-1),(old.output_len(),old.scratch_len(),0)]{
            let mut out=vec![0xa5;old.output_len()+17];let mut scratch=vec![0x5a;old.scratch_len()+13];
            assert!(decode_jpeg_into(source,0,&lim,&mut out[..o],&mut scratch[..s],&mut Budget{remaining:b}).is_err());
            assert!(out.iter().all(|&b|b==0xa5));assert!(scratch[old.scratch_len()..].iter().all(|&b|b==0x5a));
        }
        let mut out=vec![0xa5;lim.max_output+7];let mut scratch=vec![0x5a;lim.max_output+11];
        decode_jpeg_into(source,0,&lim,&mut out,&mut scratch,&mut Budget{remaining:jpeg_decode_work_limit(0,&lim).unwrap()}).unwrap();
        assert_eq!(&out[..reference.len()],reference);assert!(out[reference.len()..].iter().all(|&b|b==0xa5));assert!(scratch[lim.max_output..].iter().all(|&b|b==0x5a));
    }
}

#[test]
fn combined_jpeg_budget_formula_overflow_and_zero_segments() {
    use verified_tiff::jpeg_decode_work_limit;
    let l=Limits{max_input:300,max_output:65,max_dimension:1,max_tags:10,max_segments:1,max_directories:1};
    assert_eq!(jpeg_decode_work_limit(0,&l),Ok(205910+2*300+1+3138*65));
    assert_eq!(jpeg_decode_work_limit(usize::MAX,&l),Err(Error::Limit));
    assert_eq!(jpeg_decode_work_limit(0,&Limits{max_output:usize::MAX,max_segments:0,..l}),Ok(1339));
    assert_eq!(jpeg_decode_work_limit(0,&Limits{max_output:usize::MAX,..l}),Err(Error::Limit));
}
