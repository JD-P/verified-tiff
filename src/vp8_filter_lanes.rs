//! VP8 edge filtering across eight positions. Each tap occupies a row of eight
//! signed 16-bit lanes during arithmetic. The release x86 compiler lowers the
//! fixed-size masks, differences, shifts and clamps to packed SSE2 operations.
use super::*;
use crate::vp8_filter_kernel as kernel;
use crate::vp8_filter_write as write;
verus! {
// Arithmetic right shift matches the VP8 model's floor division.
#[inline(always)]
pub(super) fn rounded(v:i16,b:u32)->(r:i16)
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
    if verified_tiff_simd::available(){return verified_tiff_simd::transpose8(x);}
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
fn flat(taps:&[[u8;8];8]) -> (yes:bool)
    ensures yes ==> (taps@[2]@==taps@[5]@ && taps@[3]@==taps@[4]@),
        yes ==> forall|j:int|0<=j<8 ==> #[trigger] taps@[3]@[j]==taps@[4]@[j] && taps@[2]@[j]==taps@[5]@[j],
{
    taps[2]==taps[5] && taps[3]==taps[4]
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

spec fn overlay<const N:usize>(p:Seq<u8>,base:usize,delta:usize,rows:[[u8;N];8],count:int)->Seq<u8> {
    Seq::new(p.len(),|j:int| {
        let r=(j-base)/(delta as int);let c=(j-base)%(delta as int);
        if j>=base && r<count && c<N{rows@[r]@[c]}else{p[j]}
    })
}

#[inline(always)]
#[verifier::loop_isolation(false)]
fn load<const N:usize>(p:&[u8],base:usize,delta:usize)->(rows:[[u8;N];8])
    requires N==8 || N==16,N<=delta<=16384,base+7*delta+N<=p.len()<=268435456,
    ensures forall|r:int,c:int|0<=r<8 && 0<=c<N ==> #[trigger] rows@[r]@[c]==p@[base+r*delta+c],
{
    let delta=if delta>16384{16384}else{delta};
    let (_,tail)=p.split_at(base);let (region,_)=tail.split_at(7*delta+N);
    let mut rows=[[0u8;N];8];let mut r=0usize;
    while r<8
        invariant r<=8,forall|j:int,c:int|0<=j<r && 0<=c<N ==> #[trigger] rows@[j]@[c]==p@[base+j*delta+c],
        decreases 8-r,
    {
        assert(r*delta<=7*delta) by(nonlinear_arith) requires r<8,delta>=8;
        let at=base+r*delta;
        let (_,rest)=region.split_at(r*delta);let (line,_)=rest.split_at(N);
        rows[r].copy_from_slice(line);
        r+=1;
    }
    rows
}

#[inline(always)]
#[verifier::loop_isolation(false)]
#[verifier::spinoff_prover]
fn store<const N:usize>(p:&mut[u8],base:usize,delta:usize,rows:&[[u8;N];8],first:usize,end:usize)
    requires N==8 || N==16,N<=delta<=16384,base+7*delta+N<=old(p).len()<=268435456,first<=end<=8,
        forall|r:int,c:int|0<=r<8 && 0<=c<N && (r<first || r>=end) ==> #[trigger] rows@[r]@[c]==old(p)@[base+r*delta+c],
    ensures final(p).len()==old(p).len(),final(p)@==overlay(old(p)@,base,delta,*rows,8),
{
    let delta=if delta>16384{16384}else{delta};
    let ghost initial=p@;
    let mut r=first;
    assert forall|j:int|0<=j<p.len() implies #[trigger] overlay(initial,base,delta,*rows,r as int)[j]==initial[j] by {
        if j>=base && (j-base)/(delta as int)<first && (j-base)%(delta as int)<N {
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(j-base,delta as int);
            let rr=(j-base)/(delta as int);let cc=(j-base)%(delta as int);
            assert(0<=rr<8 && 0<=cc<N);
            assert(j==base+rr*delta+cc) by(nonlinear_arith)
                requires j-base==delta*rr+cc;
            assert(rows@[rr]@[cc]==initial[base+rr*delta+cc]);
            let row=(j-base)/(delta as int);let col=(j-base)%(delta as int);
            assert(rows@[row]@[col]==initial[base+row*delta+col]);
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
            let (_,tail)=p.split_at_mut(base);let (region,_)=tail.split_at_mut(7*delta+N);
            let (_,tail)=region.split_at_mut(r*delta);let (dest,_)=tail.split_at_mut(N);
            dest.copy_from_slice(&rows[r]);
        }
        assert forall|j:int|0<=j<p.len() implies p@[j]==#[trigger] overlay(initial,base,delta,*rows,r+1)[j] by {
            if at<=j<at+N {
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(j-base,delta as int,r as int,j-at);
            }else if j>=base && (j-base)/(delta as int)==r && (j-base)%(delta as int)<N {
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
        if j>=base && end<=(j-base)/(delta as int)<8 && (j-base)%(delta as int)<N {
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(j-base,delta as int);
            let rr=(j-base)/(delta as int);let cc=(j-base)%(delta as int);
            assert(0<=rr<8 && 0<=cc<N);
            assert(j==base+rr*delta+cc) by(nonlinear_arith) requires j-base==delta*rr+cc;
            assert(rows@[rr]@[cc]==initial[base+rr*delta+cc]);
        }
    }
    assert(p@ =~= overlay(initial,base,delta,*rows,8));
}

#[inline(always)]
pub(super) fn run(p:&mut[u8],base:usize,stride:usize,pitch:usize,simple:bool,edge:bool,limit:u8,inner:u8,threshold:u8)
    requires shape(old(p).len() as int,base,stride,pitch),limit<255,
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
    if flat(&taps) {proof {flat_prefix(p@,base,stride,pitch,taps,simple,edge,limit,inner,threshold);}return;}
    let filtered=if simple {crate::vp8_filter_bytes::rows(taps,true,edge,limit,inner,threshold)}
        else if edge {crate::vp8_filter_bytes::rows(taps,false,true,limit,inner,threshold)}
        else {crate::vp8_filter_bytes::rows(taps,false,false,limit,inner,threshold)};
    paint(p,base,stride,pitch,taps,filtered,simple,edge,limit,inner,threshold);
}
#[inline(always)]
fn paint(p:&mut[u8],base:usize,stride:usize,pitch:usize,taps:[[u8;8];8],filtered:[[u8;8];8],simple:bool,edge:bool,limit:u8,inner:u8,threshold:u8)
    requires shape(old(p).len() as int,base,stride,pitch),
        forall|j:int|0<=j<8 ==> #[trigger] samples(taps,j)==write::samples(old(p)@,(base+j*pitch) as usize,stride),
        forall|k:int,j:int|0<=k<8 && 0<=j<8 ==> #[trigger] filtered@[k]@[j]==kernel::sample(samples(taps,j),simple,edge,limit,inner,threshold,k as usize),
    ensures final(p).len()==old(p).len(),final(p)@==prefix(old(p)@,base,stride,pitch,simple,edge,limit,inner,threshold,8),
{
    let vertical=stride==1;let delta=if vertical{pitch}else{stride};
    let out=if vertical {transpose(filtered)}else{filtered};
    let first=if vertical{0usize}else if simple{3}else if edge{1}else{2};
    let end=if vertical{8usize}else if simple{5}else if edge{7}else{6};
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
proof fn flat_prefix(p:Seq<u8>,base:usize,stride:usize,pitch:usize,taps:[[u8;8];8],simple:bool,edge:bool,limit:u8,inner:u8,threshold:u8)
    requires shape(p.len() as int,base,stride,pitch),
        forall|j:int|0<=j<8 ==> #[trigger] samples(taps,j)==write::samples(p,(base+j*pitch) as usize,stride),
        forall|j:int|0<=j<8 ==> #[trigger] taps@[3]@[j]==taps@[4]@[j] && taps@[2]@[j]==taps@[5]@[j],
    ensures prefix(p,base,stride,pitch,simple,edge,limit,inner,threshold,8)==p,
{
    let delta=if stride==1{pitch}else{stride};let vertical=stride==1;
        assert forall|j:int|0<=j<p.len() implies #[trigger] prefix(p,base,stride,pitch,simple,edge,limit,inner,threshold,8)[j]==p[j] by {
            let r=(j-base)/(delta as int);let c=(j-base)%(delta as int);
            if j>=base && r<8 && c<8 {
                let lane=if vertical{r}else{c};let tap=if vertical{c}else{r};
                assert(0<=lane<8 && 0<=tap<8);
                assert(samples(taps,lane)==write::samples(p,(base+lane*pitch) as usize,stride));
                assert(kernel::sample(samples(taps,lane),simple,edge,limit,inner,threshold,tap as usize)==taps@[tap]@[lane]);
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod(j-base,delta as int);
                assert(p[j]==taps@[tap]@[lane]);
            }
        }
        assert(prefix(p,base,stride,pitch,simple,edge,limit,inner,threshold,8) =~= p);

}
pub(super) open spec fn shape16(len:int,base:usize,stride:usize,pitch:usize) -> bool {
    ((stride==1 && 16<=pitch<=16384) || (pitch==1 && 16<=stride<=16384)) && base+7*stride+15*pitch<len<=268435456
}
#[verifier::spinoff_prover]
proof fn disjoint_prefix(p:Seq<u8>,base:usize,stride:usize,pitch:usize,simple:bool,edge:bool,limit:u8,inner:u8,threshold:u8)
    requires shape16(p.len() as int,base,stride,pitch),
    ensures forall|j:int|0<=j<8 ==> #[trigger] write::samples(prefix(p,base,stride,pitch,simple,edge,limit,inner,threshold,8),(base+8*pitch+j*pitch) as usize,stride)==write::samples(p,(base+8*pitch+j*pitch) as usize,stride),
{
    let after=prefix(p,base,stride,pitch,simple,edge,limit,inner,threshold,8);
    assert forall|j:int|0<=j<8 implies #[trigger] write::samples(after,(base+8*pitch+j*pitch) as usize,stride)==write::samples(p,(base+8*pitch+j*pitch) as usize,stride) by {
        assert(0<=base+8*pitch+j*pitch<268435456) by(nonlinear_arith)
            requires base+7*stride+15*pitch<p.len()<=268435456,0<=j<8,pitch>=1,stride>=1;
        let at=(base+8*pitch+j*pitch) as usize;
        assert(at==base+8*pitch+j*pitch);
        assert forall|k:int|0<=k<8 implies #[trigger] after[at+k*stride]==p[at+k*stride] by {
            assert(0<=at+k*stride<p.len()) by(nonlinear_arith)
                requires at==base+8*pitch+j*pitch,base+7*stride+15*pitch<p.len(),
                    0<=j<8,0<=k<8,stride>=1,pitch>=1;
            assert(at+k*stride-base==(8+j)*pitch+k*stride) by(nonlinear_arith) requires at==base+8*pitch+j*pitch;
            if stride==1 {
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(at+k*stride-base,pitch as int,8+j,k);
            }else{
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(at+k*stride-base,stride as int,k,8+j);
            }
        }
        assert(write::samples(after,at,stride) =~= write::samples(p,at,stride));
    }
}
#[inline(always)]
fn join(a:[[u8;8];8],b:[[u8;8];8]) -> (r:[[u8;16];8])
    ensures forall|k:int,j:int|0<=k<8 && 0<=j<16 ==> #[trigger] r@[k]@[j]==if j<8{a@[k]@[j]}else{b@[k]@[j-8]},
{
    let mut out=[[0u8;16];8];let mut k=0usize;
    while k<8
        invariant k<=8,forall|i:int,j:int|0<=i<k && 0<=j<16 ==> #[trigger] out@[i]@[j]==if j<8{a@[i]@[j]}else{b@[i]@[j-8]},
        decreases 8-k,
    {
        let (lo,hi)=out[k].split_at_mut(8);lo.copy_from_slice(&a[k]);hi.copy_from_slice(&b[k]);k+=1;
    }
    out
}
#[inline(always)]
fn split(a:[[u8;16];8]) -> (r:([[u8;8];8],[[u8;8];8]))
    ensures forall|k:int,j:int|0<=k<8 && 0<=j<8 ==> #[trigger] r.0@[k]@[j]==a@[k]@[j],
        forall|k:int,j:int|0<=k<8 && 0<=j<8 ==> #[trigger] r.1@[k]@[j]==a@[k]@[j+8],
{
    let mut lo=[[0u8;8];8];let mut hi=lo;let mut k=0usize;
    while k<8
        invariant k<=8,
            forall|i:int,j:int|0<=i<k && 0<=j<8 ==> #[trigger] lo@[i]@[j]==a@[i]@[j],
            forall|i:int,j:int|0<=i<k && 0<=j<8 ==> #[trigger] hi@[i]@[j]==a@[i]@[j+8],
        decreases 8-k,
    {
        let (first,second)=a[k].split_at(8);lo[k].copy_from_slice(first);hi[k].copy_from_slice(second);k+=1;
    }
    (lo,hi)
}
// A horizontal edge already has sixteen adjacent bytes per physical row.
// Keep that rectangle intact rather than splitting and joining two squares.
#[verifier::spinoff_prover]
proof fn horizontal_result(p:Seq<u8>,base:usize,delta:usize,taps:[[u8;16];8],filtered:[[u8;16];8],simple:bool,edge:bool,limit:u8,inner:u8,threshold:u8)
    requires 16<=delta<=16384,base+7*delta+16<=p.len()<=268435456,
        forall|k:int,j:int|0<=k<8 && 0<=j<16 ==> #[trigger] taps@[k]@[j]==p[base+k*delta+j],
        forall|k:int,j:int|0<=k<8 && 0<=j<16 ==> #[trigger] filtered@[k]@[j]==kernel::sample(crate::vp8_filter_bytes::samples(taps,j),simple,edge,limit,inner,threshold,k as usize),
    ensures overlay(p,base,delta,filtered,8)==prefix(prefix(p,base,delta,1,simple,edge,limit,inner,threshold,8),(base+8) as usize,delta,1,simple,edge,limit,inner,threshold,8),
{
    let a=prefix(p,base,delta,1,simple,edge,limit,inner,threshold,8);
    let b=prefix(a,(base+8) as usize,delta,1,simple,edge,limit,inner,threshold,8);
    assert(shape16(p.len() as int,base,delta,1));
    disjoint_prefix(p,base,delta,1,simple,edge,limit,inner,threshold);
    assert forall|j:int|0<=j<16 implies crate::vp8_filter_bytes::samples(taps,j)==#[trigger] write::samples(p,(base+j) as usize,delta) by {
        assert(base+j+7*delta<p.len()) by(nonlinear_arith) requires base+7*delta+16<=p.len(),0<=j<16;
        assert forall|k:int|0<=k<8 implies crate::vp8_filter_bytes::samples(taps,j)[k]==#[trigger] write::samples(p,(base+j) as usize,delta)[k] by {};
        assert(crate::vp8_filter_bytes::samples(taps,j) =~= write::samples(p,(base+j) as usize,delta));
    }
    assert forall|j:int|0<=j<p.len() implies #[trigger] overlay(p,base,delta,filtered,8)[j]==b[j] by {
        if j>=base {
            let row=(j-base)/(delta as int);let col=(j-base)%(delta as int);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(j-base,delta as int);
            if col>=8 {
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(j-base-8,delta as int,row,col-8);
            }else if row>0 {
                assert(j-base-8==(row-1)*delta+(delta+col-8)) by(nonlinear_arith)
                    requires j-base==delta*row+col;
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(j-base-8,delta as int,row-1,delta+col-8);
            }
            if row<8 && col<16 {
                if col<8 {
                    assert(a[j]==kernel::sample(write::samples(p,(base+col) as usize,delta),simple,edge,limit,inner,threshold,row as usize));
                }else{
                    assert forall|k:int|0<=k<8 implies #[trigger] a[base+col+k*delta]==p[base+col+k*delta] by {
                        assert(0<=base+col+k*delta<p.len()) by(nonlinear_arith)
                            requires base+7*delta+16<=p.len(),0<=k<8,8<=col<16,delta>=16;
                        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(k*delta+col,delta as int,k,col);
                    }
                    assert(write::samples(a,(base+col) as usize,delta) =~= write::samples(p,(base+col) as usize,delta));
                    assert(write::samples(a,(base+col) as usize,delta)==write::samples(p,(base+col) as usize,delta));
                }
            }
        }
    }
    assert(overlay(p,base,delta,filtered,8) =~= b);
}
#[inline(always)]
#[verifier::spinoff_prover]
fn horizontal16(p:&mut[u8],base:usize,delta:usize,simple:bool,edge:bool,limit:u8,inner:u8,threshold:u8)
    requires 16<=delta<=16384,base+7*delta+16<=old(p).len()<=268435456,limit<255,
    ensures final(p).len()==old(p).len(),final(p)@==prefix(prefix(old(p)@,base,delta,1,simple,edge,limit,inner,threshold,8),(base+8) as usize,delta,1,simple,edge,limit,inner,threshold,8),
{
    let ghost initial=p@;let taps=load::<16>(p,base,delta);
    if taps[2]==taps[5] && taps[3]==taps[4] {
        assert forall|k:int,j:int|0<=k<8 && 0<=j<16 implies #[trigger] taps@[k]@[j]==kernel::sample(crate::vp8_filter_bytes::samples(taps,j),simple,edge,limit,inner,threshold,k as usize) by {};
        proof {horizontal_result(initial,base,delta,taps,taps,simple,edge,limit,inner,threshold);}
        assert forall|j:int|0<=j<initial.len() implies #[trigger] overlay(initial,base,delta,taps,8)[j]==initial[j] by {
            if j>=base && (j-base)/(delta as int)<8 && (j-base)%(delta as int)<16 {
                let r=(j-base)/(delta as int);let c=(j-base)%(delta as int);
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod(j-base,delta as int);
                assert(j==base+r*delta+c) by(nonlinear_arith) requires j-base==delta*r+c;
                assert(taps@[r]@[c]==initial[base+r*delta+c]);
            }
        }
        assert(overlay(initial,base,delta,taps,8) =~= initial);return;
    }
    let filtered=if simple{crate::vp8_filter_bytes::rows(taps,true,edge,limit,inner,threshold)}
        else if edge{crate::vp8_filter_bytes::rows(taps,false,true,limit,inner,threshold)}
        else{crate::vp8_filter_bytes::rows(taps,false,false,limit,inner,threshold)};
    let first=if simple{3usize}else if edge{1}else{2};
    let end=if simple{5usize}else if edge{7}else{6};
    assert forall|r:int,c:int|0<=r<8 && 0<=c<16 && (r<first || r>=end) implies #[trigger] filtered@[r]@[c]==p@[base+r*delta+c] by {};
    store(p,base,delta,&filtered,first,end);
    proof {horizontal_result(initial,base,delta,taps,filtered,simple,edge,limit,inner,threshold);}
}
#[inline(always)]
#[verifier::spinoff_prover]
pub(super) fn run16(p:&mut[u8],base:usize,stride:usize,pitch:usize,simple:bool,edge:bool,limit:u8,inner:u8,threshold:u8)
    requires shape16(old(p).len() as int,base,stride,pitch),limit<255,
    ensures final(p).len()==old(p).len(),final(p)@==prefix(prefix(old(p)@,base,stride,pitch,simple,edge,limit,inner,threshold,8),(base+8*pitch) as usize,stride,pitch,simple,edge,limit,inner,threshold,8),
{
    if pitch==1 {horizontal16(p,base,stride,simple,edge,limit,inner,threshold);return;}
    let vertical=stride==1;let delta=if vertical{pitch}else{stride};let next=base+8*pitch;
    assert(shape(p.len() as int,base,stride,pitch) && shape(p.len() as int,next,stride,pitch));
    assert(base+7*delta+7<p.len() && next+7*delta+7<p.len()) by(nonlinear_arith)
        requires next==base+8*pitch,base+7*stride+15*pitch<p.len(),
            (stride==1 && delta==pitch && pitch>=16) || (pitch==1 && delta==stride && stride>=16);
    let a=load(p,base,delta);let b=load(p,next,delta);
    let ta=if vertical{transpose(a)}else{a};let tb=if vertical{transpose(b)}else{b};
    assert forall|j:int|0<=j<8 implies #[trigger] samples(ta,j)==write::samples(p@,(base+j*pitch) as usize,stride) by {
        assert(j*pitch<=7*pitch) by(nonlinear_arith) requires 0<=j<8,pitch>0;
        assert(0<=base+j*pitch<268435456);
        assert forall|k:int|0<=k<8 implies #[trigger] samples(ta,j)[k]==write::samples(p@,(base+j*pitch) as usize,stride)[k] by {}
        assert(samples(ta,j) =~= write::samples(p@,(base+j*pitch) as usize,stride));
    }
    assert forall|j:int|0<=j<8 implies #[trigger] samples(tb,j)==write::samples(p@,(next+j*pitch) as usize,stride) by {
        assert(j*pitch<=7*pitch) by(nonlinear_arith) requires 0<=j<8,pitch>0;
        assert(0<=next+j*pitch<268435456);
        assert forall|k:int|0<=k<8 implies #[trigger] samples(tb,j)[k]==write::samples(p@,(next+j*pitch) as usize,stride)[k] by {}
        assert(samples(tb,j) =~= write::samples(p@,(next+j*pitch) as usize,stride));
    }
    let flat_a=flat(&ta);let flat_b=flat(&tb);
    if flat_a && flat_b {
        assert forall|j:int|0<=j<8 implies #[trigger] ta@[3]@[j]==ta@[4]@[j] && ta@[2]@[j]==ta@[5]@[j] by {};
        assert forall|j:int|0<=j<8 implies #[trigger] tb@[3]@[j]==tb@[4]@[j] && tb@[2]@[j]==tb@[5]@[j] by {};
        proof {flat_prefix(p@,base,stride,pitch,ta,simple,edge,limit,inner,threshold);flat_prefix(p@,next,stride,pitch,tb,simple,edge,limit,inner,threshold);}
        return;
    }
    let taps=join(ta,tb);
    assert forall|j:int|0<=j<8 implies crate::vp8_filter_bytes::samples(taps,j)==#[trigger] samples(ta,j) && crate::vp8_filter_bytes::samples(taps,j+8)==samples(tb,j) by {
        assert(crate::vp8_filter_bytes::samples(taps,j) =~= samples(ta,j));
        assert(crate::vp8_filter_bytes::samples(taps,j+8) =~= samples(tb,j));
    }
    let filtered=if simple{crate::vp8_filter_bytes::rows(taps,true,edge,limit,inner,threshold)}
        else if edge{crate::vp8_filter_bytes::rows(taps,false,true,limit,inner,threshold)}
        else{crate::vp8_filter_bytes::rows(taps,false,false,limit,inner,threshold)};
    let (lo,hi)=split(filtered);let ghost initial=p@;
    assert forall|k:int,j:int|0<=k<8 && 0<=j<8 implies #[trigger] lo@[k]@[j]==kernel::sample(samples(ta,j),simple,edge,limit,inner,threshold,k as usize) by {};
    assert forall|k:int,j:int|0<=k<8 && 0<=j<8 implies #[trigger] hi@[k]@[j]==kernel::sample(samples(tb,j),simple,edge,limit,inner,threshold,k as usize) by {
        assert(filtered@[k]@[j+8]==kernel::sample(crate::vp8_filter_bytes::samples(taps,j+8),simple,edge,limit,inner,threshold,k as usize));
    }
    paint(p,base,stride,pitch,ta,lo,simple,edge,limit,inner,threshold);
    proof {disjoint_prefix(initial,base,stride,pitch,simple,edge,limit,inner,threshold);}
    assert forall|j:int|0<=j<8 implies #[trigger] samples(tb,j)==write::samples(p@,(next+j*pitch) as usize,stride) by {
        assert(samples(tb,j)==write::samples(initial,(base+8*pitch+j*pitch) as usize,stride));
    }
    paint(p,next,stride,pitch,tb,hi,simple,edge,limit,inner,threshold);
}

