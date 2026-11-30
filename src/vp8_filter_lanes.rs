//! VP8 edge filtering across eight positions. Each tap occupies a row of eight
//! signed 16-bit lanes during arithmetic. The release x86 compiler lowers the
//! fixed-size masks, differences, shifts and clamps to packed SSE2 operations.
use super::*;
use crate::vp8_filter_kernel as kernel;
use crate::vp8_filter_write as write;
verus! {
#[inline(always)]
fn clip(v: i16, lo: i16, hi: i16) -> (c: i16)
    requires lo <= hi,
    ensures lo <= c <= hi, c == kernel::bounded(v as int, lo as int, hi as int),
{
    if v < lo { lo } else if v > hi { hi } else { v }
}
#[inline(always)]
fn abs(v: i16) -> (c: i16)
    requires -255 <= v <= 255,
    ensures c == kernel::absolute(v as int), 0 <= c <= 255,
{
    if v < 0 { -v } else { v }
}
// Arithmetic right shift matches the VP8 model's floor division.
#[inline(always)]
fn rounded(v:i16,b:u32)->(r:i16)
    requires -4000<=v<=4000,b==1 || b==3 || b==7,
    ensures r==kernel::divided(v as int,if b==1 {2int} else if b==3 {8int} else {128int}),
{
    let q=v>>b;
    assert(b==1 ==> (q as i32)*2 <= v as i32 && (v as i32)<(q as i32)*2+2) by(bit_vector)
        requires q==v>>b,b==1 || b==3 || b==7;
    assert(b==3 ==> (q as i32)*8 <= v as i32 && (v as i32)<(q as i32)*8+8) by(bit_vector)
        requires q==v>>b,b==1 || b==3 || b==7;
    assert(b==7 ==> (q as i32)*128 <= v as i32 && (v as i32)<(q as i32)*128+128) by(bit_vector)
        requires q==v>>b,b==1 || b==3 || b==7;
    q
}
#[inline(always)]
fn transpose(x:[[u8;8];8])->(v:[[u8;8];8])
    ensures forall|i:int,j:int|0<=i<8 && 0<=j<8 ==> #[trigger] v@[i]@[j]==x@[j]@[i],
{
    let mut v = [[0u8; 8]; 8];
    let mut i = 0usize;
    while i<8
        invariant i<=8,forall|a:int,c:int|0<=a<i && 0<=c<8 ==> #[trigger] v@[a]@[c]==x@[c]@[a],
        decreases 8-i,
    {
        let mut j=0usize;
        while j<8
            invariant j<=8,i<8,
                forall|a:int,c:int|0<=a<i && 0<=c<8 ==> #[trigger] v@[a]@[c]==x@[c]@[a],
                forall|c:int|0<=c<j ==> #[trigger] v@[i as int]@[c]==x@[c]@[i as int],
            decreases 8-j,
        {
            v[i][j] = x[j][i];
            j += 1;
        }
        i+=1;
    }
    v
}
pub(super) open spec fn samples(taps:[[u8;8];8],lane:int)->Seq<u8> { Seq::new(8,|k:int|taps@[k]@[lane]) }

#[inline(always)]
#[verifier::loop_isolation(false)]
fn rows(taps: [[u8; 8]; 8], simple: bool, edge: bool, limit: u8, inner: u8, threshold: u8)
    -> (rows: [[u8; 8]; 8])
    ensures forall|k:int,j:int|0<=k<8 && 0<=j<8 ==> #[trigger] rows@[k]@[j]==kernel::sample(samples(taps,j),simple,edge,limit,inner,threshold,k as usize),
{
    let mut out = taps;
    let mut lane = 0usize;
    while lane<8
        invariant lane<=8,
            forall|k:int,j:int|0<=k<8 && 0<=j<lane ==> #[trigger] out@[k]@[j]==kernel::sample(samples(taps,j),simple,edge,limit,inner,threshold,k as usize),
            out@[0]==taps@[0],out@[7]==taps@[7],
        decreases 8-lane,
    {
        let p3 = taps[0][lane] as i16;
        let p2 = taps[1][lane] as i16;
        let p1 = taps[2][lane] as i16;
        let p0 = taps[3][lane] as i16;
        let q0 = taps[4][lane] as i16;
        let q1 = taps[5][lane] as i16;
        let q2 = taps[6][lane] as i16;
        let q3 = taps[7][lane] as i16;

        // Use masks so different positions can choose different VP8 filter
        // widths in one vector. A disabled lane receives zero adjustment.
        let ok = 4 * abs(p0 - q0) + abs(p1 - q1) <= 2 * limit as i16 + 1;
        let smooth = (abs(p3 - p2) <= inner as i16) & (abs(p2 - p1) <= inner as i16)
                   & (abs(p1 - p0) <= inner as i16) & (abs(q3 - q2) <= inner as i16)
                   & (abs(q2 - q1) <= inner as i16) & (abs(q1 - q0) <= inner as i16);
        let apply = ok & (simple | smooth);
        let narrow = simple | (abs(p1 - p0) > threshold as i16) | (abs(q1 - q0) > threshold as i16);
        let strong = edge & !narrow;
        let center = 3 * (q0 - p0);
        let corrected = center + clip(p1 - q1, -128, 127);
        let near = if edge | narrow { corrected } else { center };
        let half1 = clip(rounded(near + 4, 3), -16, 15);
        let half2 = clip(rounded(near + 3, 3), -16, 15);
        let outer = clip(corrected, -128, 127);
        let wide1 = rounded(27 * outer + 63, 7);
        let wide2 = rounded(18 * outer + 63, 7);
        let wide3 = rounded(9 * outer + 63, 7);

        let p_adj = if !apply { 0 } else if strong { wide1 } else { half2 };
        let q_adj = if !apply { 0 } else if strong { wide1 } else { half1 };
        let mid = if !apply | narrow { 0 } else if edge { wide2 } else { rounded(half1 + 1, 1) };
        let far = if apply & strong { wide3 } else { 0 };
        out[1][lane] = clip(p2 + far, 0, 255) as u8;
        out[2][lane] = clip(p1 + mid, 0, 255) as u8;
        out[3][lane] = clip(p0 + p_adj, 0, 255) as u8;
        out[4][lane] = clip(q0 - q_adj, 0, 255) as u8;
        out[5][lane] = clip(q1 - mid, 0, 255) as u8;
        out[6][lane] = clip(q2 - far, 0, 255) as u8;
        assert(apply==(ok && (simple || smooth)));
        assert(narrow==(simple || kernel::absolute(p1 as int-p0 as int)>threshold as int || kernel::absolute(q1 as int-q0 as int)>threshold as int));
        assert forall|k:int|0<=k<8 implies out@[k]@[lane as int]==kernel::sample(samples(taps,lane as int),simple,edge,limit,inner,threshold,k as usize) by {
            if k==0 {} else if k==1 {} else if k==2 {} else if k==3 {} else if k==4 {} else if k==5 {} else if k==6 {} else {}
        }
        lane += 1;
    }
    out
}
/// Physical rows are contiguous for both orientations. Vertical edges advance
/// one lane per physical row, horizontal edges advance one tap per row.
pub(super) open spec fn prefix(p:Seq<u8>,base:usize,stride:usize,pitch:usize,simple:bool,edge:bool,limit:u8,inner:u8,threshold:u8,n:int)->Seq<u8> {
    let vertical=stride==1;let delta=if vertical{pitch}else{stride};
    Seq::new(p.len(),|j:int|{
        let row=(j-base)/(delta as int);let col=(j-base)%(delta as int);
        let lane=if vertical{row}else{col};let tap=if vertical{col}else{row};
        if j>=base && row<8 && col<8 && lane<n {
            kernel::sample(write::samples(p,(base+lane*pitch) as usize,stride),simple,edge,limit,inner,threshold,tap as usize)
        }else{p[j]}
    })
}
pub(super) open spec fn shape(len:int,base:usize,stride:usize,pitch:usize)->bool {
    &&& (stride==1 && 8<=pitch<=16384) || (pitch==1 && 8<=stride<=16384)
    &&& base+7*stride+7*pitch<len<=268435456
}
proof fn coordinates(base:usize,stride:usize,pitch:usize,lane:int,tap:int)
    requires (stride==1 && pitch>=8) || (pitch==1 && stride>=8),0<=lane<8,0<=tap<8,
    ensures ({
        let delta=if stride==1{pitch}else{stride};let off=lane*pitch+tap*stride;
        off/(delta as int)==if stride==1{lane}else{tap} && off%(delta as int)==if stride==1{tap}else{lane}
    }),
{
    let delta=if stride==1{pitch}else{stride};
    if stride==1 {vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(lane*pitch+tap,delta as int,lane,tap);}
    else {vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(tap*stride+lane,delta as int,tap,lane);}
}

/// Adding one SIMD lane to the result has exactly the scalar scatter effect.
pub(super) proof fn advance(p:Seq<u8>,base:usize,stride:usize,pitch:usize,simple:bool,edge:bool,limit:u8,inner:u8,threshold:u8,n:int)
    requires shape(p.len() as int,base,stride,pitch),0<=n<8,
    ensures write::filtered(prefix(p,base,stride,pitch,simple,edge,limit,inner,threshold,n),(base+n*pitch) as usize,stride,simple,edge,limit,inner,threshold)
        ==prefix(p,base,stride,pitch,simple,edge,limit,inner,threshold,n+1),
{
    let at=(base+n*pitch) as usize;
    let before=prefix(p,base,stride,pitch,simple,edge,limit,inner,threshold,n);
    let after=prefix(p,base,stride,pitch,simple,edge,limit,inner,threshold,n+1);
    assert(n*pitch<=7*pitch) by(nonlinear_arith) requires 0<=n<8,pitch>=0;
    assert(at==base+n*pitch);
    assert forall|t:int|0<=t<8 implies write::samples(before,at,stride)[t]==#[trigger] write::samples(p,at,stride)[t] by {
        assert(t*stride<=7*stride) by(nonlinear_arith) requires 0<=t<8,stride>0;
        assert(0<=at+t*stride<p.len());
        coordinates(base,stride,pitch,n,t);
        assert(at+t*stride-base==n*pitch+t*stride);
        assert(before[at+t*stride]==p[at+t*stride]);
    }
    assert(write::samples(before,at,stride) =~= write::samples(p,at,stride));
    let result=write::filtered(before,at,stride,simple,edge,limit,inner,threshold);
    reveal(write::scatter);
    let delta=if stride==1{pitch}else{stride};
    assert forall|j:int|0<=j<p.len() implies result[j]==#[trigger] after[j] by {
        let row=(j-base)/(delta as int);let col=(j-base)%(delta as int);
        let lane=if stride==1{row}else{col};let tap=if stride==1{col}else{row};
        if j>=at && (j-at)%(stride as int)==0 && (j-at)/(stride as int)<8 {
            let t=(j-at)/(stride as int);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(j-at,stride as int);
            assert(j==base+n*pitch+t*stride);
            coordinates(base,stride,pitch,n,t);
            assert(lane==n && tap==t);
        }else if j>=base && row<8 && col<8 && lane==n {
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(j-base,delta as int);
            assert(j==at+tap*stride) by(nonlinear_arith)
                requires j-base==delta*row+col,at==base+n*pitch,
                    (stride==1 && delta==pitch && n==row && tap==col) || (pitch==1 && delta==stride && n==col && tap==row);

            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(j-at,stride as int,tap,0);
            assert(false);
        }
    }
    assert(result =~= after);
}

