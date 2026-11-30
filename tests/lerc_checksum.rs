use vstd::prelude::*;
#[path = "../src/lerc_checksum.rs"]
mod lerc_checksum;

fn reference(input: &[u8]) -> u32 {
    // Independent modular definition; production delays one's-complement
    // folding over bounded weighted batches.
    let (mut a,mut b)=(0u64,0u64);
    for bytes in input.chunks(2) {
        let word=256*bytes[0] as u64+bytes.get(1).copied().unwrap_or(0) as u64;
        a=(a+word)%65535;b=(b+a)%65535;
    }
    let a=if a==0{65535}else{a};let b=if b==0{65535}else{b};
    ((b<<16)|a) as u32
}

#[test]
fn chunk_carries_odd_tails_and_offsets_match_modular_fletcher() {
    let mut state=0x53a94ca87db9c251u64;
    for n in [0,1,2,3,7,8,9,701,702,703,704,705,706,707,1407,1408,1409,65535] {
        for start in 0..14 {for pattern in 0..4 {
            let mut input=vec![0u8;start+n];
            for byte in &mut input {
                state=state.wrapping_mul(6364136223846793005).wrapping_add(1);
                *byte=match pattern{0=>0,1=>255,2=>254,_=>(state>>32) as u8};
            }
            assert_eq!(lerc_checksum::compute(&input,start),reference(&input[start..]),"{n} {start} {pattern}");
        }}
    }
}
