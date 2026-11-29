use verified_tiff::{native, native_stream::Lzw, adapter_geometry as geometry, Budget};

fn nine_bit_codes(codes: &[u16]) -> Vec<u8> {
    let mut bytes=vec![0; (codes.len()*9+7)/8];
    for (i,&code) in codes.iter().enumerate() {
        for bit in 0..9 {bytes[(i*9+bit)/8] |= (((code>>(8-bit))&1) as u8) << (7-(i*9+bit)%8);}
    }
    bytes
}

#[test]
fn recorded_lzw_phrases_clear_special_case_endings_and_suffix() {
    for (codes,expected) in [
        (vec![256,65,66,258,260,257],b"ABABABA".as_slice()),
        (vec![256,65,258,259,257],b"AAAAAA".as_slice()),
        (vec![256,65,66,258,256,90,258,257],b"ABABZZZ".as_slice()),
    ] {
        let wire=nine_bit_codes(&codes);let n=expected.len();
        let mut out=vec![0xa5;n+23];let quota=native::work_limit(wire.len(),n).unwrap();
        let mut budget=Budget{remaining:quota};
        native::decode(&wire,5,n,n,n,&mut out,&mut budget).unwrap();
        assert_eq!(&out[..n],expected);assert_eq!(&out[n..],&[0xa5;23]);assert_eq!(budget.remaining,0);
        for needed in [n-1,n+1] {
            out.fill(0xa5);
            assert!(native::decode(&wire,5,needed,needed,needed,&mut out,&mut Budget{remaining:100_000}).is_err());
            assert!(out[needed..].iter().all(|&b|b==0xa5));
        }
        let mut trailing=wire.clone();trailing.push(0);
        out.fill(0xa5);
        assert!(native::decode(&trailing,5,n,n,n,&mut out,&mut Budget{remaining:100_000}).is_err());
        assert_eq!(&out[n..],&[0xa5;23]);
    }
    for (wire,needed,accept) in [(vec![128,30,224],1,true),(vec![128,30,224],2,false),(vec![128,30,224,0],1,false),(nine_bit_codes(&[256,123,256]),1,false)] {
        let mut out=[0xa5;32];
        assert_eq!(native::decode(&wire,5,needed,needed,needed,&mut out,&mut Budget{remaining:100_000}).is_ok(),accept);
        assert!(out[needed..].iter().all(|&b|b==0xa5));
        if accept{assert_eq!(out[0],123);}
    }
}

#[test]
fn discarded_lzw_preserves_dictionary_widths_and_validity() {
    for legacy in [false,true] {
        let mut expanded=Lzw::new(legacy);let mut discard=Lzw::new(legacy);let mut phrase=[0;4096];
        for code in [65,256,65,258,259,256,90,91,258,260,257,4096] {
            assert_eq!(discard.skip(code),expanded.code(code,&mut phrase));
            assert_eq!(discard.width(),expanded.width());assert_eq!(discard.is_legacy(),legacy);
        }
    }
}

#[test]
fn packbits_packet_runs_preserve_rows_nops_and_suffix() {
    let literal:Vec<u8>=(0..128).map(|n|(n*37) as u8).collect();
    let mut wire=vec![128,127];wire.extend_from_slice(&literal);wire.extend_from_slice(&[128,129,19,128]);
    let mut expected=literal;expected.extend_from_slice(&[19;128]);
    let mut out=[0xa5;273];let quota=native::work_limit(wire.len(),256).unwrap();let mut budget=Budget{remaining:quota};
    native::decode(&wire,32773,128,256,256,&mut out,&mut budget).unwrap();
    assert_eq!(&out[..256],expected);assert_eq!(&out[256..],&[0xa5;17]);assert_eq!(budget.remaining,0);
    assert!(native::decode(&wire,32773,127,256,256,&mut out,&mut Budget{remaining:quota}).is_err());
}

#[test]
fn crop_span_pixel_matches_independent_coordinates() {
    for fx in [false,true]{for fy in [false,true]{for n in 1..=13{for x in 0..=13-n{
        let (base,len)=geometry::crop_span(19,11,13,7,x,3,n,fx,fy).unwrap();assert_eq!(len,n*4);
        for i in 0..n{
            let at=base+geometry::span_pixel(19,11,13,7,x,3,n,fx,fy,i);
            let expected_x=if fx{13-1-x-i}else{x+i};let expected_y=11-7+if fy{7-1-3}else{3};
            assert_eq!(at,(expected_y*19+expected_x)*4);
        }
    }}}}
}