/// U and V share geometry and thresholds, but occupy separate buffers.
/// Their eight independent positions fill the two halves of one SIMD vector.
#[inline(always)]
#[verifier::spinoff_prover]
pub(super) fn run_pair(up:&mut[u8],vp:&mut[u8],base:usize,stride:usize,pitch:usize,simple:bool,edge:bool,limit:u8,inner:u8,threshold:u8)
    requires shape(old(up).len() as int,base,stride,pitch),shape(old(vp).len() as int,base,stride,pitch),limit<255,
    ensures final(up).len()==old(up).len(),final(vp).len()==old(vp).len(),
        final(up)@==prefix(old(up)@,base,stride,pitch,simple,edge,limit,inner,threshold,8),
        final(vp)@==prefix(old(vp)@,base,stride,pitch,simple,edge,limit,inner,threshold,8),
{
    let vertical=stride==1;let delta=if vertical{pitch}else{stride};
    let a=load(up,base,delta);let b=load(vp,base,delta);
    let ta=if vertical{transpose(a)}else{a};let tb=if vertical{transpose(b)}else{b};
    assert forall|j:int|0<=j<8 implies #[trigger] samples(ta,j)==write::samples(up@,(base+j*pitch) as usize,stride) by {
        assert(j*pitch<=7*pitch) by(nonlinear_arith) requires 0<=j<8,pitch>0;
        assert forall|k:int|0<=k<8 implies #[trigger] samples(ta,j)[k]==write::samples(up@,(base+j*pitch) as usize,stride)[k] by {};
        assert(samples(ta,j) =~= write::samples(up@,(base+j*pitch) as usize,stride));
    }
    assert forall|j:int|0<=j<8 implies #[trigger] samples(tb,j)==write::samples(vp@,(base+j*pitch) as usize,stride) by {
        assert(j*pitch<=7*pitch) by(nonlinear_arith) requires 0<=j<8,pitch>0;
        assert forall|k:int|0<=k<8 implies #[trigger] samples(tb,j)[k]==write::samples(vp@,(base+j*pitch) as usize,stride)[k] by {};
        assert(samples(tb,j) =~= write::samples(vp@,(base+j*pitch) as usize,stride));
    }
    if flat(&ta) && flat(&tb) {
        proof {flat_prefix(up@,base,stride,pitch,ta,simple,edge,limit,inner,threshold);flat_prefix(vp@,base,stride,pitch,tb,simple,edge,limit,inner,threshold);}
        return;
    }
    let taps=join(ta,tb);
    assert forall|j:int|0<=j<8 implies crate::vp8_filter_bytes::samples(taps,j)==#[trigger] samples(ta,j) && crate::vp8_filter_bytes::samples(taps,j+8)==samples(tb,j) by {
        assert(crate::vp8_filter_bytes::samples(taps,j) =~= samples(ta,j));assert(crate::vp8_filter_bytes::samples(taps,j+8) =~= samples(tb,j));
    }
    let filtered=if simple{crate::vp8_filter_bytes::rows(taps,true,edge,limit,inner,threshold)}
        else if edge{crate::vp8_filter_bytes::rows(taps,false,true,limit,inner,threshold)}
        else{crate::vp8_filter_bytes::rows(taps,false,false,limit,inner,threshold)};
    let (lo,hi)=split(filtered);
    assert forall|k:int,j:int|0<=k<8 && 0<=j<8 implies #[trigger] lo@[k]@[j]==kernel::sample(samples(ta,j),simple,edge,limit,inner,threshold,k as usize) by {};
    assert forall|k:int,j:int|0<=k<8 && 0<=j<8 implies #[trigger] hi@[k]@[j]==kernel::sample(samples(tb,j),simple,edge,limit,inner,threshold,k as usize) by {
        assert(filtered@[k]@[j+8]==kernel::sample(crate::vp8_filter_bytes::samples(taps,j+8),simple,edge,limit,inner,threshold,k as usize));
    }
    paint(up,base,stride,pitch,ta,lo,simple,edge,limit,inner,threshold);
    paint(vp,base,stride,pitch,tb,hi,simple,edge,limit,inner,threshold);
}

}
