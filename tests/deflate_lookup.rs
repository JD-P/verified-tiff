use verified_tiff::{native, Budget, Error};

const WIRE: &[u8] = include_bytes!("fixtures/deflate-lerc.zlib");
const EXPECTED: &[u8] = include_bytes!("fixtures/deflate-lerc.raw");

// Independently decoded zlib data exercises the short header cache, long
// canonical codes, and the padded literal and distance alphabets.
#[test]
fn dynamic_lookup_matches_zlib_with_exact_budget_and_suffix() {
    for cap in [EXPECTED.len(), EXPECTED.len() + 29] {
        let fee = native::work_limit(WIRE.len(), cap).unwrap();
        let mut out = vec![0xa5; cap + 17];
        let mut budget = Budget { remaining: fee };
        assert_eq!(native::inflate(WIRE, cap, &mut out, &mut budget), Ok(EXPECTED.len()));
        assert_eq!(&out[..EXPECTED.len()], EXPECTED);
        assert!(out[cap..].iter().all(|&v| v == 0xa5));
        assert_eq!(budget.remaining, 0);
        let mut budget = Budget { remaining: fee - 1 };
        assert_eq!(native::inflate(WIRE, cap, &mut out, &mut budget), Err(Error::Limit));
        assert!(out[cap..].iter().all(|&v| v == 0xa5));
    }
}

#[test]
fn dynamic_lookup_keeps_checksum_endings_and_output_bounds() {
    let cap = EXPECTED.len();
    let mut invalid = vec![];
    for n in [0, 1, 5, WIRE.len() / 2, WIRE.len() - 4, WIRE.len() - 1] {
        invalid.push(WIRE[..n].to_vec());
    }
    let mut checksum = WIRE.to_vec();
    *checksum.last_mut().unwrap() ^= 1;
    invalid.push(checksum);
    let mut trailing = WIRE.to_vec();
    trailing.push(0);
    invalid.push(trailing);
    for wire in invalid {
        let fee = native::work_limit(wire.len(), cap).unwrap();
        let mut out = vec![0xa5; cap + 17];
        assert!(native::inflate(&wire, cap, &mut out, &mut Budget { remaining: fee }).is_err());
        assert!(out[cap..].iter().all(|&v| v == 0xa5));
    }
    let fee = native::work_limit(WIRE.len(), cap - 1).unwrap();
    let mut out = vec![0xa5; cap + 17];
    assert!(native::inflate(WIRE, cap - 1, &mut out, &mut Budget { remaining: fee }).is_err());
    assert!(out[cap - 1..].iter().all(|&v| v == 0xa5));
}
