use verified_tiff_simd::*;
#[test]
fn color_multiply_exhaustive_and_pack_edges() {
    for a in 0..=255u16 {for c in 0..=65535u16 {
        let x=[a as u8,255-a as u8,(a/2) as u8,(a^137) as u8];
        assert_eq!(mul_shift8(x,c),x.map(|v|v as i32*c as i32/256));
    }}
    for x in [i32::MIN,-100000,-1,0,1,63,64,16319,16320,16383,16384,100000,i32::MAX] {
        let a=[x,x.saturating_add(1),x.saturating_sub(1),x/2];
        assert_eq!(pack_shift6(a),a.map(|v|v.div_euclid(64).clamp(0,255) as u8));
        assert_eq!(pack_clipped(a),a.map(|v|v.clamp(0,255) as u8));
    }
}
#[test]
fn wide_lanes_boundaries_and_random() {
    let edge=[-1000000,-200000,-65537,-65536,-32768,-1,0,1,32767,65535,200000,1000000];
    for a in edge {for c in [0,1,20091,32768,35468,65535] {
        let x=[a,-a,a/2,-a/3];
        assert_eq!(mul_shift16(x,c),x.map(|v|(v as i64*c as i64).div_euclid(65536) as i32));
    }}
    let mut rng=0xf1251aebd3416749u64;
    let mut next=||{rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;rng};
    for _ in 0..200000 {
        let a=std::array::from_fn(|_|(next()%2000001) as i32-1000000);
        let b=std::array::from_fn(|_|(next()%8000001) as i32-4000000);
        let c=(next()%65536) as u32;
        assert_eq!(add(a,b),std::array::from_fn(|i|a[i]+b[i]));
        assert_eq!(sub(a,b),std::array::from_fn(|i|a[i]-b[i]));
        assert_eq!(mul_shift16(a,c),a.map(|v|(v as i64*c as i64).div_euclid(65536) as i32));
        assert_eq!(shift3(b),b.map(|v|v.div_euclid(8)));
    }
}
#[test]
fn dispatch_configuration() {
    if cfg!(feature="force-scalar") {assert!(!available());}
    else if cfg!(target_arch="x86_64") {assert!(available());}
    else if !cfg!(target_arch="x86") {assert!(!available());}
}

fn jpeg_reference(c:&[i32;64])->[u8;64] {
    let basis:[i64;64]=[11585,16069,15137,13623,11585,9102,6270,3196,
        11585,13623,6270,-3196,-11585,-16069,-15137,-9102,
        11585,9102,-6270,-16069,-11585,3196,15137,13623,
        11585,3196,-15137,-9102,11585,13623,-6270,-16069,
        11585,-3196,-15137,9102,11585,-13623,-6270,16069,
        11585,-9102,-6270,16069,-11585,-3196,15137,-13623,
        11585,-13623,6270,3196,-11585,16069,-15137,9102,
        11585,-16069,15137,-13623,11585,-9102,6270,-3196];
    std::array::from_fn(|k|{
        let y=k/8;let x=k%8;let mut value=0i128;
        for row in 0..8 {for column in 0..8 {
            value+=i128::from(c[row*8+column])*i128::from(basis[x*8+column])*i128::from(basis[y*8+row]);
        }}
        let shifted=value+137975824384i128;
        if shifted<=0{0}else if shifted>=273804165120{255}else{(shifted/1073741824) as u8}
    })
}

