//! Native, bounded VP8 keyframe decoding for static WebP TIFF segments.
//! Planar output retains macroblock padding; the RGBA renderer crops it.
use super::*;
use crate::webp_riff as riff;
use crate::vp8_frame as frame;
use crate::vp8_image as image;
use crate::vp8_postfilter as post;
pub use crate::vp8_macroblock::Context;
pub use crate::vp8_filter_info::Filter;
verus! {
#[derive(Clone,Copy,Debug)]
pub struct Info {pub width:usize,pub height:usize,pub y_len:usize,pub chroma_len:usize,pub bytes:usize,pub columns:usize,pub blocks:usize}
pub open spec fn dimensions(w:usize,h:usize) -> bool {1<=w<=16383 && 1<=h<=16383}
pub open spec fn shape(w:usize,h:usize) -> Info {
    let x=(w+15)/16*16;let y=(h+15)/16*16;let a=x*y;let c=(x/2)*(y/2);
    Info {width:x as usize,height:y as usize,y_len:a as usize,chroma_len:c as usize,bytes:(a+2*c) as usize,columns:(x/16) as usize,blocks:((x/16)*(y/16)) as usize}
}
pub fn storage(w:usize,h:usize) -> (res:Result<Info,Error>)
    ensures res.is_ok()==dimensions(w,h),res.is_ok() ==> res.unwrap()==shape(w,h) && 16<=res.unwrap().width<=16384 && 16<=res.unwrap().height<=16384 && res.unwrap().bytes<=402653184,
        res.is_ok() ==> {let v=res.unwrap();w<=v.width && h<=v.height && v.width%16==0 && v.height%16==0 && v.y_len==v.width as int*v.height && v.chroma_len==(v.width/2)*(v.height/2) && v.bytes==v.y_len as int+2*v.chroma_len && v.columns==v.width/16 && v.blocks==(v.width/16)*(v.height/16)},
{
    if w==0 || h==0 || w>16383 || h>16383{return Err(Error::Invalid);}
    let x=(w+15)/16*16;let y=(h+15)/16*16;
    assert(x*y<=268435456) by(nonlinear_arith) requires x<=16384,y<=16384;
    assert((x/2)*(y/2)<=67108864) by(nonlinear_arith) requires x<=16384,y<=16384;
    assert((x/16)*(y/16)<=1048576) by(nonlinear_arith) requires x<=16384,y<=16384;
    let a=x*y;let c=(x/2)*(y/2);
    Ok(Info {width:x,height:y,y_len:a,chroma_len:c,bytes:a+2*c,columns:x/16,blocks:(x/16)*(y/16)})
}
pub open spec fn cost(bytes:int,w:usize,h:usize) -> int {64*bytes+1000000*shape(w,h).blocks+1000*shape(w,h).y_len+4000000}
pub fn work_limit(bytes:usize,w:usize,h:usize) -> (res:Result<usize,Error>)
    ensures res.is_ok()==(dimensions(w,h) && cost(bytes as int,w,h)<=usize::MAX),res.is_ok() ==> res.unwrap()==cost(bytes as int,w,h),
{
    let info=storage(w,h)?;add(add(add(mul(bytes,64)?,mul(info.blocks,1000000)?)?,mul(info.y_len,1000)?)?,4000000)
}
pub(super) open spec fn empty_filter() -> Filter {Filter {limit:0,inner:0,threshold:0,filter_inner:false,simple:false}}
pub(super) open spec fn initial(f:frame::Model,info:Info) -> image::Model {
    image::Model {reader:f.reader,parts:f.parts,left:image::empty_context(),columns:Seq::new(info.columns as nat,|i:int|image::empty_context()),
        filters:Seq::new(info.blocks as nat,|i:int|empty_filter()),y:Seq::new(info.y_len as nat,|i:int|0u8),u:Seq::new(info.chroma_len as nat,|i:int|0u8),v:Seq::new(info.chroma_len as nat,|i:int|0u8)}
}
pub closed spec fn decoded(s:Seq<u8>,w:usize,h:usize) -> Option<Seq<u8>> {
    if !dimensions(w,h){None}else{
        let r=riff::frame(s,w,h);
        if r.is_none() || r.unwrap().kind!=2{None}else{
            let f=frame::parsed(s,r.unwrap().at,r.unwrap().end);
            if f.is_none(){None}else{
                let info=shape(w,h);let m=image::finish(s,f.unwrap().header,info.width,f.unwrap().count,initial(f.unwrap(),info),0,info.blocks as nat);
                if m.is_none(){None}else{
                    let m=m.unwrap();let p=post::finish(post::Model {y:m.y,u:m.u,v:m.v},info.width,m.filters,0,info.blocks as nat);
                    Some(p.y+p.u+p.v)
                }
            }
        }
    }
}
fn zero(p:&mut[u8])
    ensures final(p).len()==old(p).len(),forall|i:int|0<=i<final(p).len() ==> #[trigger] final(p)@[i]==0,
{
    let mut i=0usize;while i<p.len()
        invariant i<=p.len(),p.len()==old(p).len(),forall|j:int|0<=j<i ==> #[trigger] p@[j]==0,
        decreases p.len()-i,
    {p[i]=0;i=i+1;}
}
fn initialize_columns(cols:&mut[Context])
    ensures final(cols).len()==old(cols).len(),forall|j:int|0<=j<final(cols).len() ==> #[trigger] final(cols)@[j].model()==image::empty_context(),forall|j:int|0<=j<final(cols).len() ==> #[trigger] final(cols)@[j].valid(),
{
    let mut i=0usize;
    while i<cols.len()
        invariant i<=cols.len(),cols.len()==old(cols).len(),forall|j:int|0<=j<i ==> #[trigger] cols@[j].model()==image::empty_context(),forall|j:int|0<=j<i ==> #[trigger] cols@[j].valid(),
        decreases cols.len()-i,
    {
        let c=Context::empty();assert(c.modes@ =~= image::empty_context().modes);assert(c.nz@ =~= image::empty_context().nz);cols[i]=c;i=i+1;
    }
}
fn initialize_filters(fs:&mut[Filter])
    ensures final(fs).len()==old(fs).len(),forall|j:int|0<=j<final(fs).len() ==> #[trigger] final(fs)@[j]==empty_filter(),
{
    let mut i=0usize;while i<fs.len()
        invariant i<=fs.len(),fs.len()==old(fs).len(),forall|j:int|0<=j<i ==> #[trigger] fs@[j]==empty_filter(),
        decreases fs.len()-i,
    {fs[i]=Filter::empty();i=i+1;}
}
/// Decodes padded Y, U, V planes in that order. Scratch prefixes can change on
/// errors; output and scratch suffixes are preserved. No allocation occurs.
pub fn decode_yuv(s:&[u8],w:usize,h:usize,pixels:&mut[u8],columns:&mut[Context],filters:&mut[Filter],budget:&mut Budget) -> (res:Result<Info,Error>)
    ensures final(pixels).len()==old(pixels).len(),final(columns).len()==old(columns).len(),final(filters).len()==old(filters).len(),final(budget).remaining<=old(budget).remaining,
        res.is_ok()==(dimensions(w,h) && old(pixels).len()>=shape(w,h).bytes && old(columns).len()>=shape(w,h).columns && old(filters).len()>=shape(w,h).blocks &&
            decoded(s@,w,h).is_some() && cost(s.len() as int,w,h)<=old(budget).remaining),
        res.is_ok() ==> res.unwrap()==shape(w,h) && final(pixels)@.take(shape(w,h).bytes as int)==decoded(s@,w,h).unwrap() && final(budget).remaining as int+cost(s.len() as int,w,h)==old(budget).remaining,
        forall|i:int|shape(w,h).bytes<=i<old(pixels).len() ==> final(pixels)@[i]==old(pixels)@[i],
        forall|i:int|shape(w,h).columns<=i<old(columns).len() ==> final(columns)@[i]==old(columns)@[i],
        forall|i:int|shape(w,h).blocks<=i<old(filters).len() ==> final(filters)@[i]==old(filters)@[i],
{decode_yuv_impl::<false>(s,w,h,pixels,columns,filters,budget)}
/// Same decode contract for an already zero-initialized scratch prefix.
/// The caller must satisfy the explicit zero-initialization precondition.
pub fn decode_yuv_zeroed(s:&[u8],w:usize,h:usize,pixels:&mut[u8],columns:&mut[Context],filters:&mut[Filter],budget:&mut Budget) -> (res:Result<Info,Error>)
    requires forall|i:int|0<=i<old(pixels).len() && i<shape(w,h).bytes ==> #[trigger] old(pixels)@[i]==0,
    ensures final(pixels).len()==old(pixels).len(),final(columns).len()==old(columns).len(),final(filters).len()==old(filters).len(),final(budget).remaining<=old(budget).remaining,
        res.is_ok()==(dimensions(w,h) && old(pixels).len()>=shape(w,h).bytes && old(columns).len()>=shape(w,h).columns && old(filters).len()>=shape(w,h).blocks &&
            decoded(s@,w,h).is_some() && cost(s.len() as int,w,h)<=old(budget).remaining),
        res.is_ok() ==> res.unwrap()==shape(w,h) && final(pixels)@.take(shape(w,h).bytes as int)==decoded(s@,w,h).unwrap() && final(budget).remaining as int+cost(s.len() as int,w,h)==old(budget).remaining,
        forall|i:int|shape(w,h).bytes<=i<old(pixels).len() ==> final(pixels)@[i]==old(pixels)@[i],
        forall|i:int|shape(w,h).columns<=i<old(columns).len() ==> final(columns)@[i]==old(columns)@[i],
        forall|i:int|shape(w,h).blocks<=i<old(filters).len() ==> final(filters)@[i]==old(filters)@[i],
{decode_yuv_impl::<true>(s,w,h,pixels,columns,filters,budget)}
fn decode_yuv_impl<const ZEROED:bool>(s:&[u8],w:usize,h:usize,pixels:&mut[u8],columns:&mut[Context],filters:&mut[Filter],budget:&mut Budget) -> (res:Result<Info,Error>)
    requires !ZEROED || forall|i:int|0<=i<old(pixels).len() && i<shape(w,h).bytes ==> #[trigger] old(pixels)@[i]==0,
    ensures final(pixels).len()==old(pixels).len(),final(columns).len()==old(columns).len(),final(filters).len()==old(filters).len(),final(budget).remaining<=old(budget).remaining,
        res.is_ok()==(dimensions(w,h) && old(pixels).len()>=shape(w,h).bytes && old(columns).len()>=shape(w,h).columns && old(filters).len()>=shape(w,h).blocks &&
            decoded(s@,w,h).is_some() && cost(s.len() as int,w,h)<=old(budget).remaining),
        res.is_ok() ==> res.unwrap()==shape(w,h) && final(pixels)@.take(shape(w,h).bytes as int)==decoded(s@,w,h).unwrap() && final(budget).remaining as int+cost(s.len() as int,w,h)==old(budget).remaining,
        forall|i:int|shape(w,h).bytes<=i<old(pixels).len() ==> final(pixels)@[i]==old(pixels)@[i],
        forall|i:int|shape(w,h).columns<=i<old(columns).len() ==> final(columns)@[i]==old(columns)@[i],
        forall|i:int|shape(w,h).blocks<=i<old(filters).len() ==> final(filters)@[i]==old(filters)@[i],
{
    reveal(decoded);let info=storage(w,h)?;
    if pixels.len()<info.bytes || columns.len()<info.columns || filters.len()<info.blocks{return Err(Error::OutputTooSmall);}
    let fee=work_limit(s.len(),w,h)?;spend(budget,fee)?;
    let r=riff::inspect(s,w,h)?;if r.kind!=2{return Err(Error::Unsupported);}
    let f=frame::parse(s,r.at,r.end)?;
    let (area,_)=pixels.split_at_mut(info.bytes);let (cols,_)=columns.split_at_mut(info.columns);let (fs,_)=filters.split_at_mut(info.blocks);
    if !ZEROED {zero(area);}
    initialize_columns(cols);initialize_filters(fs);
    let (yp,uv)=area.split_at_mut(info.y_len);let (up,vp)=uv.split_at_mut(info.chroma_len);
    let left=Context::empty();assert(left.modes@ =~= image::empty_context().modes);assert(left.nz@ =~= image::empty_context().nz);
    let st=image::State {reader:f.reader,parts:f.parts,left};
    assert(yp@ =~= Seq::new(info.y_len as nat,|i:int|0u8));assert(up@ =~= Seq::new(info.chroma_len as nat,|i:int|0u8));assert(vp@ =~= Seq::new(info.chroma_len as nat,|i:int|0u8));
    assert(image::snapshot(st,cols@,fs@,yp@,up@,vp@).columns =~= initial(f.model(),info).columns);assert(fs@ =~= initial(f.model(),info).filters);
    let _=image::decode(s,&f.header,info.width,info.height,f.count,st,cols,fs,yp,up,vp)?;
    post::filter(info.width,info.height,fs,yp,up,vp);Ok(info)
}
pub closed spec fn rgba_sample(p:Seq<u8>,w:usize,h:usize,k:usize) -> [u8;4] {
    let info=shape(w,h);crate::vp8_color::sample(p,info.width,info.height,w,h,k)
}
fn render_row(p:&[u8],pw:usize,ph:usize,w:usize,h:usize,y:usize,row:&mut[[u8;4]],lanes:bool)
    requires 1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
        y<h,old(row).len()==w,pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),
    ensures final(row).len()==w,forall|x:int| 0<=x<w ==> #[trigger] final(row)@[x]==
        crate::vp8_color::sample(p@,pw,ph,w,h,(y*w+x) as usize),
{
    assert(y*w+w<=268435456) by(nonlinear_arith) requires y<h<=16383,w<=16383;
    let base=y*w;
    let mut x=0usize;
    while lanes && w-x>=8
        invariant x<=w,x%2==0,row.len()==w,base as int==y as int*w,base as int+w<=268435456,
            1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
            y<h,pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),
            forall|j:int| 0<=j<x ==> #[trigger] row@[j]==crate::vp8_color::sample(p@,pw,ph,w,h,(base+j) as usize),
        decreases w-x,
    {
        let batch=crate::vp8_color::pixels8(p,pw,ph,w,h,base+x,x,y);
        let (_,tail)=row.split_at_mut(x);let (span,_)=tail.split_at_mut(8);
        span.copy_from_slice(&batch);x+=8;
    }
    while x<w
        invariant x<=w,row.len()==w,base as int==y as int*w,base as int+w<=268435456,
            1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
            y<h,pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),
            forall|j:int| 0<=j<x ==> #[trigger] row@[j]==crate::vp8_color::sample(p@,pw,ph,w,h,(base+j) as usize),
        decreases w-x,
    {
        assert(base as int+x<w as int*h) by(nonlinear_arith) requires base==y*w,y<h,x<w,w>0;
        row[x]=crate::vp8_color::pixel_xy(p,pw,ph,w,h,x,y);x=x+1;
    }
}
proof fn position(w:usize,h:usize,y:usize,x:usize)
    requires 1<=w<=16383,1<=h<=16383,y<h,x<w,
    ensures 0<=y as int*w+x<w as int*h<=268435456,0<=y as int*w<=268435456,
{
    assert(0<=y as int*w+x<w as int*h<=268435456) by(nonlinear_arith)
        requires 1<=w<=16383,1<=h<=16383,y<h,x<w;
}
#[inline(always)]
#[verifier::spinoff_prover]
fn render_pair_tail(p:&[u8],pw:usize,ph:usize,w:usize,h:usize,y:usize,start:usize,rows:&mut[[u8;4]])
    requires 1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
        y%2==1,y as int+1<h,old(rows).len()==2*w,pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),
        1<=start<=w,start%2==1,(y+2)*w<=268435456,
        forall|j:int|0<=j<start ==> #[trigger] old(rows)@[j]==crate::vp8_color::sample(p@,pw,ph,w,h,(y*w+j) as usize),
        forall|j:int|0<=j<start ==> #[trigger] old(rows)@[w+j]==crate::vp8_color::sample(p@,pw,ph,w,h,((y+1)*w+j) as usize),
    ensures final(rows).len()==2*w,
        forall|j:int|0<=j<w ==> #[trigger] final(rows)@[j]==crate::vp8_color::sample(p@,pw,ph,w,h,(y*w+j) as usize),
        forall|j:int|0<=j<w ==> #[trigger] final(rows)@[w+j]==crate::vp8_color::sample(p@,pw,ph,w,h,((y+1)*w+j) as usize),
{
    let mut x=start;
    assert((y+2)*w<=268435456) by(nonlinear_arith) requires y+2<=h,h<=16383,w<=16383;
    if x<w {
        proof {position(w,h,y,x);position(w,h,(y+1) as usize,x);}
        rows[x]=crate::vp8_color::pixel_xy(p,pw,ph,w,h,x,y);
        rows[w+x]=crate::vp8_color::pixel_xy(p,pw,ph,w,h,x,y+1);
        x+=1;
    }
    while w-x>=8
        invariant 1<=x<=w,x==w || x%2==0,rows.len()==2*w,y%2==1,y+1<h,
            1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
            pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),(y+2)*w<=268435456,
            forall|j:int|0<=j<x ==> #[trigger] rows@[j]==crate::vp8_color::sample(p@,pw,ph,w,h,(y*w+j) as usize),
            forall|j:int|0<=j<x ==> #[trigger] rows@[w+j]==crate::vp8_color::sample(p@,pw,ph,w,h,((y+1)*w+j) as usize),
        decreases w-x,
    {
        proof {position(w,h,y,x);position(w,h,(y+1) as usize,x);}
        let a=crate::vp8_color::pixels8(p,pw,ph,w,h,y*w+x,x,y);
        let b=crate::vp8_color::pixels8(p,pw,ph,w,h,(y+1)*w+x,x,y+1);
        let (_,tail)=rows.split_at_mut(x);let (line,_)=tail.split_at_mut(8);line.copy_from_slice(&a);
        let (_,tail)=rows.split_at_mut(w+x);let (line,_)=tail.split_at_mut(8);line.copy_from_slice(&b);
        assert forall|j:int|x<=j<x+8 implies #[trigger] rows@[j]==crate::vp8_color::sample(p@,pw,ph,w,h,(y*w+j) as usize) by {
            assert(rows@[j]==a@[j-x]);
        }
        assert forall|j:int|x<=j<x+8 implies #[trigger] rows@[w+j]==crate::vp8_color::sample(p@,pw,ph,w,h,((y+1)*w+j) as usize) by {
            assert(rows@[w+j]==b@[j-x]);
        }
        x+=8;
    }
    while x<w
        invariant 1<=x<=w,rows.len()==2*w,y%2==1,y+1<h,
            1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
            pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),(y+2)*w<=268435456,
            forall|j:int|0<=j<x ==> #[trigger] rows@[j]==crate::vp8_color::sample(p@,pw,ph,w,h,(y*w+j) as usize),
            forall|j:int|0<=j<x ==> #[trigger] rows@[w+j]==crate::vp8_color::sample(p@,pw,ph,w,h,((y+1)*w+j) as usize),
        decreases w-x,
    {
        assert((y+1)*w+x<w*h) by(nonlinear_arith) requires y+1<h,x<w,w>0;
        assert(y*w+x<w*h) by(nonlinear_arith) requires y<h,x<w,w>0;
        proof {position(w,h,y,x);position(w,h,(y+1) as usize,x);}
        rows[x]=crate::vp8_color::pixel_xy(p,pw,ph,w,h,x,y);
        rows[w+x]=crate::vp8_color::pixel_xy(p,pw,ph,w,h,x,y+1);
        x+=1;
    }
}
#[inline(always)]
#[verifier::spinoff_prover]
fn render_pair(p:&[u8],pw:usize,ph:usize,w:usize,h:usize,y:usize,rows:&mut[[u8;4]])
    requires 1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
        y%2==1,y as int+1<h,old(rows).len()==2*w,pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),
    ensures final(rows).len()==2*w,forall|x:int|0<=x<w ==> #[trigger] final(rows)@[x]==crate::vp8_color::sample(p@,pw,ph,w,h,(y*w+x) as usize),
        forall|x:int|0<=x<w ==> #[trigger] final(rows)@[w+x]==crate::vp8_color::sample(p@,pw,ph,w,h,((y+1)*w+x) as usize),
{
    assert((y+2)*w<=268435456) by(nonlinear_arith) requires y+2<=h,h<=16383,w<=16383;
    proof {position(w,h,y,0);position(w,h,(y+1) as usize,0);}
    rows[0]=crate::vp8_color::pixel_xy(p,pw,ph,w,h,0,y);
    rows[w]=crate::vp8_color::pixel_xy(p,pw,ph,w,h,0,y+1);
    let mut x=1usize;
    while w-x>32
        invariant 1<=x<=w,x%2==1,rows.len()==2*w,y%2==1,y+1<h,
            1<=w<=16383,1<=h<=16383,w<=pw<=16384,h<=ph<=16384,pw%2==0,ph%2==0,
            pw as int*ph+2*(pw/2)*(ph/2)<=p.len(),(y+2)*w<=268435456,
            forall|j:int|0<=j<x ==> #[trigger] rows@[j]==crate::vp8_color::sample(p@,pw,ph,w,h,(y*w+j) as usize),
            forall|j:int|0<=j<x ==> #[trigger] rows@[w+j]==crate::vp8_color::sample(p@,pw,ph,w,h,((y+1)*w+j) as usize),
        decreases w-x,
    {
        {
            let (top,bottom)=rows.split_at_mut(w);
            let (_,tail)=top.split_at_mut(x);let (first,_)=tail.split_at_mut(32);
            let (_,tail)=bottom.split_at_mut(x);let (second,_)=tail.split_at_mut(32);
            crate::vp8_pairs::render(p,pw,ph,w,h,x,y,first,second);
        }
        x+=32;
    }
    render_pair_tail(p,pw,ph,w,h,y,x,rows);
}
/// Crops padded YUV planes and uses centered bilinear chroma reconstruction.
/// Alpha is initialized to 255; a separate ALPH plane may subsequently replace it.
#[verifier::spinoff_prover]
pub fn render_rgba(p:&[u8],w:usize,h:usize,out:&mut[[u8;4]],budget:&mut Budget) -> (res:Result<(),Error>)
    ensures final(out).len()==old(out).len(),final(budget).remaining<=old(budget).remaining,
        res.is_ok()==(dimensions(w,h) && p.len()>=shape(w,h).bytes && old(out).len()>=w as int*h && 1000*w*h<=old(budget).remaining),
        res.is_ok() ==> final(budget).remaining as int+1000*w*h==old(budget).remaining,
        res.is_ok() ==> forall|i:int|0<=i<w as int*h ==> #[trigger] final(out)@[i]==rgba_sample(p@,w,h,i as usize),
        forall|i:int|w as int*h<=i<old(out).len() ==> final(out)@[i]==old(out)@[i],
{
    reveal(rgba_sample);let info=storage(w,h)?;
    assert(w*h<=268435456) by(nonlinear_arith) requires w<=16383,h<=16383;
    let n=w*h;if p.len()<info.bytes || out.len()<n{return Err(Error::OutputTooSmall);}
    assert(n*1000==1000*w*h) by(nonlinear_arith) requires n==w*h;
    let fee=mul(n,1000)?;spend(budget,fee)?;
    assert(info.bytes==info.width as int*info.height+2*(info.width/2)*(info.height/2)) by(nonlinear_arith) requires info.bytes==info.y_len+2*info.chroma_len,info.y_len==info.width as int*info.height,info.chroma_len==(info.width/2)*(info.height/2);
    let lanes=verified_tiff_simd::available();
    let mut y=0usize;
    let mut base=0usize;
    while y<h
        invariant y<=h,base as int==y as int*w,base<=n,n==w*h,n<=268435456,dimensions(w,h),
            info==shape(w,h),w<=info.width<=16384,h<=info.height<=16384,info.width%16==0,info.height%16==0,
            info.bytes==info.width as int*info.height+2*(info.width/2)*(info.height/2),p.len()>=info.bytes,out.len()==old(out).len(),out.len()>=n,
            budget.remaining as int+1000*w*h==old(budget).remaining,
            forall|j:int| 0<=j<base ==> #[trigger] out@[j]==rgba_sample(p@,w,h,j as usize),
            forall|j:int| n<=j<out.len() ==> out@[j]==old(out)@[j],
        decreases h-y,
    {
        assert(base as int+w<=n) by(nonlinear_arith) requires base==y*w,y<h,n==w*h,w>0;
        if lanes && y%2==1 && y+1<h && w>=34 {
            assert(base+2*w<=n) by(nonlinear_arith) requires base==y*w,y+2<=h,n==w*h,w>0;
            let rows=&mut out[base..base+2*w];
            render_pair(p,info.width,info.height,w,h,y,rows);
            assert forall|j:int|base<=j<base+2*w implies #[trigger] rows@[j-base]==rgba_sample(p@,w,h,j as usize) by {
                assert(j<base+2*w && base+2*w<=n && n<=268435456);
                if j<base+w {
                    assert(0<=j-base<w);
                    assert(y*w+(j-base)==j);
                    assert(rows@[j-base]==crate::vp8_color::sample(p@,info.width,info.height,w,h,j as usize));
                }else{
                    assert(0<=j-base-w<w);
                    assert((y+1)*w+(j-base-w)==j) by(nonlinear_arith) requires base==y*w;
                    assert(rows@[w+(j-base-w)]==crate::vp8_color::sample(p@,info.width,info.height,w,h,j as usize));
                }
            }
            assert(base+2*w==(y as int+2)*w) by(nonlinear_arith) requires base==y*w;
            base+=2*w;y+=2;
        }else{
            let row=&mut out[base..base+w];
            render_row(p,info.width,info.height,w,h,y,row,lanes);
            assert forall|j:int| base<=j<base+w implies #[trigger] row@[j-base]==rgba_sample(p@,w,h,j as usize) by {
                assert(y*w+(j-base)==j);
            }
            assert(base as int+w==(y as int+1)*w) by(nonlinear_arith) requires base==y*w;
            base=base+w;y=y+1;
        }
    }
    assert(base==n) by(nonlinear_arith) requires y==h,base==y*w,n==w*h;
    Ok(())
}

