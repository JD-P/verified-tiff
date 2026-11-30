use verified_tiff::Error;
use vstd::prelude::*;
fn bit_divisor(n:usize)->u8{1u8<<n}
#[path="../src/vp8_window.rs"] mod vp8_window;
#[path="../src/zstd_bits.rs"] mod zstd_bits;
#[path="../src/lerc_word.rs"] mod lerc_word;
#[path="../src/vp8_bool.rs"] mod vp8_bool;
#[path="../src/vp8_tree.rs"] mod vp8_tree;
#[path="../src/vp8_coeff.rs"] mod vp8_coeff;
#[path="../src/vp8_transform.rs"] mod vp8_transform;
#[path="../src/vp8_predict.rs"] mod vp8_predict;
#[path="../src/vp8_filter_kernel.rs"] mod vp8_filter_kernel;
#[path="../src/vp8_filter_write.rs"] mod vp8_filter_write;
#[path="../src/vp8_filter_lanes.rs"] mod vp8_filter_lanes;
#[test]
fn upstream_arithmetic_and_transforms(){
 let mut state=0x73352ba10623995du64;
 let mut next=||{state=state.wrapping_mul(6364136223846793005).wrapping_add(1);(state>>32) as u32};
 let mut input=Vec::new();let mut expected=Vec::new();
 for _ in 0..1000{
  let mut data=[0u8;256];let mut probs=[0u8;256];for v in &mut data{*v=next() as u8;}data[0]%=255;for p in &mut probs{*p=next() as u8;}
  input.push(0);input.extend(data);input.extend(probs);let mut r=vp8_bool::start(0,256);
  for p in probs{let (b,t)=vp8_bool::bit(&data,r,p).unwrap();r=t;expected.push(b as u8);}
 }
 for i in 0..10000{for kind in 1..=2{
  input.push(kind);let mut c=[0i32;16];for v in &mut c{*v=if i<100 || kind==2{((next()%4096) as i32)-2048}else{next() as i16 as i32};input.extend((*v as i16).to_le_bytes());}
  let got=vp8_transform::transform(&c,kind==1);
  if kind==1{for v in got{expected.extend((v as i16).to_le_bytes());}}
  else{for v in got{let pred=next() as u8;input.push(pred);expected.push((v+pred as i32).clamp(0,255) as u8);}}
 }}
 // Every legal DC coefficient checks the shortcut against upstream. AC
 // impulses at every position exercise the fallback and signed rounding.
 for dc in -32768i32..=32767{for kind in 1..=2{
  input.push(kind);let mut c=[0i32;16];c[0]=dc;for v in c{input.extend((v as i16).to_le_bytes());}
  let got=vp8_transform::transform(&c,kind==1);
  if kind==1{for v in got{expected.extend((v as i16).to_le_bytes());}}
  else{for v in got{let pred=127u8;input.push(pred);expected.push((v+pred as i32).clamp(0,255) as u8);}}
 }}
 for at in 1..16{for ac in [-32768i32,-2048,-1,1,2047,32767]{for kind in 1..=2{
  input.push(kind);let mut c=[0i32;16];c[0]=-13;c[at]=ac;for v in c{input.extend((v as i16).to_le_bytes());}
  let got=vp8_transform::transform(&c,kind==1);
  if kind==1{for v in got{expected.extend((v as i16).to_le_bytes());}}
  else{for v in got{input.push(127);expected.push((v+127).clamp(0,255) as u8);}}
 }}}
 for i in 0..1000{for mode in 0..10{let mut e=[0u8;13];for v in &mut e{*v=if i<2{(i*255) as u8}else{next() as u8};}input.push(mode+3);input.extend(e);for k in 0..16{expected.push(vp8_predict::predict4(&e,mode as usize,k));}}}
 for i in 0..100000{let simple=next()%2!=0;let edge=next()%2!=0;let limit=(next()%194) as u8;let inner=(next()%64) as u8;let hev=(next()%3) as u8;let mut e=[0u8;8];let base=(next()%240) as u8;for v in &mut e{*v=if i%2==0{next() as u8}else{base+(next()%16) as u8};}input.extend([13,simple as u8,edge as u8,limit,inner,hev]);input.extend(e);expected.extend(vp8_filter_kernel::filter(&e,simple,edge,limit,inner,hev));}
 // Check each position in a packed filter against the independent libwebp
 // kernel, including both orientations, padding and the bytes outside the block.
 for batch in 0..1024 {
     let base = 3;
     let pitch = 13;
     let vertical = batch % 2 == 0;
     let (tap_step, lane_step) = if vertical { (1, pitch) } else { (pitch, 1) };
     let simple = next() % 2 == 0;
     let edge = next() % 2 == 0;
     let limit = (next() % 194) as u8;
     let inner = (next() % 64) as u8;
     let threshold = (next() % 3) as u8;
     let mut pixels = [0xa7; 111];
     for lane in 0..8 {
         let center = (next() % 240) as u8;
         for tap in 0..8 {
             pixels[base + lane * lane_step + tap * tap_step] = match (batch + lane) % 3 {
                 0 => next() as u8,
                 1 => center + (next() % 16) as u8,
                 _ => center,
             };
         }
     }
     let original = pixels;
     vp8_filter_lanes::run(&mut pixels, base, tap_step, lane_step, simple, edge, limit, inner, threshold);
     for lane in 0..8 {
         input.extend([13, simple as u8, edge as u8, limit, inner, threshold]);
         for tap in 0..8 {
             let at = base + lane * lane_step + tap * tap_step;
             input.push(original[at]);
             expected.push(pixels[at]);
         }
     }
     for i in 0..pixels.len() {
         if i < base || (i - base) / pitch >= 8 || (i - base) % pitch >= 8 {
             assert_eq!(pixels[i], original[i]);
         }
     }
 }
 std::fs::write("target/vp8-primitives.in",input).unwrap();
 let status=std::process::Command::new("target/vp8-primitives-oracle").args(["target/vp8-primitives.in","target/vp8-primitives.out"]).status().unwrap();assert!(status.success());
 let actual=std::fs::read("target/vp8-primitives.out").unwrap();assert_eq!(actual.len(),expected.len());
 for (i,(a,b)) in actual.iter().zip(&expected).enumerate(){assert_eq!(a,b,"upstream primitive byte {i}");}
}