spec fn overlay(p:Seq<u8>,base:usize,delta:usize,rows:[[u8;8];8],count:int)->Seq<u8> {
    Seq::new(p.len(),|j:int| {
        let r=(j-base)/(delta as int);let c=(j-base)%(delta as int);
        if j>=base && r<count && c<8{rows@[r]@[c]}else{p[j]}
    })
}

#[inline(always)]
#[verifier::loop_isolation(false)]
fn load(p:&[u8],base:usize,delta:usize)->(rows:[[u8;8];8])
    requires 8<=delta<=16384,base+7*delta+7<p.len()<=268435456,
    ensures forall|r:int,c:int|0<=r<8 && 0<=c<8 ==> #[trigger] rows@[r]@[c]==p@[base+r*delta+c],
{
    let mut rows=[[0u8;8];8];let mut r=0usize;
    while r<8
        invariant r<=8,forall|j:int,c:int|0<=j<r && 0<=c<8 ==> #[trigger] rows@[j]@[c]==p@[base+j*delta+c],
        decreases 8-r,
    {
        assert(r*delta<=7*delta) by(nonlinear_arith) requires r<8,delta>=8;
        let at=base+r*delta;
        let (_,rest)=p.split_at(at);let (line,_)=rest.split_at(8);
        rows[r].copy_from_slice(line);
        r+=1;
    }
    rows
}

