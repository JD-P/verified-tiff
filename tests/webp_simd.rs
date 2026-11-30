use vstd::prelude::*;
mod webp_pixels {pub type Pixel=[u8;4];}
#[path="reference/webp_predict_scalar.rs"] mod webp_predict;
#[path="../src/webp_simd.rs"] mod kernels;
#[test]
fn lossless_lanes_match_previous_scalar() {
    let mut seed=0x274b1e998324c25du64;
    let mut pixel=||{std::array::from_fn(|_|{seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;seed as u8})};
    for i in 0..200000 {
        let p=[pixel(),pixel(),pixel(),pixel()];
        let m=if i<256{[i as u8;4]}else{pixel()};
        let colors=kernels::color4(p,m);let green=kernels::green4(p);
        for j in 0..4 {
            assert_eq!(colors[j],webp_predict::inverse_color(p[j],m));
            assert_eq!(green[j],webp_predict::add_green(p[j]));
        }
        let top=[p[3],p[2],p[1],p[0]];
        let actual=kernels::predict12x4(p,top,p[1],p[2]);
        assert_eq!(kernels::predict12x4([[0;4];4],top,p[1],p[1]),top);
        let mut left=p[1];let mut tl=p[2];
        for j in 0..4 {
            let expected=webp_predict::add_pixel(p[j],webp_predict::predict(12,left,top[j],tl,[0;4]));
            assert_eq!(actual[j],expected);
            left=expected;tl=top[j];
        }
        assert_eq!(kernels::predict12(p[0],p[1],p[2],p[3]),
            webp_predict::add_pixel(p[0],webp_predict::predict(12,p[1],p[2],p[3],[0;4])));
    }
}

#[test]
fn yuv_lanes_match_every_input_triplet() {
    for u in 0..=255u8 {
        for v in 0..=255u8 {
            for base in (0..256u16).step_by(8) {
                let y=std::array::from_fn(|j|(base+j as u16) as u8);
                let actual=verified_tiff_simd::yuv8(y,[u;8],[v;8]);
                for j in 0..8 {
                    let yy=i64::from(y[j])*19077/256;
                    let clip=|value:i64|(value.max(0)/64).min(255) as u8;
                    assert_eq!(actual[j],[
                        clip(yy+i64::from(v)*26149/256-14234),
                        clip(yy-i64::from(u)*6419/256-i64::from(v)*13320/256+8708),
                        clip(yy+i64::from(u)*33050/256-17685),255]);
                }
            }
        }
    }
}

#[test]
fn wide_yuv_matches_every_input_triplet() {
    for u in 0..=255u8 {
        for v in 0..=255u8 {
            for base in (0..256u16).step_by(32) {
                let y=std::array::from_fn(|j|(base+j as u16) as u8);
                let actual=verified_tiff_simd::yuv32(y,[u;32],[v;32]);
                let packed=verified_tiff_simd::yuv32_rgb(y,[u;32],[v;32]);
                for j in 0..32 {
                    let yy=i64::from(y[j])*19077/256;
                    let clip=|value:i64|(value.max(0)/64).min(255) as u8;
                    let expected=[
                        clip(yy+i64::from(v)*26149/256-14234),
                        clip(yy-i64::from(u)*6419/256-i64::from(v)*13320/256+8708),
                        clip(yy+i64::from(u)*33050/256-17685),255];
                    assert_eq!(actual[j],expected);assert_eq!(&packed[3*j..3*j+3],&expected[..3]);
                }
            }
        }
    }
}

#[test]
fn chroma_lanes_match_bilinear_weights() {
    let mut seed=0x82c81445dfea731bu64;
    for _ in 0..200000 {
        let mut next=||{seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;seed as u8};
        let upper=std::array::from_fn(|_|next());
        let lower=std::array::from_fn(|_|next());
        for odd in [false,true] {
            let actual=verified_tiff_simd::upsample8(upper,lower,odd);
            for j in 0..8 {
                let left=(j+1)/2;let right=left+1;
                let wx=if j%2==0{1u32}else{3u32};
                let wy=if odd{3u32}else{1u32};
                let top=wx*u32::from(upper[left])+(4-wx)*u32::from(upper[right]);
                let bottom=wx*u32::from(lower[left])+(4-wx)*u32::from(lower[right]);
                assert_eq!(actual[j],((wy*top+(4-wy)*bottom+8)/16) as u8);
            }
        }
    }
}

#[test]
fn zero_residuals_preserve_clipping_at_each_pixel() {
    let mut seed=0xf19375274a61b9e3u64;
    let mut next=||{seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;seed as u8};
    for _ in 0..50000 {
        let top_left=std::array::from_fn(|_|next());
        let top=std::array::from_fn(|_|std::array::from_fn(|_|next()));
        let mut left=top_left.map(|v|v.wrapping_add(7));
        let original=left;let mut tl=top_left;
        let expected=std::array::from_fn(|i|{
            let p=webp_predict::predict(12,left,top[i],tl,[0;4]);left=p;tl=top[i];p
        });
        assert_eq!(kernels::predict12x4([[0;4];4],top,original,top_left),expected);
    }
}
