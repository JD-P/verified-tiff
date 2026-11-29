use verified_tiff::{native_samples,Error};
use vstd::prelude::*;
fn bit_divisor(n:usize)->u8 {1<<n}
#[path="../src/zstd_bits.rs"] mod zstd_bits;
#[path="../src/lerc_word.rs"] mod lerc_word;
#[path="../src/lerc_bits.rs"] mod lerc_bits;

#[test]
fn every_width_alignment_and_short_ending_matches_independent_bits(){
    let mut state=0x12345678abcdef91u64;
    for _ in 0..64 {
        let mut data=[0u8;16];
        for b in &mut data {state=state.wrapping_mul(6364136223846793005).wrapping_add(1);*b=(state>>32) as u8;}
        for end in 0..=16 {for p in 0..=end*8 {for n in 0..=32 {
            let got=lerc_word::read(&data,p,end,n);
            if p+n>end*8 {assert_eq!(got,Err(Error::Truncated));}
            else {
                let mut wanted=0u32;
                for i in 0..n {wanted|=(((data[(p+i)/8]>>((p+i)%8))&1) as u32)<<i;}
                assert_eq!(got,Ok(wanted),"end={end} p={p} n={n}");
            }
        }}}
    }
}

#[test]
fn dense_byte_blocks_end_on_each_possible_group_tail() {
    for width in [8usize,9] {
        for n in 0usize..=256 {
            let mut block=vec![0x37,64|width as u8,n as u8,(n>>8) as u8];
            block.resize(4+(n*width).div_ceil(8),0);
            let expected:Vec<u32>=(0..n).map(|i| ((i*71+n*13)&((1<<width)-1)) as u32).collect();
            for (k,&sample) in expected.iter().enumerate() {
                for j in 0..width {
                    let bit=k*width+j;
                    block[4+bit/8]|=(((sample>>j)&1) as u8)<<(bit%8);
                }
            }
            let mut out=[u32::MAX;256];
            assert_eq!(lerc_bits::decode_into(&block,1,&mut out),Ok((block.len(),n)));
            assert_eq!(&out[..n],expected);
            assert!(out[n..].iter().all(|&v|v==u32::MAX));
            if n>0 {assert!(lerc_bits::decode_into(&block[..block.len()-1],1,&mut out).is_err());}
        }
    }
}
