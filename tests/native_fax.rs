use verified_tiff::{native_fax, Budget, Error};

fn bytes(bits: &str, lsb: bool) -> Vec<u8> {
    let mut out = vec![0u8; (bits.len() + 7) / 8];
    for (i, b) in bits.bytes().enumerate() {
        assert!(b == b'0' || b == b'1');
        out[i / 8] |= (b - b'0') << (7 - i % 8);
    }
    if lsb { for v in &mut out { *v = v.reverse_bits(); } }
    out
}

fn check(bits: &str, w: usize, h: usize, codec: usize, expected: &[u8]) {
    for lsb in [false, true] {
        let source = bytes(bits, lsb);
        let fee = (64 * source.len() + 4 * w * h + 64 * h + 1)
            * if codec == 2 { 1 } else { 2 };
        for grant in [fee - 1, fee, fee + 13] {
            let mut out = vec![0xa5; expected.len() + 11];
            let mut budget = Budget { remaining: grant };
            let result = native_fax::decode_packed(&source, w, h, codec, 0, lsb, &mut out, &mut budget);
            if grant < fee {
                assert_eq!(result, Err(Error::Limit));
                assert!(out.iter().all(|v| *v == 0xa5));
                assert_eq!(budget.remaining, grant);
            } else {
                result.unwrap();
                assert_eq!(&out[..expected.len()], expected);
                assert_eq!(budget.remaining, grant - fee);
            }
            assert!(out[expected.len()..].iter().all(|v| *v == 0xa5));
        }
        let mut out = vec![0xa5; expected.len() + 11];
        let mut budget = Budget { remaining: fee };
        assert_eq!(native_fax::decode_packed(&source, w, h, codec, 0, lsb, &mut out[..expected.len()-1], &mut budget), Err(Error::OutputTooSmall));
        assert!(out.iter().all(|v| *v == 0xa5));
        assert_eq!(budget.remaining, fee);
        // Whole trailing bytes are forbidden even when all pixels were decoded.
        let mut junk = source.clone(); junk.push(0);
        let mut budget = Budget { remaining: usize::MAX };
        assert!(native_fax::decode_packed(&junk, w, h, codec, 0, lsb, &mut out, &mut budget).is_err());
        assert!(out[expected.len()..].iter().all(|v| *v == 0xa5));
    }
}

#[test]
fn independently_coded_rows_padding_quotas_and_suffixes() {
    // T.4: white 3 = 1000, black 2 = 11, white 3 = 1000.
    check("1000111000", 8, 1, 2, &[0x18]);
    check("0000000000011000111000", 8, 1, 3, &[0x18]);
    // T.6: horizontal, white 3, black 2, then vertical zero to width 8.
    check("0011000111", 8, 1, 4, &[0x18]);
    // The next identical row is three vertical-zero codes.
    check("0011000111111", 8, 2, 4, &[0x18, 0x18]);
    check("000111", 1, 1, 2, &[0]);
    check("00100110101010", 1, 1, 4, &[0x80]);
}

#[test]
fn endpoint_capacity_falls_back_without_losing_duplicates_or_pixels() {
    let pairs = "000111010".repeat(2048); // white 1, black 1.
    check(&pairs, 4096, 1, 2, &vec![0x55; 512]);
    check(&("000000000001".to_owned() + &pairs), 4096, 1, 3, &vec![0x55; 512]);
    check(&"001000111010".repeat(2048), 4096, 1, 4, &vec![0x55; 512]);
    // Repeated zero/zero horizontal pairs remain significant in the 2D model.
    let mut zero_pairs = "001001101010000110111".repeat(130);
    zero_pairs.push_str("001100110000110111"); // white 8, black 0.
    check(&zero_pairs, 8, 1, 4, &[0]);
}
