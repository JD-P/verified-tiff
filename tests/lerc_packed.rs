use verified_tiff::{native_lerc, Budget};

fn checksum(s: &mut [u8]) {
    let (mut a, mut b) = (65535u32, 65535u32);
    for pair in s[14..].chunks(2) {
        let word = (pair[0] as u32) * 256 + pair.get(1).copied().unwrap_or(0) as u32;
        a += word; a = (a & 65535) + (a >> 16);
        b += a; b = (b & 65535) + (b >> 16);
    }
    s[10..14].copy_from_slice(&((b << 16) | a).to_le_bytes());
}
fn sample(kind: usize, q: usize) -> u64 {
    match kind { 6 => (q as f32).to_bits() as u64, 7 => (q as f64).to_bits(), _ => q as u64 }
}
fn blob(kind: usize, w: usize, h: usize) -> (Vec<u8>, Vec<u64>, usize) {
    let n = if kind < 4 { 2 } else if kind < 7 { 4 } else { 8 };
    let mut s = vec![0u8; 70]; s[..6].copy_from_slice(b"Lerc2 ");
    for (at, value) in [(6,4), (14,h), (18,w), (22,1), (26,w*h), (30,8), (38,kind)] {
        s[at..at+4].copy_from_slice(&(value as u32).to_le_bytes());
    }
    for (at, value) in [(42,0.5f64), (50,0.0), (58,63.0)] {
        s[at..at+8].copy_from_slice(&value.to_le_bytes());
    }
    s.extend_from_slice(&sample(kind,0).to_le_bytes()[..n]);
    s.extend_from_slice(&sample(kind,63).to_le_bytes()[..n]);
    s.push(0); // Micro-block mode, rather than an image-wide raw sweep.
    let (offset_code, offset_bytes) = match kind { 2|3 => (1,1), 4 => (3,1), 5|6 => (2,1), _ => (3,2) };
    for y in (0..h).step_by(8) { for x in (0..w).step_by(8) {
        let (bw,bh) = ((w-x).min(8),(h-y).min(8));
        s.push((offset_code*64+(x/8%16)*4+1) as u8);
        s.extend(std::iter::repeat_n(0,offset_bytes));
        s.extend([0x86,(bw*bh) as u8]); // Six-bit fields, one-byte count.
        let start=s.len();s.resize(start+(bw*bh*6+7)/8,0);
        for yy in 0..bh { for xx in 0..bw {
            let q=((y+yy)*w+x+xx)%64;
            let index=yy*bw+xx;
            for bit in 0..6 { s[start+(6*index+bit)/8] |= (((q>>bit)&1) as u8)<<((6*index+bit)%8); }
        }}
    }}
    let length=s.len() as u32;s[34..38].copy_from_slice(&length.to_le_bytes());checksum(&mut s);
    (s,(0..w*h).map(|i|sample(kind,i%64)).collect(),n)
}

fn mixed_blob(kind:usize,w:usize,h:usize) -> (Vec<u8>,Vec<u64>,usize) {
    let (header,_,n)=blob(kind,w,h);let mut s=header[..70+2*n+1].to_vec();let mut expected=vec![0u64;w*h];
    let (offset_code,offset_bytes)=match kind{2|3=>(1,1),4=>(3,1),5|6=>(2,1),_=>(3,2)};
    let mut block=0;
    for y in (0..h).step_by(8) {for x in (0..w).step_by(8) {
        let (bw,bh)=((w-x).min(8),(h-y).min(8));let mode=block%4;block+=1;
        s.push(((x/8%16)*4+mode+if mode==1||mode==3{64*offset_code}else{0}) as u8);
        if mode==1||mode==3 {s.extend_from_slice(&(if mode==3{7u64}else{0}).to_le_bytes()[..offset_bytes]);}
        let start=if mode==1{s.extend([0x86,(bw*bh) as u8]);let start=s.len();s.resize(start+(bw*bh*6+7)/8,0);start}else{0};
        for yy in 0..bh {for xx in 0..bw {
            let q=((y+yy)*w+x+xx)%64;let i=yy*bw+xx;
            let v=if mode==2{0}else if mode==3{sample(kind,7)}else{sample(kind,q)};
            let v=if mode==0&&q==0&&kind==6{0x7fc01234}else if mode==0&&q==0&&kind==7{0x7ff8000000012345}else{v};
            expected[(y+yy)*w+x+xx]=v;
            if mode==0{s.extend_from_slice(&v.to_le_bytes()[..n]);}
            if mode==1 {for bit in 0..6{s[start+(6*i+bit)/8]|=(((q>>bit)&1) as u8)<<((6*i+bit)%8);}}
        }}
    }}
    let length=s.len() as u32;s[34..38].copy_from_slice(&length.to_le_bytes());checksum(&mut s);(s,expected,n)
}

