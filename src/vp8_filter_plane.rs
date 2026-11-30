//! VP8 deblocking order: outer and inner vertical edges, then horizontal edges.
use super::*;
use crate::vp8_filter_info::Filter;
use crate::vp8_filter_write as write;
use crate::vp8_edges as ed;
use crate::vp8_filter_lanes as lanes;
verus! {
pub(super) open spec fn step(p:Seq<u8>,w:usize,x:usize,y:usize,n:usize,chroma:bool,f:Filter,i:int) -> Seq<u8> {
    let edges=n as int/4;let dir=(i as int)/(edges*n);let e=((i as int)/(n as int))%edges;let scan=(i as int)%(n as int);
    if f.limit==0 || (chroma && f.simple) || (e==0 && ((dir==0 && x==0) || (dir==1 && y==0))) || (e!=0 && !f.filter_inner){p}else{
        let base=if dir==0{(y+scan)*w+x+4*e-4}else{(y+4*e-4)*w+x+scan};
        let stride=if dir==0{1usize}else{w};
        write::filtered(p,base as usize,stride,f.simple,e==0,(f.limit+if e==0{4int}else{0int}) as u8,f.inner,f.threshold)
    }
}
#[inline(always)]
fn filter_step(p:&mut[u8],w:usize,h:usize,x:usize,y:usize,n:usize,chroma:bool,f:Filter,i:usize)
    requires ed::geometry(old(p)@,w,h,x,y,n),n==8 || n==16,x%n==0,y%n==0,f.limit<=189,i<2*(n/4)*n,
    ensures final(p).len()==old(p).len(),final(p)@==step(old(p)@,w,x,y,n,chroma,f,i as int),
{
    let edges=n/4;let span=if n==8{16usize}else{64};
    if n==8{assert(edges==2);assert(edges*n==span) by(nonlinear_arith) requires edges==2,n==8,span==16;assert(i<2*span);}else{assert(n==16);assert(edges==4);assert(edges*n==span) by(nonlinear_arith) requires edges==4,n==16,span==64;assert(i<2*span);}
    let dir=i/span;let e=(i/n)%edges;let scan=i%n;
    if f.limit==0 || (chroma && f.simple) || (e==0 && ((dir==0 && x==0) || (dir==1 && y==0))) || (e!=0 && !f.filter_inner){return;}
    assert(dir<=1 && e<edges && scan<n);
    let base;
    let stride;
    if dir==0{
        assert(x+4*e>=4);
        let xx=x+4*e-4;let yy=y+scan;
        assert(xx+7<w && yy<h);
        assert(yy*w+xx+7<p.len()) by(nonlinear_arith) requires xx+7<w,yy<h,w>0,p.len()==w*h;
        assert(yy*w+xx<=268435455) by(nonlinear_arith) requires xx<w,yy<h,w<=16384,h<=16384;
        base=yy*w+xx;stride=1;
    }else{
        assert(y+4*e>=4);
        let xx=x+scan;let yy=y+4*e-4;
        assert(xx<w && yy+7<h);
        assert(yy*w+xx+7*w<p.len()) by(nonlinear_arith) requires xx<w,yy+7<h,w>0,p.len()==w*h;
        assert(yy*w+xx<=268435455) by(nonlinear_arith) requires xx<w,yy<h,w<=16384,h<=16384;
        base=yy*w+xx;stride=w;
    }
    assert(p.len()<=268435456) by(nonlinear_arith) requires w<=16384,h<=16384,p.len()==w*h;
    write::filter(p,base,stride,f.simple,e==0,f.limit+if e==0{4}else{0},f.inner,f.threshold);
}
#[verifier::opaque]
pub(super) open spec fn finish(p:Seq<u8>,w:usize,x:usize,y:usize,n:usize,chroma:bool,f:Filter,i:usize,fuel:nat) -> Seq<u8> decreases fuel {
    if fuel==0{p}else{finish(step(p,w,x,y,n,chroma,f,i as int),w,x,y,n,chroma,f,(i+1) as usize,(fuel-1) as nat)}
}
proof fn lane_in_span(start:int,j:int,span:int)
    requires start>=0,start%8==0,0<=j<8,span>=8,span%8==0,
    ensures (start+j)/span==start/span,(start+j)%span==start%span+j,
{
    use vstd::arithmetic::div_mod::*;
    lemma_fundamental_div_mod(start,8);
    lemma_fundamental_div_mod(span,8);
    let q=start/8;let d=span/8;
    lemma_fundamental_div_mod(q,d);
    let a=q/d;let r=(q%d)*8;
    assert(start==a*span+r) by(nonlinear_arith) requires start==8*q,q==a*d+q%d,span==8*d,r==8*(q%d);
    lemma_fundamental_div_mod_converse(start,span,a,r);
    lemma_fundamental_div_mod_converse(start+j,span,a,r+j);
}

#[derive(Clone, Copy)]
struct Edge { base:usize, stride:usize, pitch:usize, outer:bool, limit:u8 }
impl Edge {
    spec fn at(self,lane:int) -> int {self.base+lane*self.pitch}
    spec fn flat_at(self,p:Seq<u8>,lane:int) -> bool {
        let at=self.at(lane);let stride=self.stride;
        p[at+3*stride]==p[at+4*stride] && p[at+2*stride]==p[at+5*stride]
    }
    spec fn mapped(self,len:int,w:usize,x:usize,y:usize,n:usize,chroma:bool,f:Filter,start:usize,lane:int) -> bool {
        self.at(lane)+7*self.stride<len && self.matches(w,x,y,n,chroma,f,start+lane,lane)
    }
    spec fn matches(self,w:usize,x:usize,y:usize,n:usize,chroma:bool,f:Filter,i:int, lane:int) -> bool {
        let dir=i/((n as int/4)*n);let e=(i/(n as int))%(n as int/4);let scan=i%(n as int);
        &&& f.limit!=0 && !(chroma && f.simple)
        &&& !(e==0 && ((dir==0 && x==0) || (dir==1 && y==0))) && !(e!=0 && !f.filter_inner)
        &&& self.at(lane)==(if dir==0{(y+scan)*w+x+4*e-4}else{(y+4*e-4)*w+x+scan})
        &&& self.stride==(if dir==0{1usize}else{w})
        &&& self.outer==(e==0) && self.limit==f.limit+if e==0{4int}else{0int}
    }
}

proof fn next_sixteen(start:usize)
    requires start<128,start%16==0,
    ensures start+16<=128,(start+8)/64==start/64,(start+8)/16==start/16,(start+8)%16==8,
{
    quotient_remainder(start as int,64);quotient_remainder(start as int,16);
    assert((start as int)%64==0 || (start as int)%64==16 || (start as int)%64==32 || (start as int)%64==48);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(start as int+8,64,(start as int)/64,(start as int)%64+8);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(start as int+8,16,(start as int)/16,8);
}
/// All eight positions share orientation, thresholds and applicable boundaries.
#[inline(always)]
fn locate(len:usize,w:usize,h:usize,x:usize,y:usize,n:usize,chroma:bool,f:Filter,start:usize) -> (r:Option<Edge>)
    requires len==w as int*h,1<=w<=16384,1<=h<=16384,x+n<=w,y+n<=h,
        n==8 || n==16,x%n==0,y%n==0,f.limit<=189,start%8==0,start<2*(n/4)*n,
    ensures r.is_none()==({
            let span=if n==8{16int}else{64int};let dir=(start as int)/span;let edge=((start as int)/(n as int))%(n as int/4);
            f.limit==0 || (chroma && f.simple) || (edge==0 && ((dir==0 && x==0) || (dir==1 && y==0))) || (edge!=0 && !f.filter_inner)
        }),
        r.is_some() ==> r.unwrap().pitch==if (start as int)/(if n==8{16int}else{64int})==0{w}else{1usize},
        r.is_none() ==> forall|p:Seq<u8>,j:int|0<=j<8 ==> #[trigger] step(p,w,x,y,n,chroma,f,start+j)==p,
        r.is_some() ==> r.unwrap().limit<=193,
        r.is_some() ==> ((r.unwrap().stride==1 && r.unwrap().pitch==w) || (r.unwrap().pitch==1 && r.unwrap().stride==w)) && 0<r.unwrap().stride<=16384 && 0<r.unwrap().pitch<=16384 &&
            (forall|j:int|0<=j<8 ==> #[trigger] r.unwrap().mapped(len as int,w,x,y,n,chroma,f,start,j)),
{
    let span=if n==8 {16usize} else {64};
    let dir=start/span;
    let edge=(start/n)%(n/4);
    let scan=start%n;
    if n==8 {
        assert(n/4==2);assert((n as int/4)*n==span) by(nonlinear_arith) requires n/4==2,n==8,span==16;
    }else{
        assert(n/4==4);assert((n as int/4)*n==span) by(nonlinear_arith) requires n/4==4,n==16,span==64;
    }
    proof{lane_in_span(start as int,7,n as int);}
    assert(scan+8<=n && dir<=1 && 4*edge+4<=n);
    assert(w*h<=268435456) by(nonlinear_arith) requires w<=16384,h<=16384;
    assert forall|j:int|0<=j<8 implies
        #[trigger] ((start+j)/((n as int/4)*n))==dir && ((start+j)/(n as int))%(n as int/4)==edge &&
        (start+j)%(n as int)==scan+j by {
        lane_in_span(start as int,j,span as int);lane_in_span(start as int,j,n as int);
    }
    if f.limit==0 || (chroma && f.simple) || (edge==0 && ((dir==0 && x==0) || (dir==1 && y==0))) ||
        (edge!=0 && !f.filter_inner) {return None;}
    assert(dir==0 && edge==0 ==> x>=4) by {if n==8 {} else {}}
    assert(dir!=0 && edge==0 ==> y>=4) by {if n==8 {} else {}}
    assert((y+scan)*w<=268435456 && (y+4*edge)*w<=268435456) by(nonlinear_arith)
        requires y+scan<=h,y+4*edge<=h,h<=16384,w<=16384;
    let (base,stride,pitch)=if dir==0 {
        ((y+scan)*w+(x+4*edge-4),1usize,w)
    }else{
        let row=y+4*edge-4;
        assert(row*w<=268435456) by(nonlinear_arith) requires row<=16384,w<=16384;
        (row*w+x+scan,w,1usize)
    };
    assert forall|j:int|0<=j<8 implies #[trigger] (j*pitch)+base+7*stride<len &&
        base+j*pitch==(if dir==0 {(y+scan+j)*w+x+4*edge-4} else {(y+4*edge-4)*w+x+scan+j}) by {
        if dir==0 {
            assert(base+j*pitch+7*stride==(y+scan+j)*w+x+4*edge+3) by(nonlinear_arith)
                requires base==(y+scan)*w+x+4*edge-4,stride==1,pitch==w;
            assert((y+scan+j)*w+x+4*edge+3<w*h) by(nonlinear_arith)
                requires y+scan+j<h,x+4*edge+3<w,w>0;
        }else{
            assert(base+j*pitch+7*stride==(y+4*edge+3)*w+x+scan+j) by(nonlinear_arith)
                requires base==(y+4*edge-4)*w+x+scan,stride==w,pitch==1;
            assert((y+4*edge+3)*w+x+scan+j<w*h) by(nonlinear_arith)
                requires y+4*edge+3<h,x+scan+j<w,w>0;
        }
        assert(base+j*pitch==(if dir==0 {(y+scan+j)*w+x+4*edge-4} else {(y+4*edge-4)*w+x+scan+j})) by(nonlinear_arith)
            requires dir==0 ==> base==(y+scan)*w+x+4*edge-4 && pitch==w,
                dir!=0 ==> base==(y+4*edge-4)*w+x+scan && pitch==1;
    }
    let result=Edge{base,stride,pitch,outer:edge==0,limit:f.limit+if edge==0{4}else{0}};
    assert forall|j:int|0<=j<8 implies #[trigger] result.mapped(len as int,w,x,y,n,chroma,f,start,j) by {
        lane_in_span(start as int,j,span as int);lane_in_span(start as int,j,n as int);
        assert(result.at(j)==base+j*pitch);
    }
    Some(result)
}

proof fn skip(p:Seq<u8>,w:usize,x:usize,y:usize,n:usize,chroma:bool,f:Filter,i:usize,total:usize,count:nat)
    requires i as int+count<=total,forall|j:int|i<=j<i+count ==> #[trigger] step(p,w,x,y,n,chroma,f,j)==p,
    ensures finish(p,w,x,y,n,chroma,f,i,(total-i) as nat)==finish(p,w,x,y,n,chroma,f,(i+count) as usize,(total-i-count) as nat),
    decreases count,
{
    if count>0 {
        assert(step(p,w,x,y,n,chroma,f,i as int)==p);
        reveal_with_fuel(finish,1);
        skip(p,w,x,y,n,chroma,f,(i+1) as usize,total,(count-1) as nat);
    }
}

/// Compose all eight simultaneous results in the scalar specification order.
proof fn finish_batch(p:Seq<u8>,w:usize,x:usize,y:usize,n:usize,chroma:bool,f:Filter,start:usize,total:usize,e:Edge,j:nat)
    requires j<=8,start+8<=total,lanes::shape(p.len() as int,e.base,e.stride,e.pitch),
        forall|k:int|0<=k<8 ==> #[trigger] e.mapped(p.len() as int,w,x,y,n,chroma,f,start,k),
    ensures finish(lanes::prefix(p,e.base,e.stride,e.pitch,f.simple,e.outer,e.limit,f.inner,f.threshold,j as int),
                    w,x,y,n,chroma,f,(start+j) as usize,(total-start-j) as nat)
        ==finish(lanes::prefix(p,e.base,e.stride,e.pitch,f.simple,e.outer,e.limit,f.inner,f.threshold,8),
                    w,x,y,n,chroma,f,(start+8) as usize,(total-start-8) as nat),
    decreases 8-j,
{
    if j<8 {
        let before=lanes::prefix(p,e.base,e.stride,e.pitch,f.simple,e.outer,e.limit,f.inner,f.threshold,j as int);
        let after=lanes::prefix(p,e.base,e.stride,e.pitch,f.simple,e.outer,e.limit,f.inner,f.threshold,j as int+1);
        assert(e.mapped(p.len() as int,w,x,y,n,chroma,f,start,j as int));
        lanes::advance(p,e.base,e.stride,e.pitch,f.simple,e.outer,e.limit,f.inner,f.threshold,j as int);
        assert(step(before,w,x,y,n,chroma,f,start+j)==after);
        reveal_with_fuel(finish,1);
        finish_batch(p,w,x,y,n,chroma,f,start,total,e,(j+1) as nat);
    }
}

/// Run the original per-position scalar loop on a CPU without SSE2.
#[inline(always)]
#[verifier::loop_isolation(false)]
fn filter_range(p:&mut[u8],w:usize,h:usize,x:usize,y:usize,n:usize,chroma:bool,f:Filter,start:usize,end:usize,total:usize)
    requires ed::geometry(old(p)@,w,h,x,y,n),n==8 || n==16,x%n==0,y%n==0,f.limit<=189,
        start<=end<=total,total==2*(n/4)*n,
    ensures final(p).len()==old(p).len(),
        finish(final(p)@,w,x,y,n,chroma,f,end,(total-end) as nat)==finish(old(p)@,w,x,y,n,chroma,f,start,(total-start) as nat),
{
    let mut i=start;
    let ghost goal=finish(p@,w,x,y,n,chroma,f,start,(total-start) as nat);
    while i<end
        invariant start<=i<=end,p.len()==old(p).len(),
            goal==finish(p@,w,x,y,n,chroma,f,i,(total-i) as nat),
        decreases end-i,
    {
        reveal_with_fuel(finish,1);
        filter_step(p,w,h,x,y,n,chroma,f,i);i+=1;
    }
}

#[inline(always)]
#[verifier::loop_isolation(false)]
#[verifier::spinoff_prover]
pub(super) fn filter(p:&mut[u8],w:usize,h:usize,x:usize,y:usize,n:usize,chroma:bool,f:Filter,batched:bool)
    requires ed::geometry(old(p)@,w,h,x,y,n),n==8 || n==16,x%n==0,y%n==0,f.limit<=189,
    ensures final(p).len()==old(p).len(),final(p)@==finish(old(p)@,w,x,y,n,chroma,f,0,(2*(n/4)*n) as nat),
{
    let total=2*(n/4)*n;
    if !batched {
        filter_range(p,w,h,x,y,n,chroma,f,0,total,total);
        reveal_with_fuel(finish,1);return;
    }
    let mut i=0usize;let ghost goal=finish(p@,w,x,y,n,chroma,f,0,total as nat);
    loop
        invariant ed::geometry(p@,w,h,x,y,n),n==8 || n==16,x%n==0,y%n==0,f.limit<=189,
            i<=total,i%8==0,total==2*(n/4)*n,p.len()==old(p).len(),
            goal==finish(old(p)@,w,x,y,n,chroma,f,0,total as nat),goal==finish(p@,w,x,y,n,chroma,f,i,(total-i) as nat),
        decreases total-i,
    {
        reveal_with_fuel(finish,1);if i==total{return;}
        let start=i;let end=start+8;
        let region=locate(p.len(),w,h,x,y,n,chroma,f,start);
        if let Some(e)=region {
            assert(w*h<=268435456) by(nonlinear_arith) requires w<=16384,h<=16384;
            assert forall|j:int|0<=j<8 implies #[trigger] e.at(j)+7*e.stride<p.len() by {
                assert(e.mapped(p.len() as int,w,x,y,n,chroma,f,start,j));
            }
            assert(e.mapped(p.len() as int,w,x,y,n,chroma,f,start,7));
            assert(lanes::shape(p.len() as int,e.base,e.stride,e.pitch));
            let ghost initial=p@;
            if n==16 && start%16==0 {
                assert(total==128);
                proof {next_sixteen(start);}
                let other=locate(p.len(),w,h,x,y,n,chroma,f,start+8);
                assert(other.is_some());let next=other.unwrap();
                assert(e.mapped(p.len() as int,w,x,y,n,chroma,f,start,0));
                assert(next.mapped(p.len() as int,w,x,y,n,chroma,f,(start+8) as usize,0));
                assert(next.stride==e.stride && next.pitch==e.pitch && next.outer==e.outer && next.limit==e.limit);
                assert(next.base==e.base+8*e.pitch) by(nonlinear_arith)
                    requires e.mapped(p.len() as int,w,x,y,n,chroma,f,start,0),next.mapped(p.len() as int,w,x,y,n,chroma,f,(start+8) as usize,0),
                        (start+8)/64==start/64,(start+8)/16==start/16,start%16==0,(start+8)%16==8,n==16,
                        e.pitch==if start/64==0{w}else{1usize};
                assert(next.mapped(p.len() as int,w,x,y,n,chroma,f,(start+8) as usize,7));
                assert(lanes::shape16(p.len() as int,e.base,e.stride,e.pitch)) by(nonlinear_arith)
                    requires next.base==e.base+8*e.pitch,next.base+7*next.pitch+7*next.stride<p.len(),
                        next.pitch==e.pitch,next.stride==e.stride,
                        (e.stride==1 && e.pitch==w && w>=16) || (e.pitch==1 && e.stride==w && w>=16),p.len()<=268435456,w<=16384;
                proof {
                    let middle=lanes::prefix(initial,e.base,e.stride,e.pitch,f.simple,e.outer,e.limit,f.inner,f.threshold,8);
                    assert(initial =~= lanes::prefix(initial,e.base,e.stride,e.pitch,f.simple,e.outer,e.limit,f.inner,f.threshold,0));
                    finish_batch(initial,w,x,y,n,chroma,f,start,total,e,0);
                    assert(middle =~= lanes::prefix(middle,next.base,next.stride,next.pitch,f.simple,next.outer,next.limit,f.inner,f.threshold,0));
                    finish_batch(middle,w,x,y,n,chroma,f,(start+8) as usize,total,next,0);
                }
                lanes::run16(p,e.base,e.stride,e.pitch,f.simple,e.outer,e.limit,f.inner,f.threshold);
                i=start+16;continue;
            }
            proof {
                assert(initial =~= lanes::prefix(initial,e.base,e.stride,e.pitch,f.simple,e.outer,e.limit,f.inner,f.threshold,0));
                finish_batch(initial,w,x,y,n,chroma,f,start,total,e,0);
            }
            lanes::run(p,e.base,e.stride,e.pitch,f.simple,e.outer,e.limit,f.inner,f.threshold);
            i=end;
            continue;
        }else{
            assert forall|j:int|start<=j<end implies #[trigger] step(p@,w,x,y,n,chroma,f,j)==p@ by {
                assert(step(p@,w,x,y,n,chroma,f,start+(j-start))==p@);
            }
        }
        proof{skip(p@,w,x,y,n,chroma,f,start,total,8);}
        i=end;
    }
}
#[inline(always)]
#[verifier::loop_isolation(false)]
#[verifier::spinoff_prover]
pub(super) fn filter_pair(up:&mut[u8],vp:&mut[u8],w:usize,h:usize,x:usize,y:usize,f:Filter)
    requires ed::geometry(old(up)@,w,h,x,y,8),old(vp).len()==old(up).len(),x%8==0,y%8==0,f.limit<=189,
    ensures final(up).len()==old(up).len(),final(vp).len()==old(vp).len(),
        final(up)@==finish(old(up)@,w,x,y,8,true,f,0,32),final(vp)@==finish(old(vp)@,w,x,y,8,true,f,0,32),
{
    let mut i=0usize;let ghost goal_u=finish(up@,w,x,y,8,true,f,0,32);let ghost goal_v=finish(vp@,w,x,y,8,true,f,0,32);
    loop
        invariant i<=32,i%8==0,ed::geometry(up@,w,h,x,y,8),vp.len()==up.len(),x%8==0,y%8==0,f.limit<=189,
            up.len()==old(up).len(),vp.len()==old(vp).len(),
            goal_u==finish(old(up)@,w,x,y,8,true,f,0,32),goal_v==finish(old(vp)@,w,x,y,8,true,f,0,32),
            goal_u==finish(up@,w,x,y,8,true,f,i,(32-i) as nat),goal_v==finish(vp@,w,x,y,8,true,f,i,(32-i) as nat),
        decreases 32-i,
    {
        reveal_with_fuel(finish,1);if i==32{return;}
        let start=i;let end=start+8;
        if let Some(e)=locate(up.len(),w,h,x,y,8,true,f,start) {
            assert(w*h<=268435456) by(nonlinear_arith) requires w<=16384,h<=16384;
            assert forall|j:int|0<=j<8 implies #[trigger] e.at(j)+7*e.stride<up.len() by {assert(e.mapped(up.len() as int,w,x,y,8,true,f,start,j));}
            assert(e.mapped(up.len() as int,w,x,y,8,true,f,start,7));
            assert(lanes::shape(up.len() as int,e.base,e.stride,e.pitch));
            proof {
                assert(up@ =~= lanes::prefix(up@,e.base,e.stride,e.pitch,f.simple,e.outer,e.limit,f.inner,f.threshold,0));
                assert(vp@ =~= lanes::prefix(vp@,e.base,e.stride,e.pitch,f.simple,e.outer,e.limit,f.inner,f.threshold,0));
                finish_batch(up@,w,x,y,8,true,f,start,32,e,0);finish_batch(vp@,w,x,y,8,true,f,start,32,e,0);
            }
            lanes::run_pair(up,vp,e.base,e.stride,e.pitch,f.simple,e.outer,e.limit,f.inner,f.threshold);
        }else{
            assert forall|j:int|start<=j<end implies #[trigger] step(up@,w,x,y,8,true,f,j)==up@ by {assert(step(up@,w,x,y,8,true,f,start+(j-start))==up@);}
            assert forall|j:int|start<=j<end implies #[trigger] step(vp@,w,x,y,8,true,f,j)==vp@ by {assert(step(vp@,w,x,y,8,true,f,start+(j-start))==vp@);}
            proof {skip(up@,w,x,y,8,true,f,start,32,8);skip(vp@,w,x,y,8,true,f,start,32,8);}
        }
        i=end;
    }
}

}
