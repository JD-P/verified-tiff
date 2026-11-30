//! A macroblock's luma or chroma plane as an ordered fold of 4x4 writes.
use super::*;
use crate::vp8_edges as ed;
use crate::vp8_render as render;
use crate::vp8_predict as pr;
verus! {
pub(super) open spec fn edges(p:Seq<u8>,w:usize,x:usize,y:usize,n:usize) -> Seq<u8> {
    Seq::new(33,|k:int|if k==0 || 1<=k<=n || 17<=k<17+n{ed::edge(p,w,x,y,k as usize)}else{0u8})
}
pub(super) open spec fn step(p:Seq<u8>,w:usize,x:usize,y:usize,n:usize,small:bool,mode:usize,modes:Seq<u8>,e:Seq<u8>,dc:u8,c:Seq<Seq<i32>>,first:usize,i:usize) -> Seq<u8> {
    let row=n/4;let ox=i%row*4;let oy=i/row*4;
    let pred=render::predictions(p,w,(x+ox) as usize,(y+oy) as usize,small,if small{modes[i as int] as usize}else{mode},e,dc,ox as usize,oy as usize);
    render::paint(p,w,(x+ox) as usize,(y+oy) as usize,pred,c[first+i],16)
}
#[verifier::opaque]
pub(super) open spec fn finish(p:Seq<u8>,w:usize,x:usize,y:usize,n:usize,small:bool,mode:usize,modes:Seq<u8>,e:Seq<u8>,dc:u8,c:Seq<Seq<i32>>,first:usize,i:usize,fuel:nat) -> Seq<u8> decreases fuel {
    if fuel==0{p}else{finish(step(p,w,x,y,n,small,mode,modes,e,dc,c,first,i),w,x,y,n,small,mode,modes,e,dc,c,first,(i+1) as usize,(fuel-1) as nat)}
}
pub(super) open spec fn decoded(p:Seq<u8>,w:usize,x:usize,y:usize,n:usize,small:bool,mode:usize,modes:Seq<u8>,c:Seq<Seq<i32>>,first:usize) -> Seq<u8> {
    let e=edges(p,w,x,y,n);let dc=pr::dc(e,n,y>0,x>0);
    finish(p,w,x,y,n,small,mode,modes,e,dc,c,first,0,(n*n/16) as nat)
}
pub(super) open spec fn dc_pixel(e:Seq<u8>,n:usize,mode:usize,x:usize,y:usize,dc:u8,c:Seq<Seq<i32>>,first:usize) -> u8 {
    let block=(y/4)*(n/4)+x/4;
    pr::clipped(pr::large(e,mode,x,y,dc) as int+crate::vp8_transform::floor8(c[first+block][0] as int+4))
}
spec fn predicted(p:Seq<u8>,w:usize,x:usize,y:usize,n:usize,e:Seq<u8>,dc:u8,mode:usize,c:Seq<Seq<i32>>,first:usize,done:int) -> Seq<u8> {
    Seq::new(p.len(),|j:int|{
        let xx=j%(w as int);let yy=j/(w as int);
        if x<=xx<x+n && y<=yy<y+n && ((yy-y)/4)*(n/4)+(xx-x)/4<done {
            dc_pixel(e,n,mode,(xx-x) as usize,(yy-y) as usize,dc,c,first)
        }else{p[j]}
    })
}
proof fn dc_sample(c:Seq<i32>,k:int)
    requires c.len()==16,0<=k<16,forall|j:int|1<=j<16 ==> #[trigger] c[j]==0,
    ensures crate::vp8_transform::sample(c,k,false)==crate::vp8_transform::floor8(c[0] as int+4),
{
    assert(c[1]==0 && c[2]==0 && c[3]==0);
    assert(c[4]==0 && c[5]==0 && c[6]==0 && c[7]==0);
    assert(c[8]==0 && c[9]==0 && c[10]==0 && c[11]==0);
    assert(c[12]==0 && c[13]==0 && c[14]==0 && c[15]==0);
}
proof fn predicted_step(p:Seq<u8>,w:usize,h:usize,x:usize,y:usize,n:usize,e:Seq<u8>,dc:u8,mode:usize,modes:Seq<u8>,c:Seq<Seq<i32>>,first:usize,i:usize)
    requires ed::geometry(p,w,h,x,y,n),n==8 || n==16,mode<4,i<n*n/16,
        e.len()==33,modes.len()==16,c.len()==24,first+n*n/16<=24,
        forall|b:int,k:int|first<=b<first+n*n/16 && 1<=k<16 ==> #[trigger] c[b][k]==0,
        forall|b:int|0<=b<24 ==> #[trigger] c[b].len()==16,
    ensures step(predicted(p,w,x,y,n,e,dc,mode,c,first,i as int),w,x,y,n,false,mode,modes,e,dc,c,first,i)==predicted(p,w,x,y,n,e,dc,mode,c,first,i as int+1),
{
    let prev=predicted(p,w,x,y,n,e,dc,mode,c,first,i as int);
    let bx=x+i%(n/4)*4;let by=y+i/(n/4)*4;
    assert(x<=bx && bx+4<=x+n && y<=by && by+4<=y+n) by {
        if n==8 {assert(i<4 && i%2<2 && i/2<2);}else{assert(i<16 && i%4<4 && i/4<4);}
    }
    let pred=render::predictions(prev,w,bx as usize,by as usize,false,mode,e,dc,(i%(n/4)*4) as usize,(i/(n/4)*4) as usize);
    let delta=Seq::new(16,|k:int|crate::vp8_transform::sample(c[first+i],k,false));
    assert forall|k:int|0<=k<16 implies #[trigger] delta[k]==crate::vp8_transform::floor8(c[first+i][0] as int+4) by{dc_sample(c[first+i],k);}
    reveal(render::paint_values);
    assert(step(prev,w,x,y,n,false,mode,modes,e,dc,c,first,i)==render::paint_values(prev,w,bx as usize,by as usize,pred,delta,16));
    assert forall|j:int|0<=j<p.len() implies #[trigger] step(prev,w,x,y,n,false,mode,modes,e,dc,c,first,i)[j]==predicted(p,w,x,y,n,e,dc,mode,c,first,i as int+1)[j] by {
        let xx=j%(w as int);let yy=j/(w as int);
        if x<=xx<x+n && y<=yy<y+n {
            let col:int=(xx-x)/4;let row:int=(yy-y)/4;
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(xx-x,4);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(yy-y,4);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(row*(n/4)+col,(n as int)/4,row,col);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(i as int,(n as int)/4);
            assert(0<=col<(n as int)/4 && 0<=row<(n as int)/4) by {if n==8 {}else{}}
            if bx<=xx<bx+4 && by<=yy<by+4 {
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(xx-x,4,(i as int)%(n as int/4),xx-bx);
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(yy-y,4,(i as int)/(n as int/4),yy-by);
                assert(col==i%(n/4) && row==i/(n/4));
            }
            assert((bx<=xx<bx+4 && by<=yy<by+4)==(row*(n/4)+col==i));
            if row*(n/4)+col==i {
                let k=(yy-by)*4+xx-bx;
                assert(0<=k<16);
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(k,4,yy-by,xx-bx);
                assert(pred[k]==pr::large(e,mode,(xx-x) as usize,(yy-y) as usize,dc));
                assert(delta[k]==crate::vp8_transform::floor8(c[first+i][0] as int+4));
                assert(step(prev,w,x,y,n,false,mode,modes,e,dc,c,first,i)[j]==pr::clipped(pred[k] as int+delta[k] as int));
            }else{
                assert(step(prev,w,x,y,n,false,mode,modes,e,dc,c,first,i)[j]==prev[j]);
            }
        }else{
            assert(!(bx<=xx<bx+4 && by<=yy<by+4)) by {if n==8 {}else{}}
            assert(step(prev,w,x,y,n,false,mode,modes,e,dc,c,first,i)[j]==prev[j]);
        }
    }
    assert(step(prev,w,x,y,n,false,mode,modes,e,dc,c,first,i) =~= predicted(p,w,x,y,n,e,dc,mode,c,first,i as int+1));
}
proof fn predicted_finish(p:Seq<u8>,w:usize,h:usize,x:usize,y:usize,n:usize,e:Seq<u8>,dc:u8,mode:usize,modes:Seq<u8>,c:Seq<Seq<i32>>,first:usize,i:usize)
    requires ed::geometry(p,w,h,x,y,n),n==8 || n==16,mode<4,i<=n*n/16,
        e.len()==33,modes.len()==16,c.len()==24,first+n*n/16<=24,
        forall|b:int,k:int|first<=b<first+n*n/16 && 1<=k<16 ==> #[trigger] c[b][k]==0,
        forall|b:int|0<=b<24 ==> #[trigger] c[b].len()==16,
    ensures finish(predicted(p,w,x,y,n,e,dc,mode,c,first,i as int),w,x,y,n,false,mode,modes,e,dc,c,first,i,(n*n/16-i) as nat)==predicted(p,w,x,y,n,e,dc,mode,c,first,(n*n/16) as int),
    decreases n*n/16-i,
{
    reveal_with_fuel(finish,1);
    if i<n*n/16 {predicted_step(p,w,h,x,y,n,e,dc,mode,modes,c,first,i);predicted_finish(p,w,h,x,y,n,e,dc,mode,modes,c,first,(i+1) as usize);}
}
#[inline(always)]
fn coefficients_dc(shapes:&[u8;24],first:usize,count:usize) -> (r:bool)
    requires count<=16,first as int+count<=24,
    ensures r ==> forall|b:int|first<=b<first+count ==> #[trigger] shapes@[b]<=1,
{
    let mut i=0usize;
    while i<count
        invariant i<=count,count<=16,first as int+count<=24,
            forall|b:int|first<=b<first+i ==> #[trigger] shapes@[b]<=1,
        decreases count-i,
    {
        if shapes[first+i]>1 {return false;}
        i+=1;
    }
    true
}
#[inline(always)]
fn prediction_row(e:&[u8;33],n:usize,row:usize,mode:usize,dc:u8) -> (values:[u8;16])
    requires n==8 || n==16,row<n,mode<4,
    ensures forall|k:int|0<=k<n ==> #[trigger] values@[k]==pr::large(e@,mode,k as usize,row,dc),
{
    let mut top=[0u8;16];let (_,tail)=e.split_at(1);let (source,_)=tail.split_at(16);top.copy_from_slice(source);
    let values=if mode==0 {[dc;16]}
        else if mode==2 {top}
        else if mode==3 {[e[17+row];16]}
        else {verified_tiff_simd::clamp_add_sub16(top,[e[17+row];16],[e[0];16])};
    assert forall|k:int|0<=k<n implies #[trigger] values@[k]==pr::large(e@,mode,k as usize,row,dc) by {};
    values
}
#[inline(always)]
fn dc_value(v:i32) -> (r:i32)
    requires -32768<=v<=32767,
    ensures -4096<=r<=4096,r==crate::vp8_transform::floor8(v as int+4),
{crate::vp8_transform::div8(v as i64+4) as i32}
proof fn dc_row_position(n:usize,row:usize)
    requires n==8 || n==16,row<n,
    ensures (row/4)*(n/4)+(n/4)<=n*n/16,
{if n==8 {assert(row/4<2);}else{assert(row/4<4);}}
proof fn block_position(n:usize,i:usize)
    requires n==8 || n==16,i<n*n/16,
    ensures i%(n/4)*4<=12,i/(n/4)*4<=12,i%(n/4)*4+4<=n,i/(n/4)*4+4<=n,
{if n==8 {assert(i<4 && i%2<2 && i/2<2);}else{assert(i<16 && i%4<4 && i/4<4);}}
#[inline(always)]
fn prediction_dc_row(e:&[u8;33],n:usize,row:usize,mode:usize,dc:u8,c:&[[i32;16];24],first:usize) -> (r:[u8;16])
    requires n==8 || n==16,row<n,mode<4,first as int+n*n/16<=24,
        forall|b:int,k:int|0<=b<24 && 0<=k<16 ==> -32768<=#[trigger] c[b][k]<=32767,
    ensures forall|j:int|0<=j<n ==> #[trigger] r@[j]==dc_pixel(e@,n,mode,j as usize,row,dc,Seq::new(24,|b:int|c[b]@),first),
{
    let prediction=prediction_row(e,n,row,mode,dc);
    proof {dc_row_position(n,row);}
    let at=first+(row/4)*(n/4);
    let deltas=[dc_value(c[at][0]),dc_value(c[at+1][0]),if n==16 {dc_value(c[at+2][0])}else{0},if n==16 {dc_value(c[at+3][0])}else{0}];
    let r=verified_tiff_simd::add_quads16(prediction,deltas);
    assert forall|j:int|0<=j<n implies #[trigger] r@[j]==dc_pixel(e@,n,mode,j as usize,row,dc,Seq::new(24,|b:int|c[b]@),first) by {
        if j<4 {}else if j<8 {}else if j<12 {}else{}
    }
    r
}
proof fn same_dc_row(e:Seq<u8>,n:usize,mode:usize,x:int,row:usize,dc:u8,c:Seq<Seq<i32>>,first:usize)
    requires e.len()==33,n==8 || n==16,mode<4,0<=x<n,0<row<n,row%4!=0,
        mode==0 || mode==2 || e[17+row]==e[16+row],
    ensures dc_pixel(e,n,mode,x as usize,row,dc,c,first)==dc_pixel(e,n,mode,x as usize,(row-1) as usize,dc,c,first),
{
    quotient_remainder(row as int,4);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(row as int-1,4,(row as int)/4,(row as int)%4-1);
    assert((row as int-1)/4==(row as int)/4);
}
#[inline(always)]
fn prediction_dc(p:&mut[u8],w:usize,h:usize,x:usize,y:usize,n:usize,e:&[u8;33],dc:u8,mode:usize,c:&[[i32;16];24],first:usize)
    requires ed::geometry(old(p)@,w,h,x,y,n),n==8 || n==16,mode<4,first as int+n*n/16<=24,
        forall|b:int,k:int|0<=b<24 && 0<=k<16 ==> -32768<=#[trigger] c[b][k]<=32767,
    ensures final(p).len()==old(p).len(),final(p)@==predicted(old(p)@,w,x,y,n,e@,dc,mode,Seq::new(24,|b:int|c[b]@),first,(n*n/16) as int),
{
    let ghost before=p@;let mut row=0usize;let ghost cc=Seq::new(24,|b:int|c[b]@);let mut cached=[0u8;16];
    assert(w*h<=268435456) by(nonlinear_arith) requires w<=16384,h<=16384;
    while row<n
        invariant row<=n,ed::geometry(p@,w,h,x,y,n),before==old(p)@,p.len()==before.len(),n==8 || n==16,mode<4,w*h<=268435456,
            first as int+n*n/16<=24,cc==Seq::new(24,|b:int|c[b]@),
            row>0 ==> forall|j:int|0<=j<n ==> #[trigger] cached@[j]==dc_pixel(e@,n,mode,j as usize,(row-1) as usize,dc,cc,first),
            forall|b:int,k:int|0<=b<24 && 0<=k<16 ==> -32768<=#[trigger] c[b][k]<=32767,
            forall|j:int|0<=j<p.len() ==> #[trigger] p@[j]=={
                let xx=j%(w as int);let yy=j/(w as int);
                if x<=xx<x+n && y<=yy<y+row {dc_pixel(e@,n,mode,(xx-x) as usize,(yy-y) as usize,dc,cc,first)}else{before[j]}
            },
        decreases n-row,
    {
        let values=if row>0 && row%4!=0 && (mode==0 || mode==2 || e[17+row]==e[16+row]) {
            proof {assert forall|j:int|0<=j<n implies #[trigger] cached@[j]==dc_pixel(e@,n,mode,j as usize,row,dc,cc,first) by {
                same_dc_row(e@,n,mode,j,row,dc,cc,first);
            }}
            cached
        }else{prediction_dc_row(e,n,row,mode,dc,c,first)};
        cached=values;
        let ghost previous=p@;
        assert((y+row)*w+x+n<=p.len()) by(nonlinear_arith) requires y+row<h,x+n<=w,p.len()==w*h,w>0;
        let at=(y+row)*w+x;
        let (_,tail)=p.split_at_mut(at);let (line,_)=tail.split_at_mut(n);
        if n==16 {line.copy_from_slice(&values);}else{let (source,_)=values.split_at(8);line.copy_from_slice(source);}
        assert forall|j:int|0<=j<p.len() implies #[trigger] p@[j]=={
            let xx=j%(w as int);let yy=j/(w as int);
            if x<=xx<x+n && y<=yy<y+row+1 {dc_pixel(e@,n,mode,(xx-x) as usize,(yy-y) as usize,dc,cc,first)}else{before[j]}
        } by {
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(j,w as int);
            if at<=j<at+n {
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(j,w as int,y+row,j-at+x);
                assert(p@[j]==values@[j-at]);
            }else{
                assert(p@[j]==previous[j]);
                if x<=j%(w as int)<x+n && j/(w as int)==y+row {
                    assert(j==at+j%(w as int)-x) by(nonlinear_arith)
                        requires j==w*(j/(w as int))+j%(w as int),j/(w as int)==y+row,at==(y+row)*w+x;
                    assert(false);
                }
            }
        }
        row+=1;
    }
    assert forall|j:int|0<=j<p.len() implies #[trigger] p@[j]==predicted(before,w,x,y,n,e@,dc,mode,cc,first,(n*n/16) as int)[j] by {
        if x<=j%(w as int)<x+n && y<=j/(w as int)<y+n {
            let dx=j%(w as int)-x;let dy=j/(w as int)-y;
            assert(dx/4*(n as int/4)+dy/4<n*n/16) by(nonlinear_arith)
                requires n==8 || n==16,0<=dx<n,0<=dy<n;
            assert(dy/4*(n as int/4)+dx/4<n*n/16) by(nonlinear_arith)
                requires n==8 || n==16,0<=dx<n,0<=dy<n;
        }
    }
    assert(p@ =~= predicted(before,w,x,y,n,e@,dc,mode,cc,first,(n*n/16) as int));
}
#[inline(never)]
fn decode_blocks(p:&mut[u8],w:usize,h:usize,x:usize,y:usize,n:usize,small:bool,mode:usize,modes:&[u8;16],c:&[[i32;16];24],shapes:&[u8;24],first:usize,e:&[u8;33],dc:u8)
    requires ed::geometry(old(p)@,w,h,x,y,n),n==8 || n==16,first as int+n*n/16<=24,mode<4,
        small ==> n==16 && x%16==0 && y%16==0 && w%16==0,
        forall|j:int|0<=j<16 ==> #[trigger] modes@[j]<10,
        forall|j:int,k:int|0<=j<24 && 0<=k<16 ==> -32768<=#[trigger] c[j][k]<=32767,
        forall|b:int|0<=b<24 ==> #[trigger] shapes@[b]<=2,
        forall|b:int,k:int|0<=b<24 && 0<=k<16 && (shapes@[b]==0 || shapes@[b]==1 && k>0) ==> #[trigger] c[b][k]==0,
    ensures final(p).len()==old(p).len(),final(p)@==finish(old(p)@,w,x,y,n,small,mode,modes@,e@,dc,Seq::new(24,|j:int|c[j]@),first,0,(n*n/16) as nat),
{
    let ghost cc=Seq::new(24,|j:int|c[j]@);let ghost before=p@;
    let total=n*n/16;let row=n/4;let mut i=0usize;
    let ghost goal=finish(p@,w,x,y,n,small,mode,modes@,e@,dc,cc,first,0,total as nat);
    loop
        invariant i<=total,total==n*n/16,row==n/4,n==8 || n==16,first as int+total<=24,mode<4,
            ed::geometry(p@,w,h,x,y,n),before==old(p)@,p.len()==before.len(),
            small ==> n==16 && x%16==0 && y%16==0 && w%16==0,
            cc==Seq::new(24,|j:int|c[j]@),
            goal==finish(before,w,x,y,n,small,mode,modes@,e@,dc,cc,first,0,total as nat),
            goal==finish(p@,w,x,y,n,small,mode,modes@,e@,dc,cc,first,i,(total-i) as nat),
            forall|j:int|0<=j<16 ==> #[trigger] modes@[j]<10,
            forall|j:int,k:int|0<=j<24 && 0<=k<16 ==> -32768<=#[trigger] c[j][k]<=32767,
        forall|b:int|0<=b<24 ==> #[trigger] shapes@[b]<=2,
        forall|b:int,k:int|0<=b<24 && 0<=k<16 && (shapes@[b]==0 || shapes@[b]==1 && k>0) ==> #[trigger] c[b][k]==0,
        decreases total-i,
    {
        reveal_with_fuel(finish,1);if i==total{return;}
        let ox=i%row*4;let oy=i/row*4;let bx=x+ox;let by=y+oy;
        proof {block_position(n,i);}
        assert(ox<=12 && oy<=12 && ox+4<=n && oy+4<=n);
        if small{assert(bx%4==0 && by%4==0);}
        let m=if small{modes[i] as usize}else{mode};let ghost previous=p@;
        render::block(p,w,h,bx,by,small,m ,e,dc,ox,oy,&c[first+i],shapes[first+i]);
        assert(p@==step(previous,w,x,y,n,small,mode,modes@,e@,dc,cc,first,i));i=i+1;
    }
}
#[inline(always)]
pub(super) fn decode(p:&mut[u8],w:usize,h:usize,x:usize,y:usize,n:usize,small:bool,mode:usize,modes:&[u8;16],c:&[[i32;16];24],shapes:&[u8;24],first:usize)
    requires ed::geometry(old(p)@,w,h,x,y,n),n==8 || n==16,first as int+n*n/16<=24,mode<4,
        small ==> n==16 && x%16==0 && y%16==0 && w%16==0,
        forall|j:int|0<=j<16 ==> #[trigger] modes@[j]<10,
        forall|j:int,k:int|0<=j<24 && 0<=k<16 ==> -32768<=#[trigger] c[j][k]<=32767,
        forall|b:int|0<=b<24 ==> #[trigger] shapes@[b]<=2,
        forall|b:int,k:int|0<=b<24 && 0<=k<16 && (shapes@[b]==0 || shapes@[b]==1 && k>0) ==> #[trigger] c[b][k]==0,
    ensures final(p).len()==old(p).len(),final(p)@==decoded(old(p)@,w,x,y,n,small,mode,modes@,Seq::new(24,|j:int|c[j]@),first),
{
    let e=ed::large(p,w,h,x,y,n);assert(e@ =~= edges(p@,w,x,y,n));
    let dc=pr::average(&e,n,y>0,x>0);let ghost cc=Seq::new(24,|j:int|c[j]@);let ghost before=p@;
    let total=n*n/16;let row=n/4;let mut i=0usize;
    if !small && coefficients_dc(shapes,first,total) {
        proof {
            assert forall|b:int,k:int|first<=b<first+total && 1<=k<16 implies #[trigger] cc[b][k]==0 by {};
            assert forall|b:int|0<=b<24 implies #[trigger] cc[b].len()==16 by {};
            assert(predicted(before,w,x,y,n,e@,dc,mode,cc,first,0) =~= before);
            predicted_finish(before,w,h,x,y,n,e@,dc,mode,modes@,cc,first,0);
        }
        prediction_dc(p,w,h,x,y,n,&e,dc,mode,c,first);
        return;
    }
    decode_blocks(p,w,h,x,y,n,small,mode,modes,c,shapes,first,&e,dc);
}
}