#[test]
fn dense_typed_output_matches_independent_pixels_and_the_word_api() {
    for kind in 2..8 { for (w,h) in [(8,8),(9,9),(17,19)] {for mixed in [false,true] {
        let (source,expected,n)=if mixed{mixed_blob(kind,w,h)}else{blob(kind,w,h)};
        let fee=native_lerc::work_limit(&source).unwrap();
        let mut words=vec![0xa5u64;w*h+7];let mut mask=vec![0xa5;(w*h+7)/8+9];
        native_lerc::decode(&source,&mut words,&mut mask,false,&mut Budget{remaining:fee}).unwrap();
        assert_eq!(&words[..w*h],expected);
        assert_eq!(&words[w*h..],&[0xa5;7]);
        for le in [false,true] {
            let mut out=vec![0xa5;n*w*h+11];let mut budget=Budget{remaining:fee+13};
            let result=native_lerc::try_decode_packed(&source,&mut out,le,&mut budget);
            let info=result.expect("dense typed shortcut must run with hardware or software arithmetic");
            assert_eq!((info.width,info.height,info.datatype),(w,h,kind));
            let bytes:Vec<_>=expected.iter().flat_map(|v| {
                let a=if le{v.to_le_bytes()}else{v.to_be_bytes()};
                if le{a[..n].to_vec()}else{a[8-n..].to_vec()}
            }).collect();
            assert_eq!(&out[..bytes.len()],bytes);assert_eq!(&out[bytes.len()..],&[0xa5;11]);
            assert_eq!(budget.remaining,13);
        }
        let path=std::path::Path::new("target/lerc-fax-parity/hand-cases");std::fs::create_dir_all(path).unwrap();
        std::fs::write(path.join(format!("{kind}-{w}-{h}-{}.lerc",if mixed{"mixed"}else{"quantized"})),&source).unwrap();
        let bytes:Vec<_>=expected.iter().flat_map(|v|v.to_le_bytes()[..n].to_vec()).collect();
        std::fs::write(path.join(format!("{kind}-{w}-{h}-{}.expected",if mixed{"mixed"}else{"quantized"})),bytes).unwrap();
    }}}
}

#[test]
fn insufficient_resources_and_bad_checksums_leave_the_optional_budget_intact() {
    let (source,_,n)=blob(6,9,9);let fee=native_lerc::work_limit(&source).unwrap();
    for (len,grant) in [(81*n-1,fee),(81*n+11,fee-1)] {
        let mut out=vec![0xa5;len];let mut budget=Budget{remaining:grant};
        assert!(native_lerc::try_decode_packed(&source,&mut out,true,&mut budget).is_none());
        assert_eq!(budget.remaining,grant);assert!(out.iter().all(|v|*v==0xa5));
    }
    let mut bad=source.clone();*bad.last_mut().unwrap()^=1;
    let mut out=vec![0xa5;81*n+11];let mut budget=Budget{remaining:fee};
    assert!(native_lerc::try_decode_packed(&bad,&mut out,true,&mut budget).is_none());
    assert_eq!(budget.remaining,fee);assert!(out.iter().all(|v|*v==0xa5));
    let mut zeroed=vec![0u64;81+7];let mut mask=vec![0xa5;(81+7)/8+3];
    let mut work=Budget{remaining:fee};native_lerc::decode_zeroed(&source,&mut zeroed,&mut mask,false,&mut work).unwrap();
    assert_eq!(&zeroed[81..],&[0;7]);assert_eq!(work.remaining,0);
}