/// Render the same centered chroma samples directly to packed RGB bytes.
#[verifier::spinoff_prover]
pub fn render_rgb(p:&[u8],w:usize,h:usize,out:&mut[u8],budget:&mut Budget) -> (res:Result<(),Error>)
    ensures final(out).len()==old(out).len(),final(budget).remaining<=old(budget).remaining,
        res.is_ok()==(dimensions(w,h) && p.len()>=shape(w,h).bytes && old(out).len()>=3*w as int*h && 1000*w*h<=old(budget).remaining),
        res.is_ok() ==> final(budget).remaining as int+1000*w*h==old(budget).remaining,
        res.is_ok() ==> forall|j:int|0<=j<3*w as int*h ==> #[trigger] final(out)@[j]==rgba_sample(p@,w,h,(j/3) as usize)@[j%3],
        forall|j:int|3*w*h<=j<old(out).len() ==> #[trigger] final(out)@[j]==old(out)@[j],
{
    reveal(rgba_sample);let info=storage(w,h)?;
    assert(w*h<=268435456) by(nonlinear_arith) requires w<=16383,h<=16383;
    let n=w*h;let bytes=3*n;
    assert(bytes==3*w as int*h) by(nonlinear_arith) requires n==w*h,bytes==3*n;
    if p.len()<info.bytes || out.len()<bytes{return Err(Error::OutputTooSmall);}
    assert(n*1000==1000*w*h) by(nonlinear_arith) requires n==w*h;
    let fee=mul(n,1000)?;spend(budget,fee)?;
    assert(info.bytes==info.width as int*info.height+2*(info.width/2)*(info.height/2)) by(nonlinear_arith) requires info.bytes==info.y_len+2*info.chroma_len,info.y_len==info.width as int*info.height,info.chroma_len==(info.width/2)*(info.height/2);
    crate::vp8_rgb::render(p,info.width,info.height,w,h,out);
    reveal(crate::vp8_rgb::component);
    assert forall|j:int|0<=j<3*n implies #[trigger] out@[j]==rgba_sample(p@,w,h,(j/3) as usize)@[j%3] by {
        quotient_remainder(j,3);
        assert(out@[3*(j/3)+j%3]==crate::vp8_color::sample(p@,info.width,info.height,w,h,(j/3) as usize)@[j%3]);
    }
    Ok(())
}

}