#[inline(always)]
#[verifier::loop_isolation(false)]
fn store(p:&mut[u8],base:usize,delta:usize,rows:&[[u8;8];8],first:usize,end:usize)
    requires 8<=delta<=16384,base+7*delta+7<old(p).len()<=268435456,first<=end<=8,
        forall|r:int,c:int|0<=r<8 && 0<=c<8 && (r<first || r>=end) ==> #[trigger] rows@[r]@[c]==old(p)@[base+r*delta+c],
    ensures final(p).len()==old(p).len(),final(p)@==overlay(old(p)@,base,delta,*rows,8),
{
    let ghost initial=p@;
    let mut r=first;
    assert forall|j:int|0<=j<p.len() implies #[trigger] overlay(initial,base,delta,*rows,r as int)[j]==initial[j] by {
        if j>=base && (j-base)/(delta as int)<first && (j-base)%(delta as int)<8 {
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(j-base,delta as int);
        }
    }
    assert(p@ =~= overlay(initial,base,delta,*rows,r as int));
    while r<end
        invariant first<=r<=end<=8,p.len()==old(p).len(),p@==overlay(initial,base,delta,*rows,r as int),initial==old(p)@,
        decreases end-r,
    {
        assert(r*delta<=7*delta) by(nonlinear_arith) requires r<8,delta>=8;
        let at=base+r*delta;let ghost prior=p@;
        {
            let (_,tail)=p.split_at_mut(at);let (dest,_)=tail.split_at_mut(8);
            dest.copy_from_slice(&rows[r]);
        }
        assert forall|j:int|0<=j<p.len() implies p@[j]==#[trigger] overlay(initial,base,delta,*rows,r+1)[j] by {
            if at<=j<at+8 {
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(j-base,delta as int,r as int,j-at);
            }else if j>=base && (j-base)/(delta as int)==r && (j-base)%(delta as int)<8 {
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod(j-base,delta as int);
                assert(j==at+(j-base)%(delta as int)) by(nonlinear_arith)
                    requires j-base==delta*((j-base)/(delta as int))+(j-base)%(delta as int),
                        (j-base)/(delta as int)==r,at==base+r*delta;
                assert(false);
            }
        }
        assert(p@ =~= overlay(initial,base,delta,*rows,r+1));r+=1;
    }
    assert forall|j:int|0<=j<p.len() implies p@[j]==#[trigger] overlay(initial,base,delta,*rows,8)[j] by {
        if j>=base && end<=(j-base)/(delta as int)<8 && (j-base)%(delta as int)<8 {
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(j-base,delta as int);
        }
    }
    assert(p@ =~= overlay(initial,base,delta,*rows,8));
}

