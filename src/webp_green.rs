//! A byte-plane refinement of VP8L for WebP transparency. The shadow RGBA
//! history in the proof is erased. Literals still consume every Huffman symbol.
use super::*;
use crate::deflate_bits::Bits;
use crate::webp as wp;
use crate::webp_container::{Config,Group};
use crate::webp_inverse as inv;
use crate::webp_pixels::{self as pix,Pixel};
use crate::webp_transforms::Transform;
use crate::webp_token::{read_token,Token};

verus! {
pub(super) open spec fn projects(bytes:Seq<u8>,pixels:Seq<Pixel>,n:int) -> bool {
    0<=n<=bytes.len() && n<=pixels.len() &&
    forall|i:int|0<=i<n ==> bytes[i]==#[trigger] pixels[i]@[1]
}

spec fn copied(v:wp::State,values:Seq<Pixel>,n:nat) -> wp::State {
    wp::State {pixels:v.pixels+values.take(n as int),left:(v.left-n) as usize,..v}
}
proof fn copy_run(s:Seq<u8>,c:Config,g:Seq<crate::webp_container::GroupModel>,total:int,v:wp::State,values:Seq<Pixel>,n:nat,fuel:nat)
    requires g.len()>0,c.cache==0,0<v.dist<=v.pixels.len(),
        n<=values.len()<=v.left<=total-v.pixels.len(),values.len()<=v.dist,n<=fuel,v.pixels.len()+fuel==total,
        forall|j:int|0<=j<values.len() ==> #[trigger] values[j]==v.pixels[v.pixels.len()-v.dist+j],
    ensures pix::finish(s,c,g,Seq::empty(),0,total,v,fuel)==pix::finish(s,c,g,Seq::empty(),0,total,copied(v,values,n),(fuel-n) as nat),
    decreases n,
{
    if n==0 {assert(values.take(0) =~= Seq::<Pixel>::empty());assert(copied(v,values,0)==v);}
    else{
        copy_run(s,c,g,total,v,values,(n-1) as nat,fuel);
        let before=copied(v,values,(n-1) as nat);
        reveal_with_fuel(pix::finish,1);reveal(wp::step);
        assert(before.pixels[before.pixels.len()-v.dist]==values[n-1]);
        assert(values.take(n as int) =~= values.take(n as int-1).push(values[n-1]));
        assert(wp::step(s,c,g[0],total,before)==Some(copied(v,values,n)));
    }
}
/// Single-group, cache-free VP8L. Distances are checked by the same token
/// reader as the four-channel path. Overlapping copies read the emitted prefix.
#[verifier::loop_isolation(false)]
pub(super) fn decode(s:&[u8],c:Config,groups:&[Group],out:&mut[u8]) -> (r:Result<Bits,Error>)
    requires c.valid(s@),c.cache==0,groups.len()==1,groups@[0].valid(),old(out).len()>=c.w as int*c.h,
    ensures final(out).len()==old(out).len(),
        ({
            let count=c.w as int*c.h;
            let decoded=pix::finish(s@,c,pix::groups(groups@),Seq::empty(),0,count,wp::initial(c.bits.pos()),count as nat);
            r.is_ok()==decoded.is_some() && (r.is_ok() ==> r.unwrap().valid(s@) &&
                r.unwrap().end==c.bits.end && r.unwrap().pos()==decoded.unwrap().pos &&
                decoded.unwrap().pixels.len()==count && projects(final(out)@,decoded.unwrap().pixels,count))
        }),
        forall|i:int|c.w as int*c.h<=i<old(out).len() ==> final(out)@[i]==old(out)@[i],
{
    assert(c.w*c.h<=268435456) by(nonlinear_arith) requires c.w<=16384,c.h<=16384;
    let count=c.w*c.h;
    let mut bits=c.bits;let mut pos=0usize;let mut left=0usize;let mut distance=0usize;
    let ghost mut state=wp::initial(bits.pos());
    let ghost goal=pix::finish(s@,c,pix::groups(groups@),Seq::empty(),0,count as int,state,count as nat);
    while pos<count
        invariant pos<=count,count==c.w as int*c.h,count<=out.len(),out.len()==old(out).len(),
            bits.valid(s@),bits.end==c.bits.end,state.pos==bits.pos(),state.left==left,state.dist==distance,
            state.pixels.len()==pos,projects(out@,state.pixels,pos as int),
            left>0 ==> 0<distance<=pos && left<=count-pos,
            goal==pix::finish(s@,c,pix::groups(groups@),Seq::empty(),0,count as int,state,(count-pos) as nat),
            forall|i:int|count<=i<out.len() ==> out@[i]==old(out)@[i],
        decreases count-pos,
    {
        if left>0 && distance==1 {
            let n=left;let start=pos;let value=out[pos-1];let ghost p=state.pixels.last();
            proof {pix::constant_run(s@,c,pix::groups(groups@),Seq::empty(),count as int,state,p,n as nat,(count-pos) as nat);}
            let (_,tail)=out.split_at_mut(start);let (span,_)=tail.split_at_mut(n);
            let mut i=0usize;
            while i<n
                invariant i<=n,span.len()==n,forall|j:int|0<=j<i ==> #[trigger] span@[j]==value,
                decreases n-i,
            {span[i]=value;i+=1;}
            proof {state=pix::repeated(state,p,0,n as nat);}
            pos+=n;left=0;
            assert(projects(out@,state.pixels,pos as int));
            continue;
        }
        if left>0 {
            let n=left.min(distance);let start=pos;let ghost previous=out@;
            let ghost values=state.pixels.subrange((pos-distance) as int,(pos-distance+n) as int);
            assert forall|j:int|0<=j<n implies #[trigger] values[j]==state.pixels[state.pixels.len()-distance+j] by {};
            proof {copy_run(s@,c,pix::groups(groups@),count as int,state,values,n as nat,(count-pos) as nat);}
            let (prefix,tail)=out.split_at_mut(start);let (span,_)=tail.split_at_mut(n);
            let (_,source)=prefix.split_at(start-distance);let (source,_)=source.split_at(n);span.copy_from_slice(source);
            assert forall|j:int|0<=j<n implies #[trigger] out@[start+j]==values[j]@[1] by {assert(previous[start-distance+j]==values[j]@[1]);}
            proof {state=copied(state,values,n as nat);}
            pos+=n;left-=n;
            assert(projects(out@,state.pixels,pos as int));
            continue;
        }
        reveal_with_fuel(pix::finish,1);reveal(wp::step);
        let token=if left!=0 {
            Token {kind:1,len:left,dist:distance,key:0,rgba:[0u8;4]}
        }else{read_token(s,&mut bits,&groups[0],c.w,0,pos,count-pos)?};
        assert(token.kind!=2);
        let value=if token.kind==0 {token.rgba[1]}else{out[pos-token.dist]};
        assert(wp::step(s@,c,groups@[0].model(),count as int,state).is_some());
        let ghost next=wp::step(s@,c,groups@[0].model(),count as int,state).unwrap();
        assert(next.pixels[pos as int]@[1]==value);
        out[pos]=value;
        assert(projects(out@,next.pixels,(pos+1) as int));
        pos+=1;left=token.len-1;distance=token.dist;
        proof {state=next;}
    }
    reveal_with_fuel(pix::finish,1);
    if left!=0 {return Err(Error::Invalid);}
    Ok(bits)
}

// Predictor 11 chooses a neighbor by comparing distances in all four channels.
pub(super) open spec fn independent(data:Seq<Pixel>) -> bool {
    forall|i:int|0<=i<data.len() ==> #[trigger] data[i]@[1]%16!=11
}
pub(super) fn independent_modes(data:&[Pixel]) -> (yes:bool)
    ensures yes==independent(data@),
{
    let mut i=0usize;
    while i<data.len()
        invariant i<=data.len(),forall|j:int|0<=j<i ==> #[trigger] data@[j]@[1]%16!=11,
        decreases data.len()-i,
    {
        if data[i][1]%16==11 {return false;}
        i+=1;
    }
    true
}

/// VP8L packs 1, 2, 4 or 8 palette indices into the green byte, low bits first.
#[inline(always)]
fn palette_entry(byte:u8,x:usize,packing:usize) -> (entry:usize)
    requires packing<=3,
    ensures ({
        let per=pix::tile_size(packing) as int;let bits=8int/per;
        let shift=(x as int%per)*bits;
        entry==(byte as int/power2(shift))%(if bits==8{256int}else{power2(bits)})
    }),
{
    assert(x&1usize<=1 && x&3usize<=3 && x&7usize<=7) by(bit_vector);
    let shift=match packing {0=>0usize,1=>(x&1)*4,2=>(x&3)*2,_=>x&7};
    let mask=match packing {0=>255u8,1=>15,2=>3,_=>1};
    let entry=((byte>>shift)&mask) as usize;
    let per=pix::size(packing);let bits=8/per;let place=(x%per)*bits;
    assert(shift==place) by(bit_vector)
        requires packing<=3,per==(if packing==0{1usize}else if packing==1{2}else if packing==2{4}else{8}),
            bits==8usize/per,place==(x%per)*bits,
            shift==(if packing==0{0usize}else if packing==1{((x&1usize)*4) as usize}else if packing==2{((x&3usize)*2) as usize}else{x&7usize});
    let ghost divisor=power2(shift as int);
    let ghost modulus=if bits==8{256int}else{power2(bits as int)};
    assert(shift<8);
    assert(entry==(byte as int/divisor)%modulus) by {
        let ghost d=divisor as usize;
        let ghost m=modulus as usize;
        assert(entry==(byte as usize/d)%m) by(bit_vector)
            requires shift<8,d==(if shift==0{1usize}else if shift==1{2}else if shift==2{4}else if shift==3{8}else if shift==4{16}else if shift==5{32}else if shift==6{64}else{128}),
                m==mask as usize+1,mask==1 || mask==3 || mask==15 || mask==255,entry==((byte>>shift)&mask) as usize;
    }
    entry
}

#[inline(always)]
fn green_value(t:Transform,data:&[Pixel],out:&[u8],p:usize,x:usize,y:usize,packed:usize,Ghost(pixels):Ghost<Seq<Pixel>>) -> (r:Result<u8,Error>)
    requires t.valid(),t.kind==3 || (t.kind==0 && independent(data@)),out.len()==t.width as int*t.height,
        pixels.len()==out.len(),projects(out@,pixels,out.len() as int),p<out.len(),x==p%t.width,y==p/t.width,
        packed==pix::sampled(t.width,t.bits),1<=packed<=t.width,
        t.kind==0 ==> x==0 || y==0,
    ensures r.is_ok()==inv::value(t,data@,pixels,p).is_some(),r.is_ok() ==> r.unwrap()==inv::value(t,data@,pixels,p).unwrap()@[1],
{
    reveal(inv::value);
    let count=out.len();
    proof {vstd::arithmetic::div_mod::lemma_fundamental_div_mod(p as int,t.width as int);}
    assert(y<t.height && (y==0)==(p<t.width) && (y>0 ==> p>=t.width)) by(nonlinear_arith)
        requires 0<=x<t.width,y>=0,p==y*t.width+x,p<t.width*t.height,t.width>0;
    let value=if t.kind==3 {
        let column=pix::coordinate(x,t.bits);
        assert(y*packed+column<count) by(nonlinear_arith)
            requires y<t.height,packed<=t.width,column<=x,x<t.width,count==t.width*t.height;
        let index_byte=out[y*packed+column];
        let entry=palette_entry(index_byte,x,t.bits);
        assert(entry==inv::entry(t,pixels,p));
        if entry>=t.colors {0u8}
        else if t.offset>data.len() || entry>=data.len()-t.offset {return Err(Error::Invalid);}
        else {data[t.offset+entry][1]}
    }else{
        let prediction=if p==0 {0u8}else if y==0 {out[p-1]}else{out[p-t.width]};
        ((out[p] as u16+prediction as u16)%256) as u8
    };
    Ok(value)
}

proof fn chain_byte(t:Transform,data:Seq<Pixel>,pixels:Seq<Pixel>,at:usize,x:usize,y:usize,value:u8)
    requires t.valid(),t.kind==0,0<x<t.width,0<y<t.height,at==y*t.width+x,pixels.len()==t.width as int*t.height,
        inv::coefficient(t,data,at).is_some() && inv::coefficient(t,data,at).unwrap()@[1]%16==12,
        value==((pixels[at as int]@[1] as int+verified_tiff_simd::clipped(pixels[at as int-1]@[1] as int+pixels[at as int-t.width]@[1] as int-pixels[at as int-t.width-1]@[1] as int) as int)%256) as u8,
    ensures inv::value(t,data,pixels,at).is_some(),inv::value(t,data,pixels,at).unwrap()@[1]==value,
{
    reveal(inv::value);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(at as int,t.width as int,y as int,x as int);
    assert(at>t.width && at<pixels.len()) by(nonlinear_arith) requires at==y*t.width+x,0<x<t.width,0<y<t.height,pixels.len()==t.width*t.height;
}
#[inline(always)]
fn prediction_byte(t:Transform,data:&[Pixel],out:&mut[u8],at:usize,value:u8,Ghost(original):Ghost<Seq<Pixel>>) -> (after:Ghost<Seq<Pixel>>)
    requires t.valid(),t.kind==0,at<t.width*t.height,old(out).len()==t.width as int*t.height,
        original.len()==old(out).len(),projects(old(out)@,original,original.len() as int),
        inv::value(t,data@,original,at).is_some(),inv::value(t,data@,original,at).unwrap()@[1]==value,
    ensures final(out).len()==old(out).len(),final(out)@[at as int]==value,after@==original.update(at as int,inv::value(t,data@,original,at).unwrap()),
        projects(final(out)@,after@,original.len() as int),
        forall|i:int|0<=i<old(out).len() && i!=at ==> final(out)@[i]==old(out)@[i],
        inv::finish(t,data@,original,at,(original.len()-at) as nat)==inv::finish(t,data@,after@,(at+1) as usize,(original.len()-at-1) as nat),
{
    reveal_with_fuel(inv::finish,1);
    let ghost next=original.update(at as int,inv::value(t,data@,original,at).unwrap());
    out[at]=value;assert(projects(out@,next,original.len() as int));Ghost(next)
}
#[inline(always)]
#[verifier::loop_isolation(false)]
#[verifier::spinoff_prover]
fn predict_sixteen(t:Transform,data:&[Pixel],out:&mut[u8],start:usize,x:usize,y:usize,Ghost(original):Ghost<Seq<Pixel>>) -> (after:Ghost<Seq<Pixel>>)
    requires t.valid(),t.kind==0,0<x,0<y<t.height,start==y*t.width+x,x+16<=t.width,
        start+16<=t.width*t.height,old(out).len()==t.width as int*t.height,
        original.len()==old(out).len(),projects(old(out)@,original,original.len() as int),
        forall|j:usize|start<=j<start+16 ==> #[trigger] inv::coefficient(t,data@,j).is_some() && inv::coefficient(t,data@,j).unwrap()@[1]%16==12,
    ensures final(out).len()==old(out).len(),after@.len()==original.len(),projects(final(out)@,after@,original.len() as int),
        inv::finish(t,data@,original,start,(original.len()-start) as nat)==inv::finish(t,data@,after@,(start+16) as usize,(original.len()-start-16) as nat),
        forall|i:int|0<=i<old(out).len() && !(start<=i<start+16) ==> final(out)@[i]==old(out)@[i],
{
    assert(start>t.width && t.width>=17) by(nonlinear_arith) requires start==y*t.width+x,y>0,x>0,x+16<=t.width;
    let ghost before=out@;
    let mut a=[0u8;16];let mut top=[0u8;16];
    let (_,tail)=out.split_at(start);let (span,_)=tail.split_at(16);a.copy_from_slice(span);
    let (_,tail)=out.split_at(start-t.width);let (span,_)=tail.split_at(16);top.copy_from_slice(span);
    let left=out[start-1];let tl=out[start-t.width-1];
    let values=verified_tiff_simd::byte_chain16(a,top,left,tl);
    let mut j=0usize;let ghost mut pixels=original;
    let ghost goal=inv::finish(t,data@,original,start,(original.len()-start) as nat);
    while j<16
        invariant j<=16,out.len()==old(out).len(),out.len()==original.len(),pixels.len()==original.len(),before==old(out)@,
            t.valid(),t.kind==0,0<x,0<y<t.height,start==y*t.width+x,x+16<=t.width,start+16<=t.width*t.height,
            out.len()==t.width as int*t.height,
            forall|at:usize|start<=at<start+16 ==> #[trigger] inv::coefficient(t,data@,at).is_some() && inv::coefficient(t,data@,at).unwrap()@[1]%16==12,
            projects(out@,pixels,original.len() as int),
            goal==inv::finish(t,data@,pixels,(start+j) as usize,(original.len()-start-j) as nat),
            forall|i:int|0<=i<out.len() && !(start<=i<start+j) ==> #[trigger] out@[i]==before[i],
            forall|i:int|0<=i<j ==> #[trigger] out@[start+i]==values@[i],
        decreases 16-j,
    {
        let at=start+j;
        proof {
            assert(start<=at<start+16);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(at as int,t.width as int,y as int,x as int+j);
            assert(inv::coefficient(t,data@,at).is_some() && inv::coefficient(t,data@,at).unwrap()@[1]%16==12);
            assert(at-t.width<start && at-t.width-1<start && at-t.width+1<start);
            assert(out@[at as int]==a@[j as int]);
            assert(out@[at-t.width]==top@[j as int]);
            if j==0 {assert(out@[start as int-1]==before[start as int-1]);}
            else {assert(out@[start as int+(j as int-1)]==values@[j as int-1]);}
            assert(out@[at as int-1]==if j==0{left}else{values@[j as int-1]});
            assert(out@[at-t.width-1]==if j==0{tl}else{top@[j as int-1]});
            assert(pixels[at as int]@[1]==a@[j as int] && pixels[at as int-t.width]@[1]==top@[j as int]);
            assert(pixels[at as int-1]@[1]==if j==0{left}else{values@[j as int-1]});
            assert(pixels[at as int-t.width-1]@[1]==if j==0{tl}else{top@[j as int-1]});
            chain_byte(t,data@,pixels,at,(x+j) as usize,y,values[j as int]);
        }
        let ghost previous=out@;
        let next=prediction_byte(t,data,out,at,values[j],Ghost(pixels));
        proof {pixels=next@;}
        assert forall|i:int|0<=i<j+1 implies #[trigger] out@[start+i]==values@[i] by {
            if i==j {assert(out@[at as int]==values@[i]);}else{assert(previous[start+i]==values@[i]);}
        }
        assert(projects(out@,pixels,original.len() as int));
        j+=1;
    }
    assert(projects(out@,pixels,original.len() as int));
    assert(goal==inv::finish(t,data@,pixels,(start+16) as usize,(original.len()-start-16) as nat));
    Ghost(pixels)
}
fn select_green(t:Transform,data:&[Pixel],k:usize,x:usize,y:usize) -> (r:Result<(usize,Pixel),Error>)
    requires t.valid(),t.kind==0,k<t.width*t.height,x==k%t.width,y==k/t.width,
    ensures r.is_ok()==inv::coefficient(t,data@,k).is_some(),
        r.is_ok() ==> 1<=r.unwrap().0<=t.width-x && k+r.unwrap().0<=t.width*t.height,
        r.is_ok() ==> forall|j:usize|k<=j<k+r.unwrap().0 ==> #[trigger] inv::coefficient(t,data@,j)==Some(r.unwrap().1),
{
    let (first,m)=crate::webp_spans::select(t,data,k,x,y)?;let mut n=first;
    assert(t.width*t.height<=268435456) by(nonlinear_arith) requires t.width<=16384,t.height<=16384;
    assert(k==y*t.width+x) by{vstd::arithmetic::div_mod::lemma_fundamental_div_mod(k as int,t.width as int);}
    assert(y<t.height) by(nonlinear_arith) requires k==y*t.width+x,k<t.width*t.height,t.width>0,x>=0;
    while n<t.width-x
        invariant t.valid(),t.kind==0,k<t.width*t.height,x==k%t.width,y==k/t.width,k==y*t.width+x,
            1<=n<=t.width-x,k+n<=t.width*t.height,t.width*t.height<=268435456,y<t.height,
            inv::coefficient(t,data@,k)==Some(m),
            forall|j:usize|k<=j<k+n ==> #[trigger] inv::coefficient(t,data@,j)==Some(m),
        decreases t.width-x-n,
    {
        assert(k+n<t.width*t.height) by(nonlinear_arith) requires k==y*t.width+x,y<t.height,x+n<t.width,t.width>0;
        let at=k+n;let col=x+n;
        assert(at<t.width*t.height);
        proof {vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(at as int,t.width as int,y as int,col as int);}
        match crate::webp_spans::select(t,data,at,col,y) {
            Err(_)=>return Ok((n,m)),
            Ok((more,next))=>{
                if next!=m{return Ok((n,m));}
                assert forall|j:usize|k<=j<k+n+more implies #[trigger] inv::coefficient(t,data@,j)==Some(m) by {
                    if j<k+n {}else{assert(inv::coefficient(t,data@,j)==Some(next));}
                }
                n+=more;
            }
        }
    }
    Ok((n,m))
}
/// Predict a horizontal run with one coefficient. Keeping the two carried
/// bytes in registers avoids resolving the predictor tile for each new pixel.
#[inline(always)]
#[verifier::loop_isolation(false)]
fn predict_span(t:Transform,data:&[Pixel],out:&mut[u8],start:usize,n:usize,x:usize,y:usize,mode:usize,Ghost(before):Ghost<Seq<Pixel>>)
    -> (after:Ghost<Seq<Pixel>>)
    requires t.valid(),t.kind==0,0<x<t.width,0<y<t.height,start==y*t.width+x,
        1<=n<=t.width-x,start+n<=old(out).len(),old(out).len()==t.width as int*t.height,
        before.len()==old(out).len(),projects(old(out)@,before,before.len() as int),mode<=13,mode!=11,
        forall|j:usize|start<=j<start+n ==> #[trigger] inv::coefficient(t,data@,j).is_some() && inv::coefficient(t,data@,j).unwrap()@[1]%16==mode,
    ensures final(out).len()==old(out).len(),after@.len()==before.len(),projects(final(out)@,after@,before.len() as int),
        inv::finish(t,data@,before,start,(before.len()-start) as nat)==inv::finish(t,data@,after@,(start+n) as usize,(before.len()-start-n) as nat),
{
    assert(start>t.width && t.width>=2) by(nonlinear_arith) requires start==y*t.width+x,y>0,x>0,x<t.width;
    let end=start+n;
    let mut left=out[start-1];let mut upper_left=out[start-t.width-1];
    let mut k=start;let ghost mut pixels=before;
    let ghost goal=inv::finish(t,data@,before,start,(before.len()-start) as nat);
    while k<end
        invariant start<=k<=end,pixels.len()==before.len(),out.len()==old(out).len(),
            projects(out@,pixels,before.len() as int),left==out@[k-1],upper_left==out@[k-t.width-1],
            goal==inv::finish(t,data@,pixels,k,(before.len()-k) as nat),
        decreases end-k,
    {
        if mode==12 && end-k>=16 {
            let next=predict_sixteen(t,data,out,k,x+(k-start),y,Ghost(pixels));
            proof {pixels=next@;}
            left=out[k+15];upper_left=out[k+15-t.width];k+=16;
            continue;
        }
        reveal_with_fuel(inv::finish,1);reveal(inv::value);
        proof {vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(k as int,t.width as int,y as int,x+(k-start));}
        let top=out[k-t.width];
        let predicted=crate::webp_predict::predict_one(mode,left,top,upper_left,out[k-t.width+1],false,false);
        let value=((out[k] as u16+predicted as u16)%256) as u8;
        assert(inv::coefficient(t,data@,k).is_some() && inv::coefficient(t,data@,k).unwrap()@[1]%16==mode);
        assert(left==pixels[k as int-1]@[1] && upper_left==pixels[k as int-t.width-1]@[1]);
        assert(top==pixels[k as int-t.width]@[1]);
        let ghost pixel=inv::value(t,data@,pixels,k).unwrap();
        assert(inv::value(t,data@,pixels,k).is_some() && pixel@[1]==value);
        out[k]=value;left=value;upper_left=top;
        proof {pixels=pixels.update(k as int,pixel);}
        assert(projects(out@,pixels,before.len() as int));
        k+=1;
    }
    Ghost(pixels)
}

