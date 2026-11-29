//! Public native codec rejection, allocation boundaries and insufficient work.
use verified_tiff::{native_lerc as l,native_webp as w,native_vp8 as v,Budget};
#[test]
fn malformed_and_zero_budget_preserve_suffixes(){
 let mut state=73185u64;
 for size in 0..1024{
  let mut bytes=vec![0;size];for b in &mut bytes{state=state.wrapping_mul(6364136223846793005).wrapping_add(1);*b=(state>>32) as u8;}
  let mut words=[0xdeadbeefu64;17];let mut mask=[0xa5;13];let mut budget=Budget{remaining:0};
  assert!(l::decode(&bytes,&mut words,&mut mask,false,&mut budget).is_err());assert_eq!(words,[0xdeadbeef;17]);assert_eq!(mask,[0xa5;13]);
  let cap=w::scratch_len(3,5).unwrap();let mut scratch=vec![[0x5a;4];cap+7];let mut pixels=[[0xa5;4];32];let mut groups=[w::EntropyGroup::empty();1];
  assert!(w::required_groups(&bytes,3,5,&mut scratch,&mut budget).is_err());assert!(w::decode(&bytes,3,5,&mut groups,&mut scratch,&mut pixels,&mut budget).is_err());assert_eq!(pixels,[[0xa5;4];32]);assert!(scratch.iter().all(|p|*p==[0x5a;4]));
  let shape=v::storage(3,5).unwrap();let mut yuv=vec![0xa5;shape.bytes+17];let mut columns=vec![v::Context::empty();shape.columns];let mut filters=vec![v::Filter::empty();shape.blocks];
  assert!(v::decode_yuv(&bytes,3,5,&mut yuv,&mut columns,&mut filters,&mut budget).is_err());assert!(yuv.iter().all(|b|*b==0xa5));assert_eq!(budget.remaining,0);
 }
}

#[test]
fn retained_webp_plan_matches_separate_decode_at_each_work_boundary() {
    let source=include_bytes!("fixtures/webp-witness.webp");
    let cap=w::scratch_len(1,1).unwrap();
    let mut storage=vec![[0x5a;4];cap+3];
    let mut planning=Budget{remaining:usize::MAX};
    let plan=w::prepare_lossless(source,1,1,&mut storage,&mut planning).unwrap();
    let fee=w::work_limit(source.len(),1,1,plan.groups()).unwrap();
    let prep=usize::MAX-planning.remaining;
    for grant in [0,prep-1,prep,fee-1,fee,fee+7] {
        let mut tables=vec![w::EntropyGroup::empty();plan.groups()];
        let mut separate_scratch=vec![[0xaa;4];cap];
        let mut expected=[[0xa5;4];4];let mut actual=expected;
        let mut old=Budget{remaining:grant};let mut new=Budget{remaining:grant};
        let separate=w::decode(source,1,1,&mut tables,&mut separate_scratch,&mut expected,&mut old);
        let retained=plan.decode(&mut tables,&mut actual,&mut new);
        assert_eq!(retained,separate);assert_eq!(new.remaining,old.remaining);
        assert_eq!(actual,expected);assert_eq!(&actual[1..],&[[0xa5;4];3]);
    }
    let mut short_budget=Budget{remaining:fee};let mut out=[[0xa5;4];2];
    assert_eq!(plan.decode(&mut [],&mut out,&mut short_budget),Err(verified_tiff::Error::OutputTooSmall));
    assert_eq!(short_budget.remaining,fee-prep);assert_eq!(out,[[0xa5;4];2]);
    assert_eq!(&storage[cap..],&[[0x5a;4];3]);
}
