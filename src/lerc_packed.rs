//! Direct typed rows for dense single-depth LERC blocks. All other encodings
//! retain the ordinary word decoder. The ghost word raster is the same model.
use super::*;
use crate::{lerc_header::Header,lerc_image::{self as image,Position},lerc_block as block,
    lerc_samples as sample,lerc_numeric as num,lerc_mask as mask,native_samples as ns,float64 as fp};
verus! {
#[verifier::opaque]
pub(super) open spec fn byte(v:u64,n:usize,le:bool,b:int) -> u8 {fp::digit(v as int,if le{b}else{n as int-1-b})}
pub(super) open spec fn done(h:Header,p:Position,i:int) -> bool {
    let rows=if h.height as int-p.y<h.block{h.height as int-p.y}else{h.block as int};
    i/(h.width as int)<p.y || (i/(h.width as int)<p.y as int+rows && i%(h.width as int)<p.x)
}
pub(super) open spec fn rectangle(h:Header,t:block::Tile,rows:usize,i:int) -> bool {
    t.y<=i/(h.width as int)<t.y as int+rows && t.x<=i%(h.width as int)<t.x as int+t.w
}
pub(super) open spec fn prefix(h:Header,t:block::Tile,row:usize,col:usize,i:int) -> bool {
    rectangle(h,t,row,i) || (i/(h.width as int)==t.y as int+row && t.x<=i%(h.width as int)<t.x as int+col)
}
proof fn prefix_four(h:Header,t:block::Tile,row:usize,col:usize,i:int)
    requires t.valid(h),row<t.h,col as int+4<=t.w,0<=i<h.width as int*h.height,
    ensures prefix(h,t,if col as int+4==t.w{(row+1) as usize}else{row},if col as int+4==t.w{0usize}else{(col+4) as usize},i) && !prefix(h,t,row,col,i) ==>
        (t.y as int+row)*h.width+t.x+col<=i<(t.y as int+row)*h.width+t.x+col+4,
{
    let y=i/(h.width as int);let x=i%(h.width as int);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(i,h.width as int);
    if prefix(h,t,if col as int+4==t.w{(row+1) as usize}else{row},if col as int+4==t.w{0usize}else{(col+4) as usize},i) && !prefix(h,t,row,col,i) {
        assert(y==t.y as int+row && t.x as int+col<=x<t.x as int+col+4);
        assert((t.y as int+row)*h.width+t.x+col<=i<(t.y as int+row)*h.width+t.x+col+4) by(nonlinear_arith)
            requires i==h.width as int*y+x,y==t.y as int+row,t.x as int+col<=x<t.x as int+col+4;
    }
}
proof fn advance_done(h:Header,p:Position,i:int)
    requires p.valid(h),h.depth==1,p.y<h.height,0<=i<h.width as int*h.height,
    ensures done(h,p.next(h),i)==(done(h,p,i) || rectangle(h,p.tile(h),p.tile(h).h,i)),
{
    let t=p.tile(h);let y=i/(h.width as int);let x=i%(h.width as int);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(i,h.width as int);
    assert(y<h.height) by(nonlinear_arith) requires i<h.width as int*h.height,i==y*h.width+x,x>=0,h.width>0;
    assert(0<=y<h.height && 0<=x<h.width);
    if p.x as int+t.w<h.width {}else{assert(p.x as int+t.w==h.width);}
}
#[inline(always)]
fn store_line<const N:usize,const WIDTH:usize>(values:&[u64],le:bool,out:&mut[u8])
    requires N==2 || N==4 || N==8,values.len()<=16,WIDTH==0 || WIDTH==values.len(),values.len() as int*N==old(out).len(),
    ensures final(out).len()==old(out).len(),
        forall|i:int,b:int|0<=i<values.len() && 0<=b<N ==> final(out)@[i*N+b]==#[trigger] byte(values@[i],N,le,b),
{
    let n=if WIDTH==0{values.len()}else{WIDTH};let mut i=0usize;
    while i<n
        invariant n==values.len(),n<=16,N==2 || N==4 || N==8,i<=n,out.len()==old(out).len(),n as int*N==out.len(),
            forall|j:int,b:int|0<=j<i && 0<=b<N ==> out@[j*N+b]==#[trigger] byte(values@[j],N,le,b),
        decreases n-i,
    {
        assert(i as int*N+N<=out.len()) by(nonlinear_arith) requires i<n,N>0,n as int*N==out.len();
        let ghost previous=out@;let bits=values[i];
        ns::store(out,i*N,N,le,bits);
        assert forall|j:int,b:int|0<=j<=i && 0<=b<N implies out@[j*N+b]==#[trigger] byte(values@[j],N,le,b) by {
            reveal(byte);
            if j==i {assert(out@[i as int*N+b]==fp::digit(bits as int,if le{b}else{N as int-1-b}));}
            else {
                assert(0<=j*N+b<i as int*N<out.len()) by(nonlinear_arith) requires 0<=j<i,0<=b<N,N>0,i<n,n as int*N==out.len();
                assert(out@[j*N+b]==previous[j*N+b]);assert(previous[j*N+b]==byte(values@[j],N,le,b));
            }
        }
        i+=1;
    }
}
#[inline(always)]
fn store_row<const N:usize,const WIDTH:usize>(values:&[u64;256],start:usize,n:usize,base:usize,le:bool,out:&mut[u8])
    requires WIDTH==0 || WIDTH==n,N==2 || N==4 || N==8,n<=16,start as int+n<=256,(base as int+n)*N<=old(out).len(),
    ensures final(out).len()==old(out).len(),
        forall|i:int,b:int|0<=i<n && 0<=b<N ==> final(out)@[(base as int+i)*N+b]==#[trigger] byte(values@[start as int+i],N,le,b),
        forall|i:int|0<=i<old(out).len() && !(base as int*N<=i<(base as int+n)*N) ==> final(out)@[i]==old(out)@[i],
{
    assert(base as int*N<=(base as int+n)*N<=out.len()) by(nonlinear_arith) requires N>0,(base as int+n)*N<=out.len(),n>=0;
    let source=&values[start..start+n];
    let ghost mut rendered=Seq::<u8>::empty();
    {
        let destination=&mut out[base*N..(base+n)*N];
        assert(destination.len()==n as int*N) by(nonlinear_arith) requires destination.len()==(base as int+n)*N-base as int*N;
        store_line::<N,WIDTH>(source,le,destination);
        proof {
            rendered=destination@;
            assert forall|i:int,b:int|0<=i<n && 0<=b<N implies rendered[i*N+b]==#[trigger] byte(values@[start as int+i],N,le,b) by {assert(source@[i]==values@[start as int+i]);}
        }
    }
    assert(out@.subrange((base as int*N) as int,((base as int+n)*N) as int)==rendered);
    assert forall|i:int,b:int|0<=i<n && 0<=b<N implies out@[(base as int+i)*N+b]==#[trigger] byte(values@[start as int+i],N,le,b) by {
        assert((base as int+i)*N+b==base as int*N+(i*N+b)) by(nonlinear_arith);
    }
}
#[verifier::opaque]
pub(super) open spec fn model(s:Seq<u8>,h:Header,maximum:Seq<u64>,start:usize) -> Option<block::ResultModel> {
    image::tiles(s,h,Seq::new(((h.width as int*h.height+7)/8) as nat,|i:int|255u8),maximum,Position{x:0,y:0,d:0},start,Seq::new((h.width as int*h.height) as nat,|i:int|0u64),(h.width as int*h.height) as nat)
}
pub(super) fn decode<const N:usize,const K:usize,const LE:bool>(s:&[u8],h:Header,maximum:&[u64;64],start:usize,out:&mut[u8]) -> (r:Option<usize>)
    requires h.invariant(),h.depth==1,K==h.kind,N==2 || N==4 || N==8,N==num::type_size(h.kind),start<=s.len(),
        h.width as int*h.height*N<=old(out).len(),
    ensures final(out).len()==old(out).len(),
        r.is_some() ==> model(s@,h,maximum@,start).is_some(),
        r.is_some() ==> r.unwrap()==model(s@,h,maximum@,start).unwrap().at,
        r.is_some() ==> forall|i:int,b:int|0<=i<h.width as int*h.height && 0<=b<N ==> final(out)@[i*N+b]==#[trigger] byte(model(s@,h,maximum@,start).unwrap().data[i],N,LE,b),
        forall|i:int|h.width as int*h.height*N<=i<old(out).len() ==> final(out)@[i]==old(out)@[i],
{
    let le=LE;
    reveal(model);
    let pixels=h.width*h.height;
    let ghost valid=Seq::new(((h.width as int*h.height+7)/8) as nat,|i:int|255u8);
    assert forall|i:int|0<=i<pixels implies mask::valid(valid,i) by {assert(valid[i/8]==255);}
    let ghost initial=Seq::new(pixels as nat,|i:int|0u64);
    let ghost mut words=initial;
    let mut q=crate::lerc_bits::Array{at:0,n:0,data:[0u32;256]};let mut values=[0u64;256];
    let mut p=Position{x:0,y:0,d:0};let mut at=start;let mut fuel=pixels;
    let ghost goal=image::tiles(s@,h,valid,maximum@,p,start,initial,pixels as nat);
    loop
        invariant le==LE,h.invariant(),h.depth==1,K==h.kind,N==2 || N==4 || N==8,N==num::type_size(h.kind),p.valid(h),p.d==0,
            pixels==h.width as int*h.height,words.len()==pixels,valid==Seq::new(((h.width as int*h.height+7)/8) as nat,|i:int|255u8),
            forall|i:int|0<=i<pixels ==> mask::valid(valid,i),start<=at<=s.len(),out.len()==old(out).len(),pixels as int*N<=out.len(),
            forall|i:int,b:int|0<=i<pixels && 0<=b<N && done(h,p,i) ==> out@[i*N+b]==#[trigger] byte(words[i],N,le,b),
            goal==image::tiles(s@,h,valid,maximum@,Position{x:0,y:0,d:0},start,initial,pixels as nat),
            goal==model(s@,h,maximum@,start),
            goal==image::tiles(s@,h,valid,maximum@,p,at,words,fuel as nat),
            forall|i:int|pixels as int*N<=i<out.len() ==> out@[i]==old(out)@[i],
        decreases fuel,
    {
        reveal_with_fuel(image::tiles,1);
        if p.y==h.height{
            assert forall|i:int,b:int|0<=i<pixels && 0<=b<N implies out@[i*N+b]==#[trigger] byte(words[i],N,le,b) by {
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod(i,h.width as int);
                assert(i/(h.width as int)<h.height) by(nonlinear_arith) requires i==i/(h.width as int)*h.width+i%(h.width as int),i%(h.width as int)>=0,i<pixels,pixels==h.width as int*h.height,h.width>0;
            }
            return Some(at);
        }
        if fuel==0{return None;}
        let tile=p.current(h);
        let mode=match block::read_mode(s,at,h,tile,&mut q){Ok(m)=>m,Err(_)=>return None};
        assert(tile.w*tile.h<=256) by(nonlinear_arith) requires tile.w<=16,tile.h<=16;
        if mode.flag==1 && tile.w%4==0 {
            if q.n!=tile.w*tile.h{return None;}
            let ghost original=words;
            let ghost block_goal=block::finish(s@,h,tile,mode,q.data@.take(q.n as int),valid,maximum@[0],0,mode.at,0,words,256);
            let mut k=0usize;let mut row=0usize;let mut col=0usize;
            while k<q.n
                invariant le==LE,h.invariant(),h.depth==1,K==h.kind,N==2 || N==4 || N==8,N==num::type_size(h.kind),p.valid(h),p.d==0,p.y<h.height,tile==p.tile(h),tile.valid(h),fuel>0,
                    mode.flag==1,mode.at<=s.len(),q.n==tile.w as int*tile.h,q.n<=256,tile.w%4==0,col%4==0,
                    row<=tile.h,col<tile.w,k==row as int*tile.w+col,k<=q.n,
                    pixels==h.width as int*h.height,words.len()==pixels,original.len()==pixels,
                    forall|i:int|0<=i<pixels ==> mask::valid(valid,i),out.len()==old(out).len(),pixels as int*N<=out.len(),
                    forall|i:int,b:int|0<=i<pixels && 0<=b<N && (done(h,p,i) || prefix(h,tile,row,col,i)) ==> out@[i*N+b]==#[trigger] byte(words[i],N,le,b),
                    block_goal==block::finish(s@,h,tile,mode,q.data@.take(q.n as int),valid,maximum@[0],0,mode.at,0,original,256),
                    block_goal==block::finish(s@,h,tile,mode,q.data@.take(q.n as int),valid,maximum@[0],k,mode.at,k,words,(256-k) as nat),
                    goal==if block_goal.is_none(){None}else{image::tiles(s@,h,valid,maximum@,p.next(h),block_goal.unwrap().at,block_goal.unwrap().data,(fuel-1) as nat)},
                    forall|i:int|pixels as int*N<=i<out.len() ==> out@[i]==old(out)@[i],
                decreases q.n-k,
            {
                assert(row<tile.h) by(nonlinear_arith) requires k<q.n,q.n==tile.w as int*tile.h,k==row as int*tile.w+col,col>=0,tile.w>0;
                assert(col+4<=tile.w);
                assert(k as int+4<=q.n) by(nonlinear_arith) requires row<tile.h,col+4<=tile.w,k==row as int*tile.w+col,q.n==tile.w as int*tile.h,tile.w>0;
                let codes=&q.data[k..k+4];
                let v=match block::four_fast(h.error,mode.offset,maximum[0],[codes[0],codes[1],codes[2],codes[3]],K){Some(v)=>v,None=>return None};
                let (_,base)=block::target_xy(h,tile,row,col);
                proof {vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(row as int*tile.w+col,tile.w as int,row as int,col as int);}
                assert(base as int==(tile.y as int+row)*h.width+tile.x+col);
                assert(base as int+4<=pixels) by(nonlinear_arith) requires tile.y+row<h.height,tile.x+col+4<=h.width,base as int==(tile.y as int+row)*h.width+tile.x+col,pixels==h.width as int*h.height;
                assert((base as int+4)*N<=out.len()) by(nonlinear_arith) requires base as int+4<=pixels,pixels as int*N<=out.len(),N>0;
                assert(base as int*N<=(base as int+4)*N<=usize::MAX) by(nonlinear_arith) requires N>0,(base as int+4)*N<=out.len(),out.len()<=usize::MAX;
                let ghost previous_out=out@;let ghost previous_words=words;
                let ghost mut rendered=Seq::<u8>::empty();
                {
                    let dest=&mut out[base*N..(base+4)*N];
                    assert(dest.len()==4*N) by(nonlinear_arith) requires dest.len()==(base as int+4)*N-base as int*N;
                    store_line::<N,4>(&v,le,dest);
                    proof {
                        rendered=dest@;
                        assert forall|j:int,b:int|0<=j<4 && 0<=b<N implies rendered[j*N+b]==#[trigger] byte(v@[j],N,le,b) by {}
                    }
                }
                assert(out@.subrange((base as int*N) as int,((base as int+4)*N) as int)==rendered);
                assert(rendered.len()==4*N);
                proof {
                    words=Seq::new(pixels as nat,|i:int|if base<=i<base as int+4{v@[i-base]}else{previous_words[i]});
                    block::quantized_span(s@,h,tile,mode,q.data@.take(q.n as int),valid,maximum@[0],v,row,col,0,previous_words,words);
                }
                let next_col=if col+4==tile.w{0usize}else{col+4};let next_row=if col+4==tile.w{row+1}else{row};
                assert forall|i:int,b:int|0<=i<pixels && 0<=b<N && (done(h,p,i) || prefix(h,tile,next_row,next_col,i)) implies out@[i*N+b]==#[trigger] byte(words[i],N,le,b) by {
                    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(i,h.width as int);
                    if base<=i<base as int+4 {
                        assert((base as int+(i-base))*N+b==i*N+b) by(nonlinear_arith);
                        assert(base as int*N+((i-base)*N+b)==i*N+b) by(nonlinear_arith);
                        assert(0<=(i-base)*N+b<rendered.len()) by(nonlinear_arith)
                            requires 0<=i-base<4,0<=b<N,N>0,rendered.len()==4*N;
                        assert(out@[i*N+b]==rendered[(i-base)*N+b]);
                        assert(out@[i*N+b]==byte(v@[i-base],N,le,b));
                    }else{
                        prefix_four(h,tile,row,col,i);
                        assert(done(h,p,i) || prefix(h,tile,row,col,i));
                        assert(0<=i*N+b<out.len()) by(nonlinear_arith) requires 0<=i<pixels,0<=b<N,N>0,pixels as int*N<=out.len();
                        assert(i*N+b<base as int*N || i*N+b>=(base as int+4)*N) by(nonlinear_arith) requires N>0,0<=b<N,i<base || i>=base as int+4;
                        assert(out@[i*N+b]==previous_out[i*N+b]);assert(words[i]==previous_words[i]);
                    }
                }
                assert forall|i:int|pixels as int*N<=i<out.len() implies out@[i]==old(out)@[i] by {
                    assert((base as int+4)*N<=pixels as int*N) by(nonlinear_arith) requires base as int+4<=pixels,N>0;
                    assert(out@[i]==previous_out[i]);
                }
                if col+4==tile.w {assert(next_row as int*tile.w+next_col==k as int+4) by(nonlinear_arith) requires next_row as int==row as int+1,next_col==0,k==row as int*tile.w+col,col as int+4==tile.w;}
                else {assert(next_row as int*tile.w+next_col==k as int+4) by(nonlinear_arith) requires next_row==row,next_col as int==col as int+4,k==row as int*tile.w+col;}
                k+=4;col=next_col;row=next_row;
            }
            reveal_with_fuel(block::finish,1);
            assert(block_goal==Some(block::ResultModel{at:mode.at,data:words}));
            assert(row==tile.h && col==0) by(nonlinear_arith) requires k==q.n,k==row as int*tile.w+col,q.n==tile.w as int*tile.h,row<=tile.h,0<=col<tile.w,tile.w>0;
            let next=p.advance(h);
            assert forall|i:int,b:int|0<=i<pixels && 0<=b<N && done(h,next,i) implies out@[i*N+b]==#[trigger] byte(words[i],N,le,b) by {advance_done(h,p,i);}
            p=next;at=mode.at;fuel-=1;
            continue;
        }
        let end=match block::prepare_staged::<K>(s,h,tile,mode,&q,maximum[0],&mut values){Some(end)=>end,None=>return None};
        if mode.flag!=1 {assert(q.data@.take(q.n as int) =~= Seq::<u32>::empty());}
        let ghost before_words=words;
        let ghost block_goal=block::finish(s@,h,tile,mode,q.data@.take(q.n as int),valid,maximum@[0],0,mode.at,0,words,256);
        let mut row=0usize;
        while row<tile.h
            invariant le==LE,h.invariant(),h.depth==1,N==2 || N==4 || N==8,N==num::type_size(h.kind),p.valid(h),p.d==0,p.y<h.height,tile==p.tile(h),tile.valid(h),
                row<=tile.h,tile.w*tile.h<=256,q.n<=256,mode.flag<4,mode.at<=end<=s.len(),fuel>0,
                mode.flag!=1 ==> q.data@.take(q.n as int)==Seq::<u32>::empty(),
                end==block::staged_at(h,mode,tile.w as int*tile.h),mode.flag==1 ==> q.n==tile.w as int*tile.h,
                mode.flag==0 ==> mode.at as int+num::type_size(h.kind)*tile.w*tile.h<=s.len(),
                block::staged(s@,h,tile,mode,q.data@.take(q.n as int),maximum@[0],values@),
                pixels==h.width as int*h.height,words.len()==pixels,before_words.len()==pixels,
                forall|i:int|0<=i<pixels ==> mask::valid(valid,i),out.len()==old(out).len(),pixels as int*N<=out.len(),
                forall|i:int,b:int|0<=i<pixels && 0<=b<N && (done(h,p,i) || rectangle(h,tile,row,i)) ==> out@[i*N+b]==#[trigger] byte(words[i],N,le,b),
                goal==image::tiles(s@,h,valid,maximum@,p,at,before_words,fuel as nat),
                goal==if block_goal.is_none(){None}else{image::tiles(s@,h,valid,maximum@,p.next(h),block_goal.unwrap().at,block_goal.unwrap().data,(fuel-1) as nat)},
                block_goal==block::finish(s@,h,tile,mode,q.data@.take(q.n as int),valid,maximum@[0],0,mode.at,0,before_words,256),
                block_goal==block::finish(s@,h,tile,mode,q.data@.take(q.n as int),valid,maximum@[0],(row*tile.w) as usize,block::staged_at(h,mode,row as int*tile.w),block::staged_q(mode,row as int*tile.w),words,(256-row*tile.w) as nat),
                forall|i:int|pixels as int*N<=i<out.len() ==> out@[i]==old(out)@[i],
            decreases tile.h-row,
        {
            assert(row as int*tile.w+tile.w<=tile.w as int*tile.h<=256) by(nonlinear_arith) requires 0<=row<tile.h,tile.w>0,tile.w as int*tile.h<=256;
            let first=row*tile.w;let (_,base)=block::target_xy(h,tile,row,0);
            proof {vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(first as int,tile.w as int,row as int,0);}
            assert(base as int==(tile.y as int+row)*h.width+tile.x);
            assert(base as int+tile.w<=pixels) by(nonlinear_arith) requires base as int==(tile.y as int+row)*h.width+tile.x,tile.y+row<h.height,tile.x+tile.w<=h.width,pixels==h.width as int*h.height;
            assert((base as int+tile.w)*N<=out.len()) by(nonlinear_arith) requires base as int+tile.w<=pixels,pixels as int*N<=out.len(),N>0;
            let ghost previous_out=out@;let ghost previous_words=words;
            if tile.w==8 {store_row::<N,8>(&values,first,tile.w,base,le,out);}
            else if tile.w==16 {store_row::<N,16>(&values,first,tile.w,base,le,out);}
            else {store_row::<N,0>(&values,first,tile.w,base,le,out);}
            proof {
                words=Seq::new(pixels as nat,|i:int|if base<=i<base as int+tile.w{values[first as int+i-base]}else{previous_words[i]});
                block::staged_row(s@,h,tile,mode,q.data@.take(q.n as int),valid,maximum@[0],values@,row,0,previous_words,words);
            }
            assert forall|i:int,b:int|0<=i<pixels && 0<=b<N && (done(h,p,i) || rectangle(h,tile,(row+1) as usize,i)) implies out@[i*N+b]==#[trigger] byte(words[i],N,le,b) by {
                if base<=i<base as int+tile.w {
                    assert((base as int+(i-base))*N+b==i*N+b) by(nonlinear_arith);
                    assert(out@[(base as int+(i-base))*N+b]==byte(values[first as int+(i-base)],N,le,b));
                }
                else {
                    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(i,h.width as int);
                    assert(i==i/(h.width as int)*h.width+i%(h.width as int)) by(nonlinear_arith)
                        requires i==h.width as int*(i/(h.width as int))+i%(h.width as int);
                    if rectangle(h,tile,(row+1) as usize,i) && !rectangle(h,tile,row,i) {
                        assert(i/(h.width as int)==tile.y as int+row);
                        assert(base<=i<base as int+tile.w) by(nonlinear_arith)
                            requires i==i/(h.width as int)*h.width+i%(h.width as int),i/(h.width as int)==tile.y as int+row,tile.x<=i%(h.width as int)<tile.x as int+tile.w,base as int==(tile.y as int+row)*h.width+tile.x;
                    }
                    assert(done(h,p,i) || rectangle(h,tile,row,i));
                    assert(i*N+b<base as int*N || i*N+b>=(base as int+tile.w)*N) by(nonlinear_arith) requires N>0,0<=b<N,i<base || i>=base as int+tile.w;
                    assert(0<=i*N+b<out.len()) by(nonlinear_arith) requires 0<=i<pixels,0<=b<N,N>0,pixels as int*N<=out.len();
                    assert(out@[i*N+b]==previous_out[i*N+b]);assert(words[i]==previous_words[i]);
                }
            }
            assert forall|k:int|pixels as int*N<=k<out.len() implies out@[k]==old(out)@[k] by {
                assert((base as int+tile.w)*N<=pixels as int*N) by(nonlinear_arith) requires base as int+tile.w<=pixels,N>0;
                assert(out@[k]==previous_out[k]);
            }
            row+=1;
        }
        assert(row as int*tile.w==tile.w as int*tile.h) by(nonlinear_arith) requires row==tile.h;
        reveal_with_fuel(block::finish,1);
        assert(block_goal==Some(block::ResultModel{at:end,data:words}));
        let next=p.advance(h);
        assert forall|i:int,b:int|0<=i<pixels && 0<=b<N && done(h,next,i) implies out@[i*N+b]==#[trigger] byte(words[i],N,le,b) by {advance_done(h,p,i);}
        p=next;at=end;fuel-=1;
    }
}
}