#[test]
fn jpeg_idct_matches_exact_matrix() {
    if cfg!(feature="force-scalar") {
        assert!(jpeg_idct(&[0;64]).is_none());
        return;
    }
    for value in [-524288,-524287,-65537,-65536,-1,0,1,65535,65536,524287,524288] {
        let mut dc=[0i32;64];dc[0]=value;
        assert_eq!(jpeg_idct(&dc).unwrap(),jpeg_reference(&dc),"DC {value}");
        for position in 1..64 {
            let mut sparse=[0i32;64];sparse[position]=value;
            assert_eq!(jpeg_idct(&sparse).unwrap(),jpeg_reference(&sparse),"coefficient {position} value {value}");
        }
    }
    for pattern in 0..20 {
        let coefficients=std::array::from_fn(|position|match pattern {
            0=>524288,1=>-524288,
            2=>if position%2==0{524288}else{-524288},
            3=>if (position/8+position%8)%2==0{524288}else{-524288},
            4..=11=>if position/8==pattern-4{524288}else{-524288},
            _=>if position%8==pattern-12{524288}else{-524288},
        });
        assert_eq!(jpeg_idct(&coefficients).unwrap(),jpeg_reference(&coefficients),"extreme pattern {pattern}");
    }
    let mut state=0xa86462f3d1b94705u64;
    for case in 0..10000 {
        let coefficients=std::array::from_fn(|position|{
            state^=state<<13;state^=state>>7;state^=state<<17;
            if case<64 && position!=case {0} else {(state%1048577) as i32-524288}
        });
        assert_eq!(jpeg_idct(&coefficients).unwrap(),jpeg_reference(&coefficients),"random case {case}");
    }
}
#[test]
fn lossless_integer_operations() {
    for a in 0..=255u16 {for b in 0..=255u16 {
        let x=[a as u8,b as u8,255-a as u8,255-b as u8];let y=[b as u8,a as u8,b as u8,a as u8];
        assert_eq!(add_bytes(x,y),std::array::from_fn(|i|x[i].wrapping_add(y[i])));
        assert_eq!(signed_product_shift5(x,y),std::array::from_fn(|i|(x[i] as i8 as i32*y[i] as i8 as i32).div_euclid(32)));
        for c in [0,1,127,128,254,255] {
            assert_eq!(clamp_add_sub(x,y,[c;4]),std::array::from_fn(|i|(x[i] as i32+y[i] as i32-c as i32).clamp(0,255) as u8));
        }
        let xx=std::array::from_fn(|i|x[i%4]);let yy=std::array::from_fn(|i|y[(i/4+i)%4]);
        assert_eq!(clamp_add_sub16(xx,yy,[137;16]),std::array::from_fn(|j|(xx[j] as i32+yy[j] as i32-137).clamp(0,255) as u8));
        assert_eq!(add_bytes16(xx,yy),std::array::from_fn(|i|xx[i].wrapping_add(yy[i])));
        let zz=std::array::from_fn(|i|if i%2==0{0}else{255});
        assert_eq!(clamp_add_sub16(xx,yy,zz),std::array::from_fn(|i|(xx[i] as i32+yy[i] as i32-zz[i] as i32).clamp(0,255) as u8));
    }}
    for x in [i32::MIN,-65536,-513,-512,-257,-256,-255,-1,0,255,256,65535,i32::MAX] {
        let a=[x,x.saturating_add(1),x.saturating_sub(1),x/2];
        assert_eq!(wrap_bytes(a),a.map(|v|v.rem_euclid(256) as u8));
    }
}

#[test]
fn filter_pack_and_transpose() {
    for value in i16::MIN..=i16::MAX {
        let row=[value,value.saturating_add(1),value.saturating_sub(1),-1,0,127,255,256];
        assert_eq!(pack_clipped8(row),row.map(|v|v.clamp(0,255) as u8));
    }
    let mut seed=0xb284724b66103ef7u64;
    for _ in 0..2000 {
        let pixels=std::array::from_fn(|_|std::array::from_fn(|_|{
            seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;seed as u8
        }));
        let actual=transpose8(pixels);
        for row in 0..8 {
            for column in 0..8 {assert_eq!(actual[row][column],pixels[column][row]);}
        }
    }
}

#[test]
fn rgb_packing_and_alpha_rounding() {
    for alpha in 0..=255u8 {
        for color in 0..=255u8 {
            let rgba=std::array::from_fn(|j|match j%4 {0=>color,1=>255-color,2=>color^137,_=>alpha});
            let actual=premultiply4(rgba);
            for j in 0..16 {
                let expected=if j%4==3{alpha}else{((u32::from(rgba[j])*u32::from(alpha)+127)/255) as u8};
                assert_eq!(actual[j],expected);
            }
            let source=std::array::from_fn(|j|color.wrapping_add((j as u8).wrapping_mul(alpha)));
            let actual=compact_rgb16(source);
            for pixel in 0..16 {
                for channel in 0..3 {assert_eq!(actual[3*pixel+channel],source[4*pixel+channel]);}
            }
        }
    }
}

#[test]
fn paired_chroma_rows() {
    let mut seed=0xb58f34d217acc907u64;
    for case in 0..100000 {
        let mut next=||{seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;seed as u8};
        let top=std::array::from_fn(|j|if case<256{(case+j*71) as u8}else{next()});
        let bottom=std::array::from_fn(|j|if case<256{(255-case+j*37) as u8}else{next()});
        let actual=upsample_pair32(top,bottom);
        for row in 0..2 {for j in 0..32 {
            let wy=if row==0{3u32}else{1u32};let wx=if j%2==0{3u32}else{1u32};let lo=j/2;
            let expected=(wx*wy*u32::from(top[lo])+(4-wx)*wy*u32::from(top[lo+1])+wx*(4-wy)*u32::from(bottom[lo])+(4-wx)*(4-wy)*u32::from(bottom[lo+1])+8)/16;
            assert_eq!(actual[row][j],expected as u8,"case {case} row {row} column {j}");
        }}
    }
}