proof fn plain_entry(t:Transform,pixels:Seq<Pixel>,p:usize)
    requires t.valid(),t.kind==3,t.bits==0,p<t.width*t.height,pixels.len()==t.width as int*t.height,
    ensures inv::entry(t,pixels,p)==pixels[p as int]@[1] as usize,
{
    assert(pix::tile_size(t.bits)==1 && pix::sampled(t.width,t.bits)==t.width);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(p as int,t.width as int);
    let source=(p as int)/(t.width as int)*t.width+(p as int)%(t.width as int);
    assert(source==p) by(nonlinear_arith) requires p==t.width*((p as int)/(t.width as int))+(p as int)%(t.width as int),source==(p as int)/(t.width as int)*t.width+(p as int)%(t.width as int);
    reveal(inv::entry);reveal(pix::sampled);reveal(pix::tile_size);reveal(power2);
    quotient_remainder((p as int)%(t.width as int),1);
    assert(((p as int)%(t.width as int))/1==(p as int)%(t.width as int));
    assert(((p as int)%(t.width as int))%1==0);
    assert((((p as int)%(t.width as int))%1)*(8int/1)==0) by(nonlinear_arith)
        requires ((p as int)%(t.width as int))%1==0;
    assert(power2(0)==1);
    assert((pixels[p as int]@[1] as int)%256==pixels[p as int]@[1] as int);
    assert(inv::entry(t,pixels,p)==((pixels[source]@[1] as int)/1%256) as usize);
}
#[inline(always)]
fn alpha_palette(t:Transform,data:&[Pixel]) -> (table:[u8;256])
    requires t.valid(),t.kind==3,t.offset<=data.len(),t.colors<=data.len()-t.offset,
    ensures forall|j:int|0<=j<256 ==> #[trigger] table@[j]==if j<t.colors{data@[t.offset+j]@[1]}else{0u8},
{
    let mut table=[0u8;256];let mut j=0usize;
    while j<t.colors
        invariant j<=t.colors<=256,t.offset<=data.len(),t.colors<=data.len()-t.offset,
            forall|i:int|0<=i<256 ==> #[trigger] table@[i]==if i<j{data@[t.offset+i]@[1]}else{0u8},
        decreases t.colors-j,
    {table[j]=data[t.offset+j][1];j+=1;}
    table
}
#[inline(always)]
#[verifier::loop_isolation(false)]
fn palette_plain(t:Transform,data:&[Pixel],out:&mut[u8],Ghost(original):Ghost<Seq<Pixel>>) -> (after:Ghost<Seq<Pixel>>)
    requires t.valid(),t.kind==3,t.bits==0,t.offset<=data.len(),t.colors<=data.len()-t.offset,
        original.len()==old(out).len(),old(out).len()==t.width as int*t.height,projects(old(out)@,original,original.len() as int),
    ensures final(out).len()==old(out).len(),after@.len()==original.len(),projects(final(out)@,after@,original.len() as int),
        inv::finish(t,data@,original,0,original.len())==Some(after@),
{
    let table=alpha_palette(t,data);let count=out.len();let mut k=0usize;let ghost mut pixels=original;
    let ghost goal=inv::finish(t,data@,original,0,original.len());
    while k<count
        invariant k<=count,count==out.len(),out.len()==original.len(),pixels.len()==original.len(),
            projects(out@,pixels,count as int),goal==inv::finish(t,data@,pixels,k,(count-k) as nat),
        decreases count-k,
    {
        let p=count-1-k;let value=table[out[p] as usize];
        proof {
            reveal_with_fuel(inv::finish,1);reveal(inv::value);
            plain_entry(t,pixels,p);
            assert(inv::value(t,data@,pixels,p).is_some() && inv::value(t,data@,pixels,p).unwrap()@[1]==value);
        }
        let ghost pixel=inv::value(t,data@,pixels,p).unwrap();
        out[p]=value;proof {pixels=pixels.update(p as int,pixel);}
        assert(projects(out@,pixels,count as int));k+=1;
    }
    reveal_with_fuel(inv::finish,1);Ghost(pixels)
}
// Four packed two-bit palette indices share one source byte. Expand that
// byte once, keeping the same backward traversal as the RGBA reference.
spec fn packed_color(t:Transform,data:Seq<Pixel>,code:u8,j:int) -> Pixel {
    let entry=(code as int/power2(2*j))%4;
    if entry<t.colors {data[t.offset+entry]}else{[0u8,0,0,0]}
}
#[inline(always)]
fn palette_table4(t:Transform,data:&[Pixel]) -> (table:[[u8;4];256])
    requires t.valid(),t.kind==3,t.bits==2,t.offset<=data.len(),t.colors<=data.len()-t.offset,
    ensures forall|byte:int,j:int|0<=byte<256 && 0<=j<4 ==> #[trigger] table@[byte]@[j]==packed_color(t,data@,byte as u8,j)@[1],
{
    let mut table=[[0u8;4];256];let mut byte=0usize;
    while byte<256
        invariant byte<=256,t.valid(),t.kind==3,t.bits==2,t.offset<=data.len(),t.colors<=data.len()-t.offset,
            forall|b:int,j:int|0<=b<byte && 0<=j<4 ==> #[trigger] table@[b]@[j]==packed_color(t,data@,b as u8,j)@[1],
        decreases 256-byte,
    {
        let mut j=0usize;
        while j<4
            invariant j<=4,byte<256,t.valid(),t.kind==3,t.bits==2,t.offset<=data.len(),t.colors<=data.len()-t.offset,
                forall|b:int,k:int|0<=b<byte && 0<=k<4 ==> #[trigger] table@[b]@[k]==packed_color(t,data@,b as u8,k)@[1],
                forall|k:int|0<=k<j ==> #[trigger] table@[byte as int]@[k]==packed_color(t,data@,byte as u8,k)@[1],
            decreases 4-j,
        {
            let entry=palette_entry(byte as u8,j,2);
            assert(pix::tile_size(2)==4 && power2(2)==4 && (j as int)%4==j);
            assert((j as int)%4*(8int/(pix::tile_size(2) as int))==2*j) by(nonlinear_arith)
                requires (j as int)%4==j,pix::tile_size(2)==4;
            assert(entry==(byte as int/power2(2*j))%4);
            table[byte][j]=if entry<t.colors {data[t.offset+entry][1]}else{0};j+=1;
        }
        byte+=1;
    }
    table
}
proof fn packed_entry4(t:Transform,pixels:Seq<Pixel>,start:usize,x:usize,y:usize,j:int,code:u8)
    requires t.valid(),t.kind==3,t.bits==2,x%4==0,x+4<=t.width,y<t.height,
        start==y*t.width+x,pixels.len()==t.width as int*t.height,0<=j<4,
        code==pixels[y*pix::sampled(t.width,2)+x/4]@[1],
    ensures inv::entry(t,pixels,(start+j) as usize)==(code as int/power2(2*j))%4,
{
    reveal(inv::entry);
    assert(0<=start+j<t.width*t.height<=268435456) by(nonlinear_arith)
        requires start==y*t.width+x,y<t.height,x+4<=t.width,0<=j<4,t.width<=16384,t.height<=16384,t.width>0;
    assert((start+j) as usize as int==start+j);
    assert(pix::tile_size(2)==4 && power2(2)==4);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(start as int+j,t.width as int,y as int,x as int+j);
    quotient_remainder(x as int,4);
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(x as int+j,4,(x as int)/4,j);
    assert((start+j)%(t.width as int)==x+j && (x+j)%4==j);
    assert((((x as int+j)%4)*(8int/4))==2*j) by(nonlinear_arith) requires (x as int+j)%4==j;
    let entry=(code as int/power2(2*j))%4;
    quotient_remainder(code as int/power2(2*j),4);
    assert(0<=entry<4);
    assert(inv::entry(t,pixels,(start+j) as usize)==entry as usize);
}
proof fn palette_prefix4(t:Transform,data:Seq<Pixel>,original:Seq<Pixel>,start:usize,x:usize,y:usize,code:u8,j:nat) -> (pixels:Seq<Pixel>)
    requires t.valid(),t.kind==3,t.bits==2,t.offset<=data.len(),t.colors<=data.len()-t.offset,
        x%4==0,x+4<=t.width,y<t.height,start==y*t.width+x,original.len()==t.width as int*t.height,
        start+4<=original.len(),y*pix::sampled(t.width,2)+x/4<=start,
        original[y*pix::sampled(t.width,2)+x/4]@[1]==code,j<=4,
    ensures pixels.len()==original.len(),
        inv::finish(t,data,original,(original.len()-start-4) as usize,(start+4) as nat)==inv::finish(t,data,pixels,(original.len()-start-4+j) as usize,(start+4-j) as nat),
        forall|a:int|0<=a<original.len() && !(start+4-j<=a<start+4) ==> #[trigger] pixels[a]==original[a],
        forall|a:int|0<=a<j ==> #[trigger] pixels[start+3-a]==packed_color(t,data,code,3-a),
    decreases j,
{
    if j==0 {original}else{
        let previous=palette_prefix4(t,data,original,start,x,y,code,(j-1) as nat);
        let source=y*pix::sampled(t.width,2)+x/4;
        let at=(start+4-j) as usize;
        assert(previous[source]==original[source]);
        packed_entry4(t,previous,start,x,y,4-j,code);
        let k=original.len()-start-4+j-1;
        assert(0<=k<t.width*t.height<=268435456) by(nonlinear_arith)
            requires original.len()==t.width*t.height,start+4<=original.len(),1<=j<=4,start>=0,t.width<=16384,t.height<=16384,
                k==original.len()-start-4+j-1;
        assert(t.width*t.height-1-k==at);
        assert(inv::finish(t,data,original,(original.len()-start-4) as usize,(start+4) as nat)==inv::finish(t,data,previous,k as usize,(start+5-j) as nat));
        reveal_with_fuel(inv::finish,1);reveal(inv::value);
        assert(inv::value(t,data,previous,at)==Some(packed_color(t,data,code,4-j)));
        let result=previous.update(at as int,packed_color(t,data,code,4-j));
        assert forall|a:int|0<=a<j implies #[trigger] result[start+3-a]==packed_color(t,data,code,3-a) by {if a==j-1 {}else{assert(a<j-1);}}
        result
    }
}
#[inline(always)]
#[verifier::spinoff_prover]
fn palette_group4(t:Transform,data:&[Pixel],table:&[[u8;4];256],out:&mut[u8],start:usize,x:usize,y:usize,Ghost(original):Ghost<Seq<Pixel>>) -> (after:Ghost<Seq<Pixel>>)
    requires t.valid(),t.kind==3,t.bits==2,t.offset<=data.len(),t.colors<=data.len()-t.offset,
        x%4==0,x+4<=t.width,y<t.height,start==y*t.width+x,
        original.len()==old(out).len(),old(out).len()==t.width as int*t.height,projects(old(out)@,original,original.len() as int),
        forall|byte:int,j:int|0<=byte<256 && 0<=j<4 ==> #[trigger] table@[byte]@[j]==packed_color(t,data@,byte as u8,j)@[1],
    ensures final(out).len()==old(out).len(),after@.len()==original.len(),projects(final(out)@,after@,original.len() as int),
        inv::finish(t,data@,original,(original.len()-start-4) as usize,(start+4) as nat)==inv::finish(t,data@,after@,(original.len()-start) as usize,start as nat),
{
    let packed=pix::subsample(t.width,2);
    assert(y*packed+x/4<=268435456) by(nonlinear_arith)
        requires packed<=t.width,y<t.height,t.width<=16384,t.height<=16384,x<t.width;
    let source=y*packed+x/4;
    assert(source<=start && start+4<=out.len()) by(nonlinear_arith)
        requires source==y*packed+x/4,start==y*t.width+x,packed<=t.width,y<t.height,x+4<=t.width,t.width*t.height==out.len();
    let code=out[source];let values=table[code as usize];
    let ghost pixels=palette_prefix4(t,data@,original,start,x,y,code,4);
    let (_,tail)=out.split_at_mut(start);let (dest,_)=tail.split_at_mut(4);dest.copy_from_slice(&values);
    assert forall|j:int|0<=j<out.len() implies #[trigger] out@[j]==pixels[j]@[1] by {
        if start<=j<start+4 {
            let a=start+3-j;assert(0<=a<4);
            assert(pixels[start+3-a]==packed_color(t,data@,code,3-a));
            assert(out@[j]==values@[j-start]);
        }else{assert(pixels[j]==original[j]);}
    }
    assert(projects(out@,pixels,out.len() as int));Ghost(pixels)
}
#[verifier::loop_isolation(false)]
fn palette_packed4(t:Transform,data:&[Pixel],out:&mut[u8],Ghost(original):Ghost<Seq<Pixel>>) -> (after:Ghost<Seq<Pixel>>)
    requires t.valid(),t.kind==3,t.bits==2,t.offset<=data.len(),t.colors<=data.len()-t.offset,
        original.len()==old(out).len(),old(out).len()==t.width as int*t.height,projects(old(out)@,original,original.len() as int),
    ensures final(out).len()==old(out).len(),after@.len()==original.len(),projects(final(out)@,after@,original.len() as int),
        inv::finish(t,data@,original,0,original.len())==Some(after@),
{
    let table=palette_table4(t,data);let packed=pix::subsample(t.width,2);
    let count=out.len();let mut k=0usize;let mut x=t.width-1;let mut y=t.height-1;let ghost mut pixels=original;
    let ghost goal=inv::finish(t,data@,original,0,count as nat);
    assert(count-1==y*t.width+x) by(nonlinear_arith) requires count==t.width*t.height,x==t.width-1,y==t.height-1;
    while k<count
        invariant k<=count,count==out.len(),count==t.width as int*t.height,pixels.len()==original.len(),out.len()==original.len(),
            x<t.width,y<t.height,k<count ==> count-1-k==y*t.width+x,
            projects(out@,pixels,count as int),goal==inv::finish(t,data@,pixels,k,(count-k) as nat),
            packed==pix::sampled(t.width,2),1<=packed<=t.width,
            forall|byte:int,j:int|0<=byte<256 && 0<=j<4 ==> #[trigger] table@[byte]@[j]==packed_color(t,data@,byte as u8,j)@[1],
        decreases count-k,
    {
        let p=count-1-k;
        if x%4==3 {
            let ghost old_x=x;let ghost old_y=y;let ghost old_k=k;
            assert(x>=3 && p>=3 && (x-3)%4==0 && x-3+4<=t.width);
            let after=palette_group4(t,data,&table,out,p-3,x-3,y,Ghost(pixels));
            proof {pixels=after@;}
            k+=4;
            if k<count {
                if x==3 {assert(y>0);y-=1;x=t.width-1;}else{x-=4;}
                assert(count-1-k==y*t.width+x) by(nonlinear_arith)
                    requires count-1-old_k==old_y*t.width+old_x,k==old_k+4,
                        (old_x==3 ==> y==old_y-1 && x==t.width-1),
                        (old_x!=3 ==> y==old_y && x==old_x-4);

            }
        }else{
            proof {reveal_with_fuel(inv::finish,1);vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(p as int,t.width as int,y as int,x as int);}
            let value=green_value(t,data,out,p,x,y,packed,Ghost(pixels));
            assert(value.is_ok()) by {reveal(inv::value);}
            let ghost pixel=inv::value(t,data@,pixels,p).unwrap();out[p]=value.unwrap();
            proof {pixels=pixels.update(p as int,pixel);}
            assert(projects(out@,pixels,count as int));
            proof {if k+1<count {inv::next_position(t.width as int,t.height as int,k as int,x as int,y as int,true);}}
            k+=1;
            if k<count {if x==0 {x=t.width-1;y-=1;}else{x-=1;}}
        }
    }
    reveal_with_fuel(inv::finish,1);Ghost(pixels)
}
/// Project one inverse transform. The four-channel reference walks palette
/// indices backwards (they can overlap the output) and prediction forwards.
#[verifier::loop_isolation(false)]
pub(super) fn inverse(t:Transform,data:&[Pixel],out:&mut[u8],Ghost(original):Ghost<Seq<Pixel>>) -> (r:Result<(),Error>)
    requires t.valid(),t.kind==3 || (t.kind==0 && independent(data@)),
        t.width as int*t.height==old(out).len(),original.len()==old(out).len(),
        projects(old(out)@,original,old(out).len() as int),
    ensures final(out).len()==old(out).len(),
        ({
            let result=inv::finish(t,data@,original,0,original.len());
            r.is_ok()==result.is_some() && (r.is_ok() ==> projects(final(out)@,result.unwrap(),original.len() as int))
        }),
{
    if t.kind==3 && t.bits==2 && t.offset<=data.len() && t.colors<=data.len()-t.offset {
        let _=palette_packed4(t,data,out,Ghost(original));return Ok(());
    }
    if t.kind==3 && t.bits==0 && t.offset<=data.len() && t.colors<=data.len()-t.offset {
        let _=palette_plain(t,data,out,Ghost(original));
        return Ok(());
    }
    let count=out.len();let palette=t.kind==3;
    let packed=pix::subsample(t.width,t.bits);
    let mut x=if palette{t.width-1}else{0};let mut y=if palette{t.height-1}else{0};
    let mut k=0usize;let ghost mut pixels=original;
    let ghost goal=inv::finish(t,data@,original,0,count as nat);
    assert((if palette{count-1}else{0})==y*t.width+x) by(nonlinear_arith)
        requires count==t.width*t.height,x==(if palette{t.width-1}else{0}),y==(if palette{t.height-1}else{0});
    while k<count
        invariant count==out.len(),count==t.width as int*t.height,k<=count,t.valid(),pixels.len()==count,
            projects(out@,pixels,count as int),x<t.width,y<t.height,
            k<count ==> (if palette{count-1-k}else{k as int})==y*t.width+x,
            goal==inv::finish(t,data@,pixels,k,(count-k) as nat),
        decreases count-k,
    {
        reveal_with_fuel(inv::finish,1);reveal(inv::value);
        let p=if palette{count-1-k}else{k};
        proof {vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(p as int,t.width as int,y as int,x as int);}
        if !palette && x>0 && y>0 {
            assert(k>t.width) by(nonlinear_arith) requires k==y*t.width+x,y>0,x>0,t.width>0;
            let (span,coeff)=select_green(t,data,k,x,y)?;
            let mode=(coeff[1]%16) as usize;
            proof{reveal(inv::coefficient);}
            assert(mode!=11);
            if mode>13 {return Err(Error::Invalid);}
            let after=if mode==12 {
                predict_span(t,data,out,k,span,x,y,12,Ghost(pixels))
            }else{
                predict_span(t,data,out,k,span,x,y,mode,Ghost(pixels))
            };
            proof {pixels=after@;}
            if k+span<count {
                assert(k+span==(if x+span==t.width{(y+1)*t.width}else{y*t.width+x+span})) by(nonlinear_arith)
                    requires k==y*t.width+x,x+span<=t.width;
                if x+span==t.width {
                    assert(y+1<t.height) by(nonlinear_arith) requires k==y*t.width+x,x+span==t.width,k+span<count,count==t.width*t.height,t.width>0;
                    x=0;y+=1;
                }else{x+=span;}
            }
            k+=span;continue;
        }
        let value=green_value(t,data,out,p,x,y,packed,Ghost(pixels))?;
        let ghost v=inv::value(t,data@,pixels,p).unwrap();
        out[p]=value;
        proof {pixels=pixels.update(p as int,v);}
        assert(projects(out@,pixels,count as int));
        proof {if k+1<count {inv::next_position(t.width as int,t.height as int,k as int,x as int,y as int,palette);}}
        k+=1;
        if k<count {
            if palette {if x==0{x=t.width-1;y-=1;}else{x-=1;}}
            else if x==t.width-1{x=0;y+=1;}else{x+=1;}
        }
    }
    reveal_with_fuel(inv::finish,1);Ok(())
}
}
