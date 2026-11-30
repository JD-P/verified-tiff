//! Native static WebP decoding with caller-owned pixel, transform and entropy
//! storage. Existing whole-image TIFF profiles retain their original scope.
use super::*;
use crate::webp_riff as riff;
use crate::webp_prepare as prep;
use crate::webp_pixels as pix;
use crate::webp_inverse as inverse;
use crate::webp_green as green;
use crate::webp_container::Config;

use crate::webp as wp;
pub use crate::webp_container::Group as EntropyGroup;
pub use crate::webp_alpha::{Header as AlphaHeader,inspect as inspect_alpha,unfilter as unfilter_alpha};
verus! {
#[derive(Clone,Copy,Debug)]
pub struct Container {pub lossless:bool,pub alpha_start:usize,pub alpha_end:usize}
pub closed spec fn container(s:Seq<u8>,w:usize,h:usize) -> Option<Container> {
    let f=riff::frame(s,w,h);if f.is_none(){None}else{Some(Container {lossless:f.unwrap().kind==1,alpha_start:f.unwrap().alpha,alpha_end:f.unwrap().alpha_end})}
}
pub fn inspect(s:&[u8],w:usize,h:usize) -> (res:Result<Container,Error>)
    ensures res.is_ok()==container(s@,w,h).is_some(),res.is_ok() ==> res.unwrap()==container(s@,w,h).unwrap() && res.unwrap().alpha_start<=res.unwrap().alpha_end<=s.len(),
{
    reveal(container);let f=riff::inspect(s,w,h)?;Ok(Container {lossless:f.kind==1,alpha_start:f.alpha,alpha_end:f.alpha_end})
}
pub type Pixel=[u8;4];
pub open spec fn dimensions(w:usize,h:usize) -> bool {1<=w<=16384 && 1<=h<=16384}
pub open spec fn storage(w:usize,h:usize) -> int {3*w*h+256}
pub fn scratch_len(w:usize,h:usize) -> (r:Result<usize,Error>)
    ensures r.is_ok()==dimensions(w,h),r.is_ok() ==> r.unwrap()==storage(w,h),
{
    if w==0 || w>16384 || h==0 || h>16384{return Err(Error::Invalid);}
    assert(w*h<=268435456) by(nonlinear_arith) requires w<=16384,h<=16384;
    let n=w*h;
    assert(3*n==3*w*h) by(nonlinear_arith) requires n==w*h;
    Ok(3*n+256)
}
pub open spec fn preparation_fee(bytes:int,pixels:int) -> int {64*bytes+3000*pixels+4000000}
fn prepare_cost(bytes:usize,w:usize,h:usize) -> (r:Result<usize,Error>)
    requires dimensions(w,h),
    ensures r.is_ok()==(preparation_fee(bytes as int,w as int*h)<=usize::MAX),r.is_ok() ==> r.unwrap()==preparation_fee(bytes as int,w as int*h),
{
    assert(w*h<=268435456) by(nonlinear_arith) requires w<=16384,h<=16384;
    add(add(mul(bytes,64)?,mul(w*h,3000)?)?,4000000)
}
pub open spec fn rendering_fee(pixels:int,groups:int) -> int {3000*pixels+1000000*groups}
fn render_cost(w:usize,h:usize,groups:usize) -> (r:Result<usize,Error>)
    requires dimensions(w,h),
    ensures r.is_ok()==(rendering_fee(w as int*h,groups as int)<=usize::MAX),r.is_ok() ==> r.unwrap()==rendering_fee(w as int*h,groups as int),
{
    assert(w*h<=268435456) by(nonlinear_arith) requires w<=16384,h<=16384;
    add(mul(w*h,3000)?,mul(groups,1000000)?)
}
pub fn work_limit(bytes:usize,w:usize,h:usize,groups:usize) -> (r:Result<usize,Error>)
    ensures r.is_ok()==(dimensions(w,h) && preparation_fee(bytes as int,w as int*h)+rendering_fee(w as int*h,groups as int)<=usize::MAX),
        r.is_ok() ==> r.unwrap()==preparation_fee(bytes as int,w as int*h)+rendering_fee(w as int*h,groups as int),
{
    if w==0 || w>16384 || h==0 || h>16384{return Err(Error::Invalid);}
    add(prepare_cost(bytes,w,h)?,render_cost(w,h,groups)?)
}
pub(super) open spec fn prepared(s:Seq<u8>,w:usize,h:usize) -> Option<prep::Model> {
    let f=riff::frame(s,w,h);
    if f.is_none() || f.unwrap().kind!=1{None}else{
        let b=crate::deflate_bits::Bits {at:f.unwrap().at,bit:0,end:f.unwrap().end};
        prep::prepared(s,b,w,h,storage(w,h) as usize)
    }
}
pub closed spec fn group_requirement(s:Seq<u8>,w:usize,h:usize) -> Option<usize> {
    let p=prepared(s,w,h);if p.is_none(){None}else{Some(p.unwrap().groups)}
}
pub(super) open spec fn single_channel(p:prep::Prepared,area:Seq<Pixel>,w:usize) -> bool {
    let tr=p.transforms;let t=tr.transforms@[0];
    p.cache==0 && p.groups==1 && p.meta_bits==0 && p.meta_count==0 &&
    (tr.count==0 || (tr.count==1 && t.width==w &&
        (t.kind==3 || (t.kind==0 && green::independent(area.take(p.used as int))))))
}

// Check the predictor map once under the preparation charge. Reusing a plan
// with an exhausted budget must never trigger another scan of its metadata.
fn single_channel_plan(p:&prep::Prepared,area:&[Pixel],w:usize) -> (direct:bool)
    requires p.used<=area.len(),
    ensures direct==single_channel(*p,area@,w),
{
    let tr=&p.transforms;
    if p.cache!=0 || p.groups!=1 || p.meta_bits!=0 || p.meta_count!=0 {return false;}
    if tr.count==0 {return true;}
    let t=tr.transforms[0];
    if tr.count!=1 || t.width!=w {return false;}
    if t.kind==3 {return true;}
    if t.kind!=0 {return false;}
    let (used,_)=area.split_at(p.used);
    green::independent_modes(used)
}

/// Checked transform and entropy-map metadata. Borrowing both the input and
/// the prepared scratch prevents a caller from changing either between phases.
pub struct LosslessPlan<'a,'b> {
    input:&'a[u8],area:&'b[Pixel],width:usize,height:usize,plan:prep::Prepared,single_channel:bool,
}
impl<'a,'b> LosslessPlan<'a,'b> {
    pub closed spec fn matches(&self,s:Seq<u8>,w:usize,h:usize) -> bool {
        self.input@==s && self.width==w && self.height==h && dimensions(w,h) &&
        self.area.len()==storage(w,h) && self.plan.valid(s,w,h,self.area.len()) &&
        prepared(s,w,h)==Some(self.plan.model(self.area@)) && self.single_channel==single_channel(self.plan,self.area@,w)
    }
    pub closed spec fn valid(&self) -> bool {self.matches(self.input@,self.width,self.height)}
    pub closed spec fn group_count(&self) -> usize {self.plan.groups}
    pub closed spec fn pixels(&self) -> int {self.width as int*self.height}
    pub closed spec fn decoded_pixels(&self) -> Option<Seq<Pixel>> {decoded(self.input@,self.width,self.height)}
    pub closed spec fn decode_fee(&self) -> int {work(self.input@,self.width,self.height)}
    pub fn groups(&self) -> (n:usize)
        requires self.valid(),
        ensures n==self.group_count(),1<=n<=65536,
    {reveal(group_requirement);self.plan.groups}
}

/// Check and retain the auxiliary images while the caller allocates entropy groups.
pub fn prepare_lossless<'a,'b>(s:&'a[u8],w:usize,h:usize,scratch:&'b mut[Pixel],budget:&mut Budget)
    -> (r:Result<LosslessPlan<'a,'b>,Error>)
    ensures final(scratch).len()==old(scratch).len(),final(budget).remaining<=old(budget).remaining,
        r.is_ok()==(dimensions(w,h) && old(scratch).len()>=storage(w,h) && group_requirement(s@,w,h).is_some()
            && preparation_fee(s.len() as int,w as int*h)<=old(budget).remaining),
        r.is_ok() ==> r.unwrap().matches(s@,w,h) && r.unwrap().valid(),
        r.is_ok() ==> final(budget).remaining as int+preparation_fee(s.len() as int,w as int*h)==old(budget).remaining,
        forall|i:int| storage(w,h)<=i<old(scratch).len() ==> final(scratch)@[i]==old(scratch)@[i],
{
    reveal(group_requirement);
    let cap=scratch_len(w,h)?;
    if scratch.len()<cap{return Err(Error::OutputTooSmall);}
    let fee=prepare_cost(s.len(),w,h)?;spend(budget,fee)?;
    let frame=riff::inspect(s,w,h)?;if frame.kind!=1{return Err(Error::Unsupported);}
    let bits=crate::deflate_bits::Bits {at:frame.at,bit:0,end:frame.end};
    let (area,_)=scratch.split_at_mut(cap);
    let plan=prep::prepare(s,bits,w,h,area)?;
    let single_channel=single_channel_plan(&plan,area,w);
    Ok(LosslessPlan{input:s,area,width:w,height:h,plan,single_channel})
}

/// Query workspace size without retaining the checked scratch.
pub fn required_groups(s:&[u8],w:usize,h:usize,scratch:&mut[Pixel],budget:&mut Budget) -> (r:Result<usize,Error>)
    ensures final(scratch).len()==old(scratch).len(),final(budget).remaining<=old(budget).remaining,
        r.is_ok()==(dimensions(w,h) && old(scratch).len()>=storage(w,h) && group_requirement(s@,w,h).is_some() && preparation_fee(s.len() as int,w as int*h)<=old(budget).remaining),
        r.is_ok() ==> r.unwrap()==group_requirement(s@,w,h).unwrap() && 1<=r.unwrap()<=65536,
        r.is_ok() ==> final(budget).remaining as int+preparation_fee(s.len() as int,w as int*h)==old(budget).remaining,
        forall|i:int|storage(w,h)<=i<old(scratch).len() ==> final(scratch)@[i]==old(scratch)@[i],
{
    let plan=prepare_lossless(s,w,h,scratch,budget)?;
    Ok(plan.groups())
}
pub closed spec fn decoded(s:Seq<u8>,w:usize,h:usize) -> Option<Seq<Pixel>> {
    let pp=prepared(s,w,h);
    if pp.is_none(){None}else{
        let p=pp.unwrap();let gg=prep::group_finish(s,p.bits,p.cache,Seq::empty(),p.groups as nat);
        if gg.is_none(){None}else{
            let g=gg.unwrap();let c=Config {bits:g.bits,w:p.transforms.width,h,subtract:false,cache:p.cache};
            let meta=p.data.subrange(p.meta_start as int,p.meta_start as int+p.meta_count);
            let d=pix::finish(s,c,g.tables,meta,p.meta_bits,c.w as int*h,wp::initial(g.bits.pos()),(c.w as int*h) as nat);
            if d.is_none() || (d.unwrap().pos+7)/8!=c.bits.end{None}else{
                let initial=d.unwrap().pixels+Seq::new((w as int*h-d.unwrap().pixels.len()) as nat,|i:int|[0u8,0,0,0]);
                inverse::all(p.transforms.transforms,p.data,initial,p.transforms.transforms.len())
            }
        }
    }
}
pub closed spec fn work(s:Seq<u8>,w:usize,h:usize) -> int {
    let p=prepared(s,w,h);if p.is_none(){-1}else{preparation_fee(s.len() as int,w as int*h)+rendering_fee(w as int*h,p.unwrap().groups as int)}
}
/// Produces stored RGBA components. TIFF alpha association and RGB channel
/// selection are adapter responsibilities. Scratch may change on failure.
pub fn decode(s:&[u8],w:usize,h:usize,tables:&mut[EntropyGroup],scratch:&mut[Pixel],out:&mut[Pixel],budget:&mut Budget) -> (r:Result<(),Error>)
    ensures final(out).len()==old(out).len(),final(scratch).len()==old(scratch).len(),final(tables).len()==old(tables).len(),final(budget).remaining<=old(budget).remaining,
        r.is_ok()==(dimensions(w,h) && old(out).len()>=w as int*h && old(scratch).len()>=storage(w,h) && group_requirement(s@,w,h).is_some() && old(tables).len()>=group_requirement(s@,w,h).unwrap()
            && decoded(s@,w,h).is_some() && 0<=work(s@,w,h)<=old(budget).remaining),
        r.is_ok() ==> final(out)@.take((w as int*h) as int)==decoded(s@,w,h).unwrap(),
        r.is_ok() ==> final(budget).remaining as int+work(s@,w,h)==old(budget).remaining,
        forall|i:int|w as int*h<=i<old(out).len() ==> final(out)@[i]==old(out)@[i],
        forall|i:int|storage(w,h)<=i<old(scratch).len() ==> final(scratch)@[i]==old(scratch)@[i],
{
    reveal(group_requirement);reveal(decoded);reveal(work);
    let cap=scratch_len(w,h)?;
    assert(w*h<=268435456) by(nonlinear_arith) requires w<=16384,h<=16384;
    let total=w*h;
    if out.len()<total || scratch.len()<cap{return Err(Error::OutputTooSmall);}
    let plan=prepare_lossless(s,w,h,scratch,budget)?;
    plan.render(tables,out,budget)
}

impl<'a,'b> LosslessPlan<'a,'b> {
    /// Decode from the retained state. This charges the same work as decode()
    /// after a separate required_groups() call, including its preparation fee.
    pub fn decode(&self,tables:&mut[EntropyGroup],out:&mut[Pixel],budget:&mut Budget) -> (r:Result<(),Error>)
        requires self.valid(),
        ensures final(out).len()==old(out).len(),final(tables).len()==old(tables).len(),final(budget).remaining<=old(budget).remaining,
            r.is_ok()==(old(out).len()>=self.pixels() && old(tables).len()>=self.group_count()
                && self.decoded_pixels().is_some() && self.decode_fee()<=old(budget).remaining),
            r.is_ok() ==> final(out)@.take(self.pixels())==self.decoded_pixels().unwrap(),
            r.is_ok() ==> final(budget).remaining as int+self.decode_fee()==old(budget).remaining,
            forall|i:int| self.pixels()<=i<old(out).len() ==> final(out)@[i]==old(out)@[i],
    {
        reveal(work);
        let w=self.width;let h=self.height;
        assert(w*h<=268435456) by(nonlinear_arith) requires w<=16384,h<=16384;
        if out.len()<w*h {return Err(Error::OutputTooSmall);}
        let fee=prepare_cost(self.input.len(),w,h)?;spend(budget,fee)?;
        self.render(tables,out,budget)
    }

    pub closed spec fn direct_alpha(&self) -> bool {self.single_channel}

    /// Try the single-channel path before allocating or overwriting RGBA
    /// storage. Unsupported transform/cache combinations leave every input
    /// unchanged so the caller can use the general decoder and the same budget.
    #[verifier::loop_isolation(false)]
    pub fn try_decode_alpha(&self,tables:&mut[EntropyGroup],out:&mut[u8],budget:&mut Budget) -> (r:Result<bool,Error>)
        requires self.valid(),
        ensures final(out).len()==old(out).len(),final(tables).len()==old(tables).len(),
            final(budget).remaining<=old(budget).remaining,
            !self.direct_alpha() ==> r==Ok(false) && final(out)@==old(out)@ &&
                final(tables)@==old(tables)@ && final(budget).remaining==old(budget).remaining,
            self.direct_alpha() ==> (r.is_ok()==(old(out).len()>=self.pixels() && old(tables).len()>=self.group_count()
                && self.decoded_pixels().is_some() && self.decode_fee()<=old(budget).remaining)),
            self.direct_alpha() && r.is_ok() ==> r==Ok(true) &&
                (forall|i:int|0<=i<self.pixels() ==> #[trigger] final(out)@[i]==self.decoded_pixels().unwrap()[i]@[1]) &&
                final(budget).remaining as int+self.decode_fee()==old(budget).remaining,
            forall|i:int|self.pixels()<=i<old(out).len() ==> final(out)@[i]==old(out)@[i],
    {
        reveal(decoded);reveal(work);
        let p=&self.plan;let tr=&p.transforms;let s=self.input;let w=self.width;let h=self.height;
        if !self.single_channel {return Ok(false);}
        let (data,_)=self.area.split_at(p.used);
        let t=tr.transforms[0];
        let ghost plan=p.model(self.area@);
        assert(data@ =~= plan.data);
        assert(w*h<=268435456) by(nonlinear_arith) requires w<=16384,h<=16384;
        let total=w*h;
        if out.len()<total {return Err(Error::OutputTooSmall);}
        let fee=prepare_cost(s.len(),w,h)?;spend(budget,fee)?;
        if tables.len()<1 {return Err(Error::OutputTooSmall);}
        let extra=render_cost(w,h,1)?;spend(budget,extra)?;
        let (groups,_)=tables.split_at_mut(1);
        let bits=prep::read_groups(s,p.bits,0,1,groups)?;
        let c=Config{bits,w:tr.width,h,subtract:false,cache:0};
        assert(c.w*h<=total) by(nonlinear_arith) requires c.w<=w,total==w*h,h>0;
        let coded=c.w*h;let (output,_)=out.split_at_mut(total);
        assert(plan.data.subrange(plan.meta_start as int,plan.meta_start as int+plan.meta_count) =~= Seq::<Pixel>::empty());
        assert(groups@.take(1) =~= groups@);
        let end=green::decode(s,c,groups,output)?;
        if end.at!=end.end && (end.bit==0 || end.end-end.at!=1){return Err(Error::Invalid);}
        let ghost values=pix::finish(s@,c,pix::groups(groups@),Seq::empty(),0,coded as int,wp::initial(bits.pos()),coded as nat).unwrap().pixels;
        let ghost initial=values+Seq::new((total as int-coded) as nat,|i:int|[0u8,0,0,0]);
        let mut i=coded;
        while i<total
            invariant coded<=i<=total,output.len()==total,green::projects(output@,initial,i as int),
            decreases total-i,
        {output[i]=0;i+=1;}
        reveal_with_fuel(inverse::all,2);
        if tr.count==1 {green::inverse(t,data,output,Ghost(initial))?;}
        Ok(true)
    }

    fn render(&self,tables:&mut[EntropyGroup],out:&mut[Pixel],budget:&mut Budget) -> (r:Result<(),Error>)
        requires self.valid(),old(out).len()>=self.width as int*self.height,
        ensures final(out).len()==old(out).len(),final(tables).len()==old(tables).len(),final(budget).remaining<=old(budget).remaining,
            r.is_ok()==(old(tables).len()>=self.plan.groups && decoded(self.input@,self.width,self.height).is_some()
                && rendering_fee(self.width as int*self.height,self.plan.groups as int)<=old(budget).remaining),
            r.is_ok() ==> final(out)@.take(self.width as int*self.height)==decoded(self.input@,self.width,self.height).unwrap(),
            r.is_ok() ==> final(budget).remaining as int+rendering_fee(self.width as int*self.height,self.plan.groups as int)==old(budget).remaining,
            forall|i:int| self.width as int*self.height<=i<old(out).len() ==> final(out)@[i]==old(out)@[i],
    {
        reveal(decoded);
        let s=self.input;let w=self.width;let h=self.height;let p=&self.plan;let area=self.area;
        assert(w*h<=268435456) by(nonlinear_arith) requires w<=16384,h<=16384;
        let total=w*h;
        let ghost plan=p.model(area@);
        if tables.len()<p.groups{return Err(Error::OutputTooSmall);}
        let extra=render_cost(w,h,p.groups)?;spend(budget,extra)?;
        let (groups,_)=tables.split_at_mut(p.groups);let after=prep::read_groups(s,p.bits,p.cache,p.groups,groups)?;
        assert(groups@.take(p.groups as int) =~= groups@);
        // pix::decode overwrites the complete coded prefix. Only the palette
        // expansion tail needs its initial zero value for the inverse model.
        let c=Config {bits:after,w:p.transforms.width,h,subtract:false,cache:p.cache};
        assert(c.w*h<=total) by(nonlinear_arith) requires c.w<=w,total==w*h,h>0;
        let coded=c.w*h;
        let (output,_)=out.split_at_mut(total);let mut i=coded;
        while i<total
            invariant coded<=i<=total,output.len()==total,forall|j:int|coded<=j<i ==> output@[j]==[0u8,0,0,0],
            decreases total-i,
        {output[i]=[0u8,0,0,0];i=i+1;}
        let (data,_)=area.split_at(p.used);let (_,meta)=data.split_at(p.meta_start);
        assert(data@ =~= plan.data);
        assert(meta@ =~= plan.data.subrange(plan.meta_start as int,plan.meta_start as int+plan.meta_count));
        assert(pix::groups(groups@)==prep::group_finish(s@,plan.bits,plan.cache,Seq::empty(),plan.groups as nat).unwrap().tables);
        let end=pix::decode(s,c,groups,meta,p.meta_bits,output)?;
        if end.at!=end.end && (end.bit==0 || end.end-end.at!=1){return Err(Error::Invalid);}
        assert(output@ =~= output@.take((c.w as int*h) as int)+Seq::new((total as int-c.w as int*h) as nat,|i:int|[0u8,0,0,0]));
        assert forall|j:int|0<=j<p.transforms.count implies p.transforms.transforms@[j].width as int*p.transforms.transforms@[j].height<=output.len() by {
            assert(p.transforms.transforms@[j].width as int*h<=w as int*h) by(nonlinear_arith) requires p.transforms.transforms@[j].width<=w,h>0;
        }
        inverse::inverse(&p.transforms.transforms,p.transforms.count,data,output)?;
        Ok(())
    }
}
/// Compact sixteen RGBA pixels to RGB without changing channel values.
#[inline(always)]
pub fn compact_rgb16(a:[u8;64]) -> (r:[u8;48])
    ensures forall|j:int|0<=j<48 ==> #[trigger] r@[j]==a@[(j/3)*4+j%3],
{verified_tiff_simd::compact_rgb16(a)}

/// Compact sixty-four RGBA pixels to RGB without changing channel values.
#[inline(always)]
pub fn compact_rgb64(a:[u8;256]) -> (r:[u8;192])
    ensures forall|j:int|0<=j<192 ==> #[trigger] r@[j]==a@[(j/3)*4+j%3],
{verified_tiff_simd::compact_rgb64(a)}

}