#[inline(always)]
pub(super) fn run(p:&mut[u8],base:usize,stride:usize,pitch:usize,simple:bool,edge:bool,limit:u8,inner:u8,threshold:u8)
    requires shape(old(p).len() as int,base,stride,pitch),
    ensures final(p).len()==old(p).len(),final(p)@==prefix(old(p)@,base,stride,pitch,simple,edge,limit,inner,threshold,8),
{
    let vertical=stride==1;let delta=if vertical{pitch}else{stride};
    let orig=load(p,base,delta);
    let taps=if vertical {transpose(orig)}else{orig};
    assert forall|j:int|0<=j<8 implies samples(taps,j)==#[trigger] write::samples(p@,(base+j*pitch) as usize,stride) by {
        assert(j*pitch<=7*pitch) by(nonlinear_arith) requires 0<=j<8,pitch>0;
        assert forall|k:int|0<=k<8 implies samples(taps,j)[k]==#[trigger] write::samples(p@,(base+j*pitch) as usize,stride)[k] by {}
        assert(samples(taps,j) =~= write::samples(p@,(base+j*pitch) as usize,stride));
    }
    let filtered=rows(taps,simple,edge,limit,inner,threshold);
    let out=if vertical {transpose(filtered)}else{filtered};
    let first=if vertical{0usize}else{1};let end=if vertical{8usize}else{7};
    assert forall|r:int,c:int|0<=r<8 && 0<=c<8 && (r<first || r>=end) implies #[trigger] out@[r]@[c]==p@[base+r*delta+c] by {
        assert(filtered@[r]@[c]==kernel::sample(samples(taps,c),simple,edge,limit,inner,threshold,r as usize));
    }
    let ghost initial=p@;store(p,base,delta,&out,first,end);
    let ghost target=prefix(initial,base,stride,pitch,simple,edge,limit,inner,threshold,8);
    assert forall|j:int|0<=j<p.len() implies p@[j]==#[trigger] target[j] by {
        let r=(j-base)/(delta as int);let c=(j-base)%(delta as int);
        if j>=base && r<8 && c<8 {
            let lane=if vertical{r}else{c};let tap=if vertical{c}else{r};
            assert(samples(taps,lane)==write::samples(initial,(base+lane*pitch) as usize,stride));
            assert(filtered@[tap]@[lane]==kernel::sample(samples(taps,lane),simple,edge,limit,inner,threshold,tap as usize));
        }
    }
    assert(p@ =~= target);
}
}
