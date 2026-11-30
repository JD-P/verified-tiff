//! Allocation-free row presentation for native unsigned 8/16-bit samples.
//! The byte model specifies libtiff's packed ABGR word, including alpha rounding.
use super::*;
verus! {
pub open spec fn value(s:Seq<u8>,i:int,wide:bool,le:bool) -> int {
    if wide {word16(s,2*i,le)} else {s[i] as int}
}
pub open spec fn color(v:int,wide:bool,rgb:bool,invert:bool) -> int {
    let x=if invert {(if wide {65535int} else {255int})-v} else {v};
    if !wide {x} else if rgb {(x+128)/257} else {x/256}
}
pub open spec fn component(s:Seq<u8>,i:int,ch:usize,wide:bool,rgb:bool,invert:bool,alpha:usize,premul:bool,le:bool,c:int) -> u8 {
    let a=if alpha<ch {color(value(s,i*ch+alpha,wide,le),wide,rgb,false)} else {255int};
    let v=color(value(s,i*ch+(if rgb {c} else {0}),wide,le),wide,rgb,invert);
    (if c==3 {a} else if premul {(v*a+127)/255} else {v}) as u8
}
pub open spec fn valid(len:int,n:usize,ch:usize,wide:bool,rgb:bool,invert:bool,alpha:usize,premul:bool,outlen:int) -> bool {
    0<ch<=64 && (!rgb || ch>=3) && (!invert || !rgb) && alpha<=ch
    && (alpha==ch || alpha>=(if rgb {3int} else {1int}))
    && (!premul || rgb && alpha<ch)
    && n as int*ch*(if wide {2int} else {1int})<=len && n as int*4<=outlen
}
#[inline(always)]
fn load(s:&[u8],i:usize,wide:bool,le:bool) -> (v:u32)
    requires (i as int+1)*(if wide {2int} else {1int})<=s.len(),
    ensures v==value(s@,i as int,wide,le),v<=if wide {65535int} else {255int},
{
    if wide {
        let a=s[2*i] as u32;let b=s[2*i+1] as u32;
        if le {a+256*b} else {256*a+b}
    }else{s[i] as u32}
}
#[inline(always)]
fn scale(v:u32,wide:bool,rgb:bool,invert:bool) -> (b:u8)
    requires v<=if wide {65535int} else {255int},
    ensures b as int==color(v as int,wide,rgb,invert),
{
    let x=if invert {(if wide {65535u32} else {255u32})-v} else {v};
    (if !wide {x} else if rgb {(x+128)/257} else {x/256}) as u8
}
#[inline(always)]
fn associate(v:u8,a:u8,premul:bool) -> (b:u8)
    ensures b as int==if premul {(v as int*a as int+127)/255} else {v as int},
{
    assert(0<=v as int*a as int<=65025) by(nonlinear_arith);
    if premul {((v as u32*a as u32+127)/255) as u8} else {v}
}
proof fn prefix_component(s:Seq<u8>,t:Seq<u8>,n:usize,ch:usize,wide:bool,rgb:bool,invert:bool,alpha:usize,premul:bool,le:bool,p:int,c:int)
    requires 0<ch<=64,rgb ==> ch>=3,alpha<=ch,0<=p<n,0<=c<4,
        n as int*ch*(if wide{2int}else{1int})<=s.len(),t==s.take(n as int*ch*(if wide{2int}else{1int})),
    ensures component(t,p,ch,wide,rgb,invert,alpha,premul,le,c)==component(s,p,ch,wide,rgb,invert,alpha,premul,le,c),
{
    if alpha<ch{
        assert((p*ch+alpha+1)*(if wide{2int}else{1int})<=t.len()) by(nonlinear_arith)
            requires 0<=p<n,alpha<ch,ch>0,t.len()==n as int*ch*(if wide{2int}else{1int});
        assert(value(t,p*ch+alpha,wide,le)==value(s,p*ch+alpha,wide,le));
    }
    if c<3{
        let index=p*ch+if rgb{c}else{0int};
        assert((index+1)*(if wide{2int}else{1int})<=t.len()) by(nonlinear_arith)
            requires 0<=p<n,0<=c<3,rgb ==> ch>=3,ch>0,index==p*ch+if rgb{c}else{0int},t.len()==n as int*ch*(if wide{2int}else{1int});
        assert(value(t,index,wide,le)==value(s,index,wide,le));
    }
}
// A fixed trip count and exact slice lengths let LLVM vectorize the interleave.
#[inline(always)]
fn opaque16(raw:&[u8], ch:usize, invert:bool, le:bool, dest:&mut[u8])
    requires ch==1 || ch==3 || ch==4, invert ==> ch==1, raw.len()==16*ch, old(dest).len()==64,
    ensures final(dest).len()==64, forall|i:int,c:int|0<=i<16 && 0<=c<4 ==>
        #[trigger] final(dest)@[4*i+c]==component(raw@,i,ch,false,ch>=3,invert,ch,false,le,if le {c} else {3-c}),
{
    let mut i=0usize;
    while i<16
        invariant i<=16, ch==1 || ch==3 || ch==4, invert ==> ch==1, raw.len()==16*ch, dest.len()==64,
            forall|j:int,c:int|0<=j<i && 0<=c<4 ==> #[trigger] dest@[4*j+c]==component(raw@,j,ch,false,ch>=3,invert,ch,false,le,if le {c} else {3-c}),
        decreases 16-i,
    {
        let at=i*ch;
        let r=if invert {255-raw[at]} else {raw[at]};
        let g=if ch>=3 {raw[at+1]} else {r};
        let b=if ch>=3 {raw[at+2]} else {r};
        let d=4*i;
        let rgba=if le {[r,g,b,255]} else {[255,b,g,r]};
        let (_,tail)=dest.split_at_mut(d);
        let (pixel,_)=tail.split_at_mut(4);
        pixel.copy_from_slice(&rgba);
        i+=1;
    }
}
#[inline(always)]
fn opaque_group(raw:&[u8],i:usize,ch:usize,invert:bool,le:bool,dest:&mut[u8])
    requires ch==1 || ch==3 || ch==4, invert ==> ch==1, (i as int+16)*ch<=raw.len(), (i as int+16)*4<=old(dest).len(),
    ensures final(dest).len()==old(dest).len(),
        forall|j:int,c:int|i<=j<i+16 && 0<=c<4 ==> #[trigger] final(dest)@[4*j+c]==component(raw@,j,ch,false,ch>=3,invert,ch,false,le,if le{c}else{3-c}),
        forall|k:int|0<=k<old(dest).len() && !(4*i<=k<4*(i+16)) ==> final(dest)@[k]==old(dest)@[k],
{
    assert(i as int*ch+16*ch<=raw.len()) by(nonlinear_arith) requires (i as int+16)*ch<=raw.len();
    let (_,tail)=raw.split_at(i*ch);
    let (group,_)=tail.split_at(16*ch);
    let (_,remaining)=dest.split_at_mut(i*4);
    let (pixels,_)=remaining.split_at_mut(64);
    opaque16(group,ch,invert,le,pixels);
    let ghost rgba=pixels@;
    assert forall|b:int,c:int|0<=b<16 && 0<=c<4 implies #[trigger] rgba[4*b+c]==component(group@,b,ch,false,ch>=3,invert,ch,false,le,if le{c}else{3-c}) by {}
    assert forall|d:int|0<=d<64 implies #[trigger] dest@[4*i+d]==rgba[d] by {
        assert(remaining@[d]==rgba[d]);
    }
    assert forall|j:int,c:int|i<=j<i+16 && 0<=c<4 implies
        #[trigger] dest@[4*j+c]==component(raw@,j,ch,false,ch>=3,invert,ch,false,le,if le{c}else{3-c}) by {
        let b=j-i;
        assert(rgba[4*b+c]==component(group@,b,ch,false,ch>=3,invert,ch,false,le,if le{c}else{3-c}));
        assert(dest@[4*i+(4*b+c)]==rgba[4*b+c]);
        if ch==3 {assert((j-i)*3==j*3-i*3);}else if ch==4 {assert((j-i)*4==j*4-i*4);}
    }
}
#[inline(always)]
fn associated4(raw:&[u8],i:usize,dest:&mut[u8])
    requires (i as int+4)*4<=raw.len(),(i as int+4)*4<=old(dest).len(),
    ensures final(dest).len()==old(dest).len(),
        forall|j:int,c:int|i<=j<i+4 && 0<=c<4 ==> #[trigger] final(dest)@[4*j+c]==component(raw@,j,4,false,true,false,3,true,true,c),
        forall|k:int|0<=k<old(dest).len() && !(4*i<=k<4*(i+4)) ==> final(dest)@[k]==old(dest)@[k],
{
    let at=4*i;let mut pixels=[0u8;16];
    let (_,tail)=raw.split_at(at);let (source,_)=tail.split_at(16);pixels.copy_from_slice(source);
    let converted=verified_tiff_simd::premultiply4(pixels);
    let (_,tail)=dest.split_at_mut(at);let (target,_)=tail.split_at_mut(16);target.copy_from_slice(&converted);
    assert forall|j:int,c:int|i<=j<i+4 && 0<=c<4 implies #[trigger] target@[4*(j-i)+c]==component(raw@,j,4,false,true,false,3,true,true,c) by {};
}
#[inline(always)]
fn associated_row(raw:&[u8],dest:&mut[u8])
    requires raw.len()==old(dest).len(),raw.len()%4==0,
    ensures final(dest).len()==old(dest).len(),forall|j:int,c:int|0<=j<raw.len()/4 && 0<=c<4 ==>
        #[trigger] final(dest)@[4*j+c]==component(raw@,j,4,false,true,false,3,true,true,c),
{
    let n=raw.len()/4;let mut i=0usize;
    while i<n
        invariant i<=n,n==raw.len()/4,raw.len()==dest.len(),raw.len()%4==0,
            forall|j:int,c:int|0<=j<i && 0<=c<4 ==> #[trigger] dest@[4*j+c]==component(raw@,j,4,false,true,false,3,true,true,c),
        decreases n-i,
    {
        if n-i>=4 {associated4(raw,i,dest);i+=4;}
        else{
            let at=4*i;let a=raw[at+3];
            let p=[associate(raw[at],a,true),associate(raw[at+1],a,true),associate(raw[at+2],a,true),a];
            let (_,tail)=dest.split_at_mut(at);let (target,_)=tail.split_at_mut(4);target.copy_from_slice(&p);
            i+=1;
        }
    }
}
#[inline(always)]
fn opaque_rgba_row(raw:&[u8],dest:&mut[u8])
    requires raw.len()==old(dest).len(),raw.len()%4==0,
    ensures final(dest).len()==old(dest).len(),forall|j:int,c:int|0<=j<raw.len()/4 && 0<=c<4 ==>
        #[trigger] final(dest)@[4*j+c]==component(raw@,j,4,false,true,false,4,false,true,c),
{
    let n=raw.len()/4;let mut i=0usize;
    while i<n
        invariant i<=n,n==raw.len()/4,raw.len()==dest.len(),raw.len()%4==0,
            forall|j:int,c:int|0<=j<i && 0<=c<4 ==> #[trigger] dest@[4*j+c]==component(raw@,j,4,false,true,false,4,false,true,c),
        decreases n-i,
    {
        if n-i>=16 {opaque_group(raw,i,4,false,true,dest);i+=16;}
        else{
            let at=4*i;let p=[raw[at],raw[at+1],raw[at+2],255u8];
            let (_,tail)=dest.split_at_mut(at);let (target,_)=tail.split_at_mut(4);target.copy_from_slice(&p);i+=1;
        }
    }
}
/// A bounded row, optionally mirrored. Invalid arguments leave all output intact;
/// success changes exactly 4*n bytes. Source and output lengths bound the work.
/// Inline parameters allow the adapter to specialize common layouts once per row.
#[inline(always)]
#[verifier::spinoff_prover]
pub fn row(raw:&[u8],n:usize,ch:usize,wide:bool,rgb:bool,invert:bool,alpha:usize,premul:bool,le:bool,reverse:bool,out:&mut[u8]) -> (r:Result<(),Error>)
    ensures r.is_ok()==valid(raw.len() as int,n,ch,wide,rgb,invert,alpha,premul,old(out).len() as int),
        final(out).len()==old(out).len(),
        r.is_err() ==> final(out)@==old(out)@,
        r.is_ok() ==> forall|i:int,c:int|0<=i<n && 0<=c<4 ==> #[trigger] final(out)@[4*i+c]==component(raw@,if reverse {n as int-1-i} else {i},ch,wide,rgb,invert,alpha,premul,le,if le {c} else {3-c}),
        forall|k:int|n as int*4<=k<old(out).len() ==> final(out)@[k]==old(out)@[k],
{
    if ch==0||ch>64||rgb&&ch<3||invert&&rgb||alpha>ch||alpha<ch&&alpha<(if rgb {3} else {1})||premul&&(!rgb||alpha==ch){return Err(Error::Unsupported);}
    let stride=ch*(if wide {2usize} else {1usize});
    proof {
        quotient_remainder(raw.len() as int,stride as int);quotient_remainder(out.len() as int,4);
        assert((n<=raw.len()/stride)==(n as int*ch*(if wide {2int} else {1int})<=raw.len())) by(nonlinear_arith)
            requires stride==ch*(if wide {2int} else {1int}),stride>0,
                raw.len() as int==stride*(raw.len() as int/(stride as int))+raw.len() as int%(stride as int),
                0<=raw.len() as int%(stride as int)<stride;
    }
    if n>raw.len()/stride||n>out.len()/4{return Err(Error::OutputTooSmall);}
    assert(n as int*stride<=raw.len()) by(nonlinear_arith)
        requires n as int*ch*(if wide{2int}else{1int})<=raw.len(),stride==ch*(if wide{2int}else{1int});
    assert(n as int*stride==n as int*ch*(if wide{2int}else{1int})) by(nonlinear_arith)
        requires stride==ch*(if wide{2int}else{1int});
    let ghost source=raw@;
    let used=n*stride;let (raw,_)=raw.split_at(used);
    let (dest,_)=out.split_at_mut(n*4);let ghost before_dest=dest@;
    assert forall|p:int,c:int|0<=p<n && 0<=c<4 implies component(raw@,p,ch,wide,rgb,invert,alpha,premul,le,c)==component(source,p,ch,wide,rgb,invert,alpha,premul,le,c) by{prefix_component(source,raw@,n,ch,wide,rgb,invert,alpha,premul,le,p,c);};
    if !reverse && !wide && ch==4 && rgb && alpha==4 && !premul && le {
        opaque_rgba_row(raw,dest);return Ok(());
    }
    if !reverse && !wide && ch==4 && rgb && alpha==3 && premul && le {
        associated_row(raw,dest);
        return Ok(());
    }
    if !reverse && !wide && ch==4 && rgb && alpha==3 && !premul && le {
        dest.copy_from_slice(raw);
        assert forall|p:int,c:int|0<=p<n && 0<=c<4 implies #[trigger] dest@[4*p+c]==component(source,p,4,false,true,false,3,false,true,c) by {
            assert(dest@[4*p+c]==raw@[4*p+c]); assert(raw@[4*p+c]==source[4*p+c]);
        }
        return Ok(());
    }
    let mut i=0usize;
    while i<dest.len()/4
        invariant valid(raw.len() as int,n,ch,wide,rgb,invert,alpha,premul,dest.len() as int),
            raw.len()==n as int*ch*(if wide{2int}else{1int}),raw.len()==n as int*stride,raw@==source.take(n as int*stride),stride==ch*(if wide{2usize}else{1usize}),
            forall|p:int,c:int|0<=p<n && 0<=c<4 ==> component(raw@,p,ch,wide,rgb,invert,alpha,premul,le,c)==component(source,p,ch,wide,rgb,invert,alpha,premul,le,c),
            i<=n,dest.len()==n*4,before_dest.len()==n as int*4,
            forall|p:int,c:int|0<=p<i && 0<=c<4 ==> #[trigger] dest@[4*p+c]==component(source,if reverse {n as int-1-p} else {p},ch,wide,rgb,invert,alpha,premul,le,if le {c} else {3-c}),
            forall|k:int|i as int*4<=k<dest.len() ==> dest@[k]==before_dest[k],
        decreases n-i,
    {
        if !wide && !reverse && alpha==ch && ((ch==1 && !rgb) || (ch==3 && rgb)) && n-i>=16 {
            assert(raw.len()==n as int*ch);
            assert(i as int*ch+16*ch<=raw.len()) by(nonlinear_arith) requires i+16<=n,raw.len()==n as int*ch,ch>0;
            opaque_group(raw,i,ch,invert,le,dest);
            i+=16;
            continue;
        }
        let p=if reverse {n-1-i} else {i};
        assert((p as int+1)*ch*(if wide {2int} else {1int})<=raw.len()) by(nonlinear_arith)
            requires p<n,n as int*ch*(if wide {2int} else {1int})<=raw.len(),0<ch<=64;
        assert(p as int*ch+ch<=raw.len()) by(nonlinear_arith)
            requires (p as int+1)*ch*(if wide {2int} else {1int})<=raw.len(),0<ch;
        let at=p*ch;
        assert((at as int+ch)*(if wide {2int} else {1int})<=raw.len()) by(nonlinear_arith)
            requires at==p as int*ch,(p as int+1)*ch*(if wide {2int} else {1int})<=raw.len();
        proof {
            if wide {
                assert(2*(at as int+ch)<=raw.len());
                assert(2*(at as int+1)<=raw.len());
                if alpha<ch {assert(2*(at as int+alpha+1)<=raw.len());}
                if rgb {assert(2*(at as int+3)<=raw.len());}
            }
        }
        let a=if alpha<ch {scale(load(raw,at+alpha,wide,le),wide,rgb,false)} else {255u8};
        let r=scale(load(raw,at,wide,le),wide,rgb,invert);
        let g=if rgb {scale(load(raw,at+1,wide,le),wide,true,false)} else {r};
        let b=if rgb {scale(load(raw,at+2,wide,le),wide,true,false)} else {r};
        let r=associate(r,a,premul);let g=associate(g,a,premul);let b=associate(b,a,premul);
        let d=4*i;
        dest[d+3]=if le {a} else {r};
        dest[d]=if le {r} else {a};dest[d+1]=if le {g} else {b};
        dest[d+2]=if le {b} else {g};
        i=i+1;
    }
    Ok(())
}
}
