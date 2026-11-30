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
#[path="../src/vp8_filter_bytes.rs"] mod vp8_filter_bytes;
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

#[test]
fn saturating_filter_matches_wide_kernel() {
    let mut seed=0x7563701aab84de29u64;
    for case in 0..100000 {
        let mut next=||{seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;seed as u8};
        let base=next();
        let taps:[[u8;8];8]=std::array::from_fn(|_|std::array::from_fn(|_|if case%2==0{next()}else{base.saturating_add(next()%16)}));
        let limit=if case%16==0{254}else{next()%255};let inner=next();let threshold=next();
        for simple in [false,true] {for edge in [false,true] {
            let actual=vp8_filter_bytes::rows(taps,simple,edge,limit,inner,threshold);
            for lane in 0..8 {
                let input=std::array::from_fn(|k|taps[k][lane]);
                let expected=vp8_filter_kernel::filter(&input,simple,edge,limit,inner,threshold);
                for k in 0..8 {assert_eq!(actual[k][lane],expected[k],"case {case} lane {lane} tap {k}");}
            }
        }}
    }
}

#[test]
fn sixteen_position_filter_keeps_scatter_and_frame() {
    let mut state=0xbb63917428def5d7u64;
    for case in 0..1024 {
        let mut next=||{state^=state<<13;state^=state>>7;state^=state<<17;state as u8};
        let base=next();
        let before:Vec<u8>=(0..768).map(|_|if case%2==0{next()}else{base.saturating_add(next()%16)}).collect();
        let limit=next()%255;let inner=next();let threshold=next();
        for (stride,pitch) in [(1usize,32usize),(32,1)] {
            for simple in [false,true] {for edge in [false,true] {
                let mut actual=before.clone();let mut expected=before.clone();
                vp8_filter_lanes::run16(&mut actual,3,stride,pitch,simple,edge,limit,inner,threshold);
                for lane in 0..16 {
                    vp8_filter_write::filter(&mut expected,3+lane*pitch,stride,simple,edge,limit,inner,threshold);
                }
                assert_eq!(actual,expected,"case {case} stride {stride} simple {simple} edge {edge}");
            }}
        }
    }
}

#[test]
fn paired_chroma_filters_match_original_wide_kernel() {
    let mut state=0xa1786b2c93f301d5u64;
    for case in 0..20000 {
        let mut next=||{state^=state<<13;state^=state>>7;state^=state<<17;state as u8};
        let vertical=case%2==0;let delta=23;let base=3;
        let (stride,pitch)=if vertical{(1,delta)}else{(delta,1)};
        let mut u=std::array::from_fn::<_,200,_>(|_|next());let mut v=std::array::from_fn::<_,200,_>(|_|next());
        for plane in [&mut u,&mut v] {for lane in 0..8 {
            let center=next()%240;
            for tap in 0..8 {plane[base+lane*pitch+tap*stride]=match case%3{0=>next(),1=>center+next()%16,_=>center};}
        }}
        let simple=next()%2!=0;let edge=next()%2!=0;let limit=next()%255;let inner=next();let threshold=next();
        let mut eu=u;let mut ev=v;
        for p in [&mut eu,&mut ev] {for lane in 0..8 {vp8_filter_write::filter(p,base+lane*pitch,stride,simple,edge,limit,inner,threshold);}}
        vp8_filter_lanes::run_pair(&mut u,&mut v,base,stride,pitch,simple,edge,limit,inner,threshold);
        assert_eq!(u,eu,"U case {case}");assert_eq!(v,ev,"V case {case}");
    }
}

#[test]
fn rgb_output_matches_rgba_for_every_tail_length() {
    use verified_tiff::{native_vp8 as vp8,Budget};
    let mut state=0x18bf3d17a647e25bu64;
    for w in 1..=100 {for h in [1,2,3,4,5,17] {
        let info=vp8::storage(w,h).unwrap();
        let yuv:Vec<u8>=(0..info.bytes).map(|_|{state^=state<<13;state^=state>>7;state^=state<<17;state as u8}).collect();
        let n=w*h;let fee=1000*n;
        let mut rgba=vec![[0xb7;4];n+7];let mut rgb=vec![0xa3;3*n+23];
        let mut a=Budget{remaining:fee};let mut b=Budget{remaining:fee};
        vp8::render_rgba(&yuv,w,h,&mut rgba,&mut a).unwrap();vp8::render_rgb(&yuv,w,h,&mut rgb,&mut b).unwrap();
        assert_eq!((a.remaining,b.remaining),(0,0));
        for i in 0..n {assert_eq!(&rgb[3*i..3*i+3],&rgba[i][..3],"width {w} height {h} pixel {i}");}
        assert_eq!(&rgb[3*n..],&[0xa3;23]);assert_eq!(&rgba[n..],&[[0xb7;4];7]);
        let mut limited=vec![0xc4;3*n+1];let mut budget=Budget{remaining:fee-1};
        assert!(vp8::render_rgb(&yuv,w,h,&mut limited,&mut budget).is_err());assert!(limited.iter().all(|x|*x==0xc4));assert_eq!(budget.remaining,fee-1);
        let mut short=vec![0x9d;3*n-1];let mut budget=Budget{remaining:fee};
        assert!(vp8::render_rgb(&yuv,w,h,&mut short,&mut budget).is_err());assert!(short.iter().all(|x|*x==0x9d));assert_eq!(budget.remaining,fee);
    }}
}