// Frozen pre-SSE2 source is an independent regression oracle for wide values
// beyond the defined range of libwebp's 16-bit SIMD transform.
#[path="reference/vp8_transform_scalar.rs"] mod scalar_transform;
#[test]
fn wide_transform_matches_previous_scalar() {
 let mut seed=0x1da3c65b44aa3269u64;
 for _ in 0..20000 {
  let c=std::array::from_fn(|_|{seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;seed as i16 as i32});
  for walsh in [false,true] {assert_eq!(vp8_transform::transform(&c,walsh),scalar_transform::transform(&c,walsh));}
 }
}

#[test]
fn arithmetic_window_stops_at_the_partition_end() {
    // Keep bytes on either side of every tested partition. Compare the
    // delayed final decision and exact consumed position with a one-bit reader.
    let data: Vec<u8> = (0..80).map(|i| ((i * 151 + 53) % 255) as u8).collect();
    for start in 0..8 {
        for len in 0..=32 {
            let end = start + len;
            let mut reader = vp8_bool::start(start, end);
            let mut position = start * 8;
            let mut range = 255u32;
            let mut value = 0u32;
            for step in 0..600 {
                let probability = [0, 255, 128, 1, 254, 127, 173][step % 7];
                let actual = vp8_bool::bit(&data, reader, probability);
                if step == 0 {
                    if start == end {
                        assert!(actual.is_err());
                        break;
                    }
                    value = u32::from(data[start]);
                    position += 8;
                }
                while range < 128 && position < 8 * end {
                    let bit = (data[position / 8] >> (7 - position % 8)) & 1;
                    value = 2 * value + u32::from(bit);
                    range *= 2;
                    position += 1;
                }
                if range < 128 {
                    assert!(actual.is_err(), "start={start} len={len} step={step}");
                    break;
                }
                let split = 1 + ((range - 1) * u32::from(probability)) / 256;
                let expected = value >= split;
                if expected { value -= split; range -= split; } else { range = split; }
                let (bit, next) = actual.unwrap();
                assert_eq!((bit, next.pos, next.value, next.range), (expected, position, value, range));
                reader = next;
            }
        }
    }
    assert!(vp8_bool::bit(&[255, 0], vp8_bool::start(0, 2), 128).is_err());
}
