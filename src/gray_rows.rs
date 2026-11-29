//! Initialize a caller's ABGR row from validated packed or byte grayscale samples.
use core::mem::MaybeUninit;
use vstd::prelude::*;

verus! {

pub open spec fn initialized(word: MaybeUninit<u32>) -> Option<u32> {
    vstd::std_specs::maybe_uninit::MaybeUninitAdditionalSpecFns::as_option(word)
}

pub open spec fn bit_color(byte: u8, bit: int, invert: bool) -> u32 {
    if (((byte >> ((7 - bit) as u8)) & 1u8) == 1u8) != invert {
        0xffffffffu32
    } else {
        0xff000000u32
    }
}

pub fn bilevel_table(invert: bool) -> (table: [[u32; 8]; 256])
    ensures forall|v: int, j: int| 0 <= v < 256 && 0 <= j < 8 ==>
        #[trigger] table@[v]@[j] == bit_color(v as u8, j, invert),
{
    let mut table = [[0u32; 8]; 256];
    let mut v = 0usize;
    while v < 256
        invariant v <= 256, forall|a: int, b: int| 0 <= a < v && 0 <= b < 8 ==>
            #[trigger] table@[a]@[b] == bit_color(a as u8, b, invert),
        decreases 256 - v,
    {
        let mut cell = [0u32; 8];
        let mut j = 0usize;
        while j < 8
            invariant j <= 8, forall|b: int| 0 <= b < j ==>
                #[trigger] cell@[b] == bit_color(v as u8, b, invert),
            decreases 8 - j,
        {
            let set = (((v as u8) >> ((7 - j) as u8)) & 1u8) == 1u8;
            cell[j] = if set != invert { 0xffffffffu32 } else { 0xff000000u32 };
            j += 1;
        }
        table[v] = cell;
        v += 1;
    }
    table
}

#[inline(always)]
fn write_octet(out: &mut [MaybeUninit<u32>], at: usize, src: &[u32; 8])
    requires at as int + 8 <= old(out).len(),
    ensures final(out).len() == old(out).len(),
        forall|k: int| at <= k < at as int + 8 ==>
            #[trigger] initialized(final(out)@[k]) == Some(src@[k - at]),
        forall|k: int| 0 <= k < at ==> #[trigger] final(out)@[k] == old(out)@[k],
{
    let mut j = 0usize;
    while j < 8
        invariant j <= 8, out.len() == old(out).len(), at as int + 8 <= out.len(),
            forall|k: int| at <= k < at as int + j ==>
                #[trigger] initialized(out@[k]) == Some(src@[k - at]),
            forall|k: int| 0 <= k < at ==> #[trigger] out@[k] == old(out)@[k],
        decreases 8 - j,
    {
        out[at + j] = MaybeUninit::new(src[j]);
        j += 1;
    }
}

pub fn bilevel(src: &[u8], table: &[[u32; 8]; 256], out: &mut [MaybeUninit<u32>])
    requires old(out).len() <= 65536, (old(out).len() + 7) / 8 <= src.len(),
    ensures final(out).len() == old(out).len(),
        forall|k: int| 0 <= k < final(out).len() ==>
            #[trigger] initialized(final(out)@[k]) == Some(table@[src@[k / 8] as int]@[k % 8]),
{
    let width = out.len();
    let groups = width / 8;
    let mut g = 0usize;
    while g < groups
        invariant g <= groups, groups == width / 8, width == out.len(), width <= 65536,
            (width as int + 7) / 8 <= src.len(),
            forall|k: int| 0 <= k < 8 * g ==>
                #[trigger] initialized(out@[k]) == Some(table@[src@[k / 8] as int]@[k % 8]),
        decreases groups - g,
    {
        let at = 8 * g;
        write_octet(out, at, &table[src[g] as usize]);
        assert forall|k: int| 0 <= k < 8 * (g as int + 1) implies
            #[trigger] initialized(out@[k]) == Some(table@[src@[k / 8] as int]@[k % 8]) by {
            if k >= at { assert(k / 8 == g && k % 8 == k - at); }
        }
        g += 1;
    }
    let mut x = 8 * groups;
    while x < width
        invariant 8 * groups <= x <= width, width == out.len(), width <= 65536,
            (width as int + 7) / 8 <= src.len(),
            forall|k: int| 0 <= k < x ==>
                #[trigger] initialized(out@[k]) == Some(table@[src@[k / 8] as int]@[k % 8]),
        decreases width - x,
    {
        out[x] = MaybeUninit::new(table[src[x / 8] as usize][x % 8]);
        x += 1;
    }
}

pub open spec fn gray(v: u8, invert: bool) -> u32 {
    0xff000000u32 | (((if invert { 255int - v } else { v as int }) * 65793) as u32)
}

pub fn gray8(src: &[u8], invert: bool, out: &mut [MaybeUninit<u32>])
    requires old(out).len() <= src.len(),
    ensures final(out).len() == old(out).len(),
        forall|k: int| 0 <= k < final(out).len() ==>
            #[trigger] initialized(final(out)@[k]) == Some(gray(src@[k], invert)),
{
    let mut i = 0usize;
    while i < out.len()
        invariant i <= out.len(), out.len() == old(out).len(), out.len() <= src.len(),
            forall|k: int| 0 <= k < i ==>
                #[trigger] initialized(out@[k]) == Some(gray(src@[k], invert)),
        decreases out.len() - i,
    {
        let v = if invert { 255u32 - src[i] as u32 } else { src[i] as u32 };
        out[i] = MaybeUninit::new(0xff000000u32 | (v * 65793));
        i += 1;
    }
}
}
