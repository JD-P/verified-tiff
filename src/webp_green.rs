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
        reveal_with_fuel(inv::finish,1);reveal(inv::value);
        proof {vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(k as int,t.width as int,y as int,x+(k-start));}
        let top=out[k-t.width];
        let predicted=crate::webp_predict::predict_one(mode,left,top,upper_left,out[k-t.width+1],false,false);
        let value=((out[k] as u16+predicted as u16)%256) as u8;
        let ghost pixel=inv::value(t,data@,pixels,k).unwrap();
        assert(inv::value(t,data@,pixels,k).is_some() && pixel@[1]==value);
        out[k]=value;left=value;upper_left=top;
        proof {pixels=pixels.update(k as int,pixel);}
        assert(projects(out@,pixels,before.len() as int));
        k+=1;
    }
    Ghost(pixels)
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
            let (span,coeff)=crate::webp_spans::select(t,data,k,x,y)?;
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