#[test]
fn byte_prediction_chain() {
    let mut seed=0x2736bcfd77910b33u64;
    for case in 0..200000 {
        let mut next=||{seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;seed as u8};
        let a=std::array::from_fn(|_|if case%2==0{0}else{next()});
        let top=std::array::from_fn(|_|next());let mut left=next();let mut tl=next();
        let actual=byte_chain16(a,top,left,tl);
        for j in 0..16 {
            let expected=a[j].wrapping_add((left as i32+top[j] as i32-tl as i32).clamp(0,255) as u8);
            assert_eq!(actual[j],expected,"case {case} column {j}");
            left=expected;tl=top[j];
        }
    }
}

#[test]
fn constant_quads() {
    for value in 0..=255u16 {for delta in -4096..=4096i32 {
        let a=std::array::from_fn(|j|(value+(j*53) as u16) as u8);
        let b=[delta,-delta,delta/3,0];let actual=add_quads16(a,b);
        for j in 0..16 {assert_eq!(actual[j],(a[j] as i32+b[j/4]).clamp(0,255) as u8);}
    }}
}

#[test]
fn horizontal_byte_prefixes() {
    let mut state=0x89ac6537b46ed129u64;
    for case in 0..200000 {
        state^=state<<13;state^=state>>7;state^=state<<17;let mut previous=state as u8;
        let a=std::array::from_fn(|_|{state^=state<<13;state^=state>>7;state^=state<<17;state as u8});
        let actual=prefix_bytes16(a,previous);
        for j in 0..16 {previous=previous.wrapping_add(a[j]);assert_eq!(actual[j],previous,"case {case} column {j}");}
    }
    for seed in 0..=255u16 {for value in 0..=255u16 {
        let actual=prefix_bytes16([value as u8;16],seed as u8);
        for j in 0..16 {assert_eq!(actual[j],(seed+value*(j as u16+1)) as u8);}
    }}
}

#[test]
fn identical_chroma_rows() {
    for a in 0..=255u32 {for b in 0..=255u32 {
        let input=std::array::from_fn(|i|if i%2==0{a as u8}else{b as u8});
        let got=upsample_pair32(input,input);
        for row in got {for j in 0..32 {
            let (left,right)=if j/2%2==0{(a,b)}else{(b,a)};
            let expected=if j%2==0{(3*left+right+2)/4}else{(left+3*right+2)/4};
            assert_eq!(row[j],expected as u8,"a {a} b {b} column {j}");
        }}
    }}
}

#[test]
fn wide_rgb_packing() {
    let mut state=0xa338cc6f379e21d7u64;
    for case in 0..100000 {
        let input=std::array::from_fn(|j|if case<256{(case+j*71) as u8}else{state^=state<<13;state^=state>>7;state^=state<<17;state as u8});
        let got=compact_rgb64(input);
        for j in 0..192 {assert_eq!(got[j],input[j/3*4+j%3],"case {case} byte {j}");}
        let red=std::array::from_fn(|j|input[j*4]);
        let green=std::array::from_fn(|j|input[j*4+1]);
        let blue=std::array::from_fn(|j|input[j*4+2]);
        let got=interleave_rgb64(&red,&green,&blue);
        for j in 0..64 {
            assert_eq!(&got[j*3..j*3+3],&[red[j],green[j],blue[j]],"case {case} pixel {j}");
        }
    }
}

#[test]
fn checksum_sums_match_independent_weighted_reference() {
    let mut state=0xf168ca209e7b1234u64;
    for k in 0..100000 {
        let a=std::array::from_fn(|j|{
            state=state.wrapping_mul(6364136223846793005).wrapping_add(1);
            if k<256{(k+j*71) as u8}else{(state>>32) as u8}
        });
        let expected=(a.iter().map(|&v|u32::from(v)).sum(),a.iter().enumerate().map(|(i,&v)|(16-i) as u32*u32::from(v)).sum());
        assert_eq!(adler16(a),expected);
        let b:[u8;64]=std::array::from_fn(|j|{
            state=state.wrapping_mul(6364136223846793005).wrapping_add(1);
            if k<256{(k+j*71) as u8}else{(state>>32) as u8}
        });
        let expected=(b.iter().map(|&v|u32::from(v)).sum(),b.iter().enumerate().map(|(i,&v)|(64-i) as u32*u32::from(v)).sum());
        assert_eq!(adler64(b),expected);
    }
    assert_eq!(adler16([0;16]),(0,0));assert_eq!(adler16([255;16]),(4080,34680));
    assert_eq!(adler64([0;64]),(0,0));assert_eq!(adler64([255;64]),(16320,530400));
}
