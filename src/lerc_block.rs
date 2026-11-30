//! Bounded micro-block reconstruction for TIFF's Lerc2 version 4.
use super::*;
use crate::lerc_header::Header;
use crate::lerc_numeric as num;
use crate::lerc_samples as sample;
use crate::lerc_mask as mask;
use crate::lerc_bits as packed;
use crate::native_samples as ns;
verus! {
#[derive(Clone,Copy)]
pub(super) struct Tile {pub x:usize,pub y:usize,pub w:usize,pub h:usize,pub depth:usize}
impl Tile {
    pub(super) open spec fn valid(self,h:Header) -> bool {
        h.invariant() && 0<self.w<=16 && 0<self.h<=16 && self.x as int+self.w<=h.width && self.y as int+self.h<=h.height && self.depth<h.depth
    }
    pub(super) open spec fn pixel(self,h:Header,k:int) -> int {(self.y+k/(self.w as int))*h.width+self.x+k%(self.w as int)}
    pub(super) open spec fn target(self,h:Header,k:int) -> int {self.pixel(h,k)*h.depth+self.depth}
}
#[derive(Clone,Copy)]
pub(super) struct Mode {pub at:usize,pub flag:usize,pub offset:u64,pub quant:usize,pub next:usize}
pub(super) closed spec fn mode(s:Seq<u8>,at:usize,h:Header,t:Tile) -> Option<Mode> {
    if at>=s.len(){None}else{
        let flag=s[at as int] as usize;
        if (flag/4)%16!=(t.x/8)%16{None}else{
            let f=flag%4;
            if f==0 || f==2{Some(Mode {at:(at+1) as usize,flag:f,offset:0,quant:0,next:(at+1) as usize})}
            else{
                let kind=sample::reduced(h.kind,flag/64);
                if kind.is_none(){None}else{
                    let k=kind.unwrap();let value=sample::number(s,(at+1) as usize,k);
                    if value.is_none() || !num::finite(value.unwrap()){None}else{
                        let next=(at+1+num::type_size(k)) as usize;
                        if f==3{Some(Mode {at:next,flag:f,offset:value.unwrap(),quant:0,next})}
                        else{
                            let q=packed::decoded(s,next);
                            if q.is_none(){None}else{Some(Mode {at:q.unwrap().0,flag:f,offset:value.unwrap(),quant:next,next:q.unwrap().0})}
                        }
                    }
                }
            }
        }
    }
}
pub(super) fn read_mode(s:&[u8],at:usize,h:Header,t:Tile,q:&mut packed::Array) -> (r:Result<Mode,Error>)
    requires at<=s.len(),h.invariant(),t.valid(h),
    ensures r.is_ok()==mode(s@,at,h,t).is_some(),r.is_ok() ==> r.unwrap()==mode(s@,at,h,t).unwrap(),
        r.is_ok() ==> at<r.unwrap().at<=s.len() && r.unwrap().flag<4 && final(q).n<=256,
        r.is_ok() ==> r.unwrap().flag!=1 ==> final(q).n==0,
        r.is_ok() ==> r.unwrap().flag==1 ==> packed::decoded(s@,r.unwrap().quant)==Some((r.unwrap().at,final(q).data@.take(final(q).n as int))),
{
    reveal(mode);if at==s.len(){return Err(Error::Truncated);}
    let flag=s[at] as usize;
    if (flag/4)%16!=(t.x/8)%16{return Err(Error::Invalid);}
    let f=flag%4;
    q.n=0;
    if f==0 || f==2{return Ok(Mode {at:at+1,flag:f,offset:0,quant:0,next:at+1});}
    let kind=sample::offset_kind(h.kind,flag/64)?;let offset=sample::read(s,at+1,kind)?;
    if (offset/0x10000000000000u64)%2048==2047{return Err(Error::Invalid);}
    let size=num::size(kind);
    let next=at+1+size;
    if f==3{return Ok(Mode {at:next,flag:f,offset,quant:0,next});}
    let (end,n)=packed::decode_into(s,next,&mut q.data)?;q.at=end;q.n=n;
    Ok(Mode {at:end,flag:f,offset,quant:next,next:end})
}
pub(super) struct Step {pub value:u64,pub at:usize,pub q:usize}
pub(super) closed spec fn value(s:Seq<u8>,h:Header,m:Mode,q:Seq<u32>,at:usize,index:usize,maximum:u64) -> Option<Step> {
    if m.flag==0{
        let size=num::type_size(h.kind);
        if !range_ok(s.len() as int,at as int,size as int){None}else{Some(Step {value:ns::word(s,at as int,size,true) as u64,at:(at+size) as usize,q:index})}
    }else if m.flag==2{Some(Step {value:0,at,q:index})}
    else{
        let v=if m.flag==3{m.offset}else{
            let sum=num::sum(m.offset,num::scaled(h.error,q[index as int]));
            if num::less(sum,maximum){sum}else{maximum}
        };
        if m.flag==1 && index>=q.len(){None}else{
            let bits=sample::storage(v,h.kind);
            if bits.is_none(){None}else{Some(Step {value:bits.unwrap(),at,q:if m.flag==1{(index+1) as usize}else{index}})}
        }
    }
}
#[inline(always)]
fn read_value(s:&[u8],h:Header,m:Mode,q:&packed::Array,at:usize,index:usize,maximum:u64) -> (r:Result<Step,Error>)
    requires at<=s.len(),h.invariant(),m.flag<4,q.n<=256,index<=q.n,
    ensures r.is_ok()==value(s@,h,m,q.data@.take(q.n as int),at,index,maximum).is_some(),
        r.is_ok() ==> r.unwrap()==value(s@,h,m,q.data@.take(q.n as int),at,index,maximum).unwrap(),
        r.is_ok() ==> at<=r.unwrap().at<=s.len() && index<=r.unwrap().q<=q.n,
{
    reveal(value);
    if m.flag==0{
        let size=num::size(h.kind);let v=ns::read_word(s,at,size,true)?;
        return Ok(Step {value:v,at:at+size,q:index});
    }
    if m.flag==2{return Ok(Step {value:0,at,q:index});}
    if m.flag==1 && index>=q.n{return Err(Error::Invalid);}
    let v=if m.flag==3{m.offset}else{num::minimum(num::plus(m.offset,num::scale(h.error,q.data[index])),maximum)};
    let bits=sample::stored(v,h.kind)?;
    Ok(Step {value:bits,at,q:if m.flag==1{index+1}else{index}})
}
pub(super) struct ResultModel {pub at:usize,pub data:Seq<u64>}
#[verifier::opaque]
pub(super) open spec fn finish(s:Seq<u8>,h:Header,t:Tile,m:Mode,q:Seq<u32>,mask:Seq<u8>,maximum:u64,k:usize,at:usize,index:usize,out:Seq<u64>,fuel:nat) -> Option<ResultModel> decreases fuel {
    if k as int==t.w as int*t.h{
        if m.flag==1 && index!=q.len(){None}else{Some(ResultModel {at,data:out})}
    }else if fuel==0{None}else{
        let pixel=t.pixel(h,k as int);let target=t.target(h,k as int);
        if !mask::valid(mask,pixel){finish(s,h,t,m,q,mask,maximum,(k+1) as usize,at,index,out,(fuel-1) as nat)}
        else{
            let v=value(s,h,m,q,at,index,maximum);
            if v.is_none(){None}else{
                let step=v.unwrap();finish(s,h,t,m,q,mask,maximum,(k+1) as usize,step.at,step.q,out.update(target,step.value),(fuel-1) as nat)
            }
        }
    }
}
pub(super) fn target_xy(h:Header,t:Tile,row:usize,col:usize) -> (r:(usize,usize))
    requires t.valid(h),row<t.h,col<t.w,
    ensures r.0==t.pixel(h,row as int*t.w+col),r.1==t.target(h,row as int*t.w+col),r.0<h.width*h.height,r.1<h.width*h.height*h.depth,
{
    proof {vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(row as int*t.w+col,t.w as int,row as int,col as int);}
    let yy=t.y+row;let xx=t.x+col;
    assert(yy*h.width+xx<h.width*h.height) by(nonlinear_arith)
        requires yy<h.height,xx<h.width,h.width>0;
    let p=yy*h.width+xx;
    assert(p*h.depth+t.depth<h.width*h.height*h.depth<=usize::MAX) by(nonlinear_arith)
        requires p<h.width*h.height,t.depth<h.depth,h.depth<=64,h.width*h.height<=usize::MAX/512;
    (p,p*h.depth+t.depth)
}
pub(super) fn reconstruct(s:&[u8],h:Header,t:Tile,m:Mode,q:&packed::Array,valid:&[u8],maximum:u64,all_valid:bool,values:&mut[u64;256],out:&mut[u64]) -> (r:Result<usize,Error>)
    requires t.valid(h),m.at<=s.len(),m.flag<4,q.n<=256,
        all_valid ==> forall|p:int|0<=p<h.width as int*h.height ==> mask::valid(valid@,p),
        (h.width as int*h.height+7)/8<=valid.len(),h.width as int*h.height*h.depth<=old(out).len(),
    ensures final(out).len()==old(out).len(),
        r.is_ok()==finish(s@,h,t,m,q.data@.take(q.n as int),valid@,maximum,0,m.at,0,old(out)@,256).is_some(),
        r.is_ok() ==> r.unwrap()==finish(s@,h,t,m,q.data@.take(q.n as int),valid@,maximum,0,m.at,0,old(out)@,256).unwrap().at,
        r.is_ok() ==> final(out)@==finish(s@,h,t,m,q.data@.take(q.n as int),valid@,maximum,0,m.at,0,old(out)@,256).unwrap().data,
        r.is_ok() ==> m.at<=r.unwrap()<=s.len(),
        forall|j:int|h.width as int*h.height*h.depth<=j<old(out).len() ==> final(out)@[j]==old(out)@[j],
{
    if m.flag==1 {
        match h.kind {
            0=>return reconstruct_float(s,h,t,m,q,valid,maximum,all_valid,0,values,out),
            1=>return reconstruct_float(s,h,t,m,q,valid,maximum,all_valid,1,values,out),
            2=>return reconstruct_float(s,h,t,m,q,valid,maximum,all_valid,2,values,out),
            3=>return reconstruct_float(s,h,t,m,q,valid,maximum,all_valid,3,values,out),
            4=>return reconstruct_float(s,h,t,m,q,valid,maximum,all_valid,4,values,out),
            5=>return reconstruct_float(s,h,t,m,q,valid,maximum,all_valid,5,values,out),
            6=>return reconstruct_float(s,h,t,m,q,valid,maximum,all_valid,6,values,out),
            _=>return reconstruct_float(s,h,t,m,q,valid,maximum,all_valid,7,values,out),
        }
    }
    let mut k=0usize;let mut at=m.at;let mut index=0usize;let mut row=0usize;let mut col=0usize;
    let ghost goal=finish(s@,h,t,m,q.data@.take(q.n as int),valid@,maximum,0,m.at,0,out@,256);
    assert(t.w*t.h<=256) by(nonlinear_arith) requires t.w<=16,t.h<=16;
    while k<t.w*t.h
        invariant t.valid(h),t.w*t.h<=256,k<=t.w*t.h,
            row<=t.h,col<t.w,k==row as int*t.w+col,
            all_valid ==> forall|p:int|0<=p<h.width as int*h.height ==> mask::valid(valid@,p),m.at<=at<=s.len(),m.flag<4,index<=q.n<=256,
            (h.width as int*h.height+7)/8<=valid.len(),h.width as int*h.height*h.depth<=out.len(),out.len()==old(out).len(),
            goal==finish(s@,h,t,m,q.data@.take(q.n as int),valid@,maximum,0,m.at,0,old(out)@,256),
            goal==finish(s@,h,t,m,q.data@.take(q.n as int),valid@,maximum,k,at,index,out@,(256-k) as nat),
            forall|j:int|h.width as int*h.height*h.depth<=j<out.len() ==> out@[j]==old(out)@[j],
        decreases 256-k,
    {
        reveal_with_fuel(finish,1);
        assert(row<t.h) by(nonlinear_arith) requires k<t.w*t.h,k==row*t.w+col,t.w>0,col>=0;
        let (p,dest)=target_xy(h,t,row,col);
        if all_valid || mask::is_valid(valid,p){
            let v=read_value(s,h,m,q,at,index,maximum)?;
            out[dest]=v.value;at=v.at;index=v.q;
        }
        k=k+1;
        if col+1==t.w{assert((row as int+1)*t.w==row as int*t.w+t.w) by(nonlinear_arith);col=0;row=row+1;}else{col=col+1;}
    }
    reveal_with_fuel(finish,1);
    if m.flag==1 && index!=q.n{return Err(Error::Invalid);}
    Ok(at)
}
#[inline(always)]
fn reconstruct_cached<const WIDTH:usize>(s:&[u8],h:Header,t:Tile,m:Mode,q:&packed::Array,valid:&[u8],maximum:u64,all_valid:bool,kind:usize,values:&[u64;256],out:&mut[u64]) -> (r:Result<usize,Error>)
    requires WIDTH==0 || WIDTH==t.w, t.valid(h),h.depth==1,all_valid,m.at<=s.len(),m.flag==1,q.n==t.w*t.h,q.n<=256,kind==h.kind,kind<8,
        forall|j:int|0<=j<q.n ==> sample::storage((if num::less(num::sum(m.offset,num::scaled(h.error,q.data@[j])),maximum){num::sum(m.offset,num::scaled(h.error,q.data@[j]))}else{maximum}),kind)==Some(values@[j]),
        all_valid ==> forall|p:int|0<=p<h.width as int*h.height ==> mask::valid(valid@,p),
        (h.width as int*h.height+7)/8<=valid.len(),h.width as int*h.height*h.depth<=old(out).len(),
    ensures final(out).len()==old(out).len(),
        r.is_ok()==finish(s@,h,t,m,q.data@.take(q.n as int),valid@,maximum,0,m.at,0,old(out)@,256).is_some(),
        r.is_ok() ==> r.unwrap()==finish(s@,h,t,m,q.data@.take(q.n as int),valid@,maximum,0,m.at,0,old(out)@,256).unwrap().at,
        r.is_ok() ==> final(out)@==finish(s@,h,t,m,q.data@.take(q.n as int),valid@,maximum,0,m.at,0,old(out)@,256).unwrap().data,
        r.is_ok() ==> m.at<=r.unwrap()<=s.len(),
        forall|j:int|h.width as int*h.height*h.depth<=j<old(out).len() ==> final(out)@[j]==old(out)@[j],
{
    assert(t.w*t.h<=256) by(nonlinear_arith) requires t.w<=16,t.h<=16;
    let width=if WIDTH==0{t.w}else{WIDTH};
    let mut row=0usize;
    let ghost goal=finish(s@,h,t,m,q.data@.take(q.n as int),valid@,maximum,0,m.at,0,out@,256);
    while row<t.h
        invariant width==t.w,t.valid(h),h.depth==1,all_valid,m.at<=s.len(),m.flag==1,q.n==t.w*t.h,q.n<=256,kind==h.kind,kind<8,
            forall|j:int|0<=j<q.n ==> sample::storage((if num::less(num::sum(m.offset,num::scaled(h.error,q.data@[j])),maximum){num::sum(m.offset,num::scaled(h.error,q.data@[j]))}else{maximum}),kind)==Some(values@[j]),
            forall|p:int|0<=p<h.width as int*h.height ==> mask::valid(valid@,p),
            row<=t.h,t.w*t.h<=256,out.len()==old(out).len(),h.width as int*h.height<=out.len(),
            (h.width as int*h.height+7)/8<=valid.len(),
            goal==finish(s@,h,t,m,q.data@.take(q.n as int),valid@,maximum,0,m.at,0,old(out)@,256),
            goal==finish(s@,h,t,m,q.data@.take(q.n as int),valid@,maximum,(row*t.w) as usize,m.at,(row*t.w) as usize,out@,(256-row*t.w) as nat),
            forall|j:int|h.width as int*h.height<=j<out.len() ==> out@[j]==old(out)@[j],
        decreases t.h-row,
    {
        assert(row as int*t.w+t.w<=(t.h as int)*t.w<=256) by(nonlinear_arith)
            requires row<t.h,t.w*t.h<=256,t.w>0;
        let start=row*width;
        let (_,base)=target_xy(h,t,row,0);
        proof {vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(start as int,t.w as int,row as int,0);}
        assert(t.depth==0);
        assert(base as int==(t.y as int+row)*h.width+t.x);
        assert(base as int+t.w<=h.width as int*h.height) by(nonlinear_arith)
            requires base as int==(t.y+row)*h.width+t.x,t.x+t.w<=h.width,t.y+row<h.height;
        let ghost before=out@;
        let source=&values[start..start+width];
        let target=&mut out[base..base+width];
        target.copy_from_slice(source);
        proof {cached_row(s@,h,t,m,q.data@.take(q.n as int),valid@,maximum,values@,row,0,before,out@);}
        row+=1;
    }
    assert(row as int*t.w==t.w as int*t.h) by(nonlinear_arith) requires row==t.h;
    reveal_with_fuel(finish,1);
    if q.n!=t.w*t.h{return Err(Error::Invalid);}
    Ok(m.at)
}
#[inline(always)]
fn reconstruct_float(s:&[u8],h:Header,t:Tile,m:Mode,q:&packed::Array,valid:&[u8],maximum:u64,all_valid:bool,kind:usize,values:&mut[u64;256],out:&mut[u64]) -> (r:Result<usize,Error>)
    requires t.valid(h),m.at<=s.len(),m.flag==1,q.n<=256,kind==h.kind,kind<8,
        all_valid ==> forall|p:int|0<=p<h.width as int*h.height ==> mask::valid(valid@,p),
        (h.width as int*h.height+7)/8<=valid.len(),h.width as int*h.height*h.depth<=old(out).len(),
    ensures final(out).len()==old(out).len(),
        r.is_ok()==finish(s@,h,t,m,q.data@.take(q.n as int),valid@,maximum,0,m.at,0,old(out)@,256).is_some(),
        r.is_ok() ==> r.unwrap()==finish(s@,h,t,m,q.data@.take(q.n as int),valid@,maximum,0,m.at,0,old(out)@,256).unwrap().at,
        r.is_ok() ==> final(out)@==finish(s@,h,t,m,q.data@.take(q.n as int),valid@,maximum,0,m.at,0,old(out)@,256).unwrap().data,
        r.is_ok() ==> m.at<=r.unwrap()<=s.len(),
        forall|j:int|h.width as int*h.height*h.depth<=j<old(out).len() ==> final(out)@[j]==old(out)@[j],
{
    assert(t.w*t.h<=256) by(nonlinear_arith) requires t.w<=16,t.h<=16;
    if all_valid && h.depth==1 && q.n==t.w*t.h {
        if prepare_values(h.error,m.offset,maximum,q,kind,values) {
            if t.w==8 {return reconstruct_cached::<8>(s,h,t,m,q,valid,maximum,all_valid,kind,values,out);}
            if t.w==16 {return reconstruct_cached::<16>(s,h,t,m,q,valid,maximum,all_valid,kind,values,out);}
            return reconstruct_cached::<0>(s,h,t,m,q,valid,maximum,all_valid,kind,values,out);
        }
    }
    let mut k=0usize;let mut at=m.at;let mut index=0usize;let mut row=0usize;let mut col=0usize;
    let ghost goal=finish(s@,h,t,m,q.data@.take(q.n as int),valid@,maximum,0,m.at,0,out@,256);
    assert(t.w*t.h<=256) by(nonlinear_arith) requires t.w<=16,t.h<=16;
    while k<t.w*t.h
        invariant kind==h.kind,kind<8,m.flag==1,t.valid(h),t.w*t.h<=256,k<=t.w*t.h,
            row<=t.h,col<t.w,k==row as int*t.w+col,
            all_valid ==> forall|p:int|0<=p<h.width as int*h.height ==> mask::valid(valid@,p),m.at<=at<=s.len(),m.flag<4,index<=q.n<=256,
            (h.width as int*h.height+7)/8<=valid.len(),h.width as int*h.height*h.depth<=out.len(),out.len()==old(out).len(),
            goal==finish(s@,h,t,m,q.data@.take(q.n as int),valid@,maximum,0,m.at,0,old(out)@,256),
            goal==finish(s@,h,t,m,q.data@.take(q.n as int),valid@,maximum,k,at,index,out@,(256-k) as nat),
            forall|j:int|h.width as int*h.height*h.depth<=j<out.len() ==> out@[j]==old(out)@[j],
        decreases 256-k,
    {
        reveal_with_fuel(finish,1);
        assert(row<t.h) by(nonlinear_arith) requires k<t.w*t.h,k==row*t.w+col,t.w>0,col>=0;
        let (p,dest)=target_xy(h,t,row,col);
        if all_valid || mask::is_valid(valid,p){
            reveal(value);reveal(sample::storage);
            if index>=q.n{return Err(Error::Invalid);}
            let v=num::minimum(num::plus(m.offset,num::scale(h.error,q.data[index])),maximum);
            let bits=if kind==7{v}else if kind==6{num::narrow(v) as u64}else{num::to_integer(v,kind)?};
            out[dest]=bits;index=index+1;
        }
        k=k+1;
        if col+1==t.w{assert((row as int+1)*t.w==row as int*t.w+t.w) by(nonlinear_arith);col=0;row=row+1;}else{col=col+1;}
    }
    reveal_with_fuel(finish,1);
    if m.flag==1 && index!=q.n{return Err(Error::Invalid);}
    Ok(at)
}
#[inline(always)]
fn typed4(v:[u64;4],kind:usize,hardware:verified_tiff_float::Hardware) -> (r:Option<[u64;4]>)
    requires kind<8,forall|j:int|0<=j<4 ==> num::finite(v@[j]),
    ensures r.is_some() ==> forall|j:int|0<=j<4 ==> sample::storage(v@[j],kind)==Some(r.unwrap()@[j]),
{
    if kind==7{reveal(sample::storage);return Some(v);}
    if kind==6{reveal(sample::storage);return Some([verified_tiff_float::narrow(hardware,v[0]) as u64,verified_tiff_float::narrow(hardware,v[1]) as u64,verified_tiff_float::narrow(hardware,v[2]) as u64,verified_tiff_float::narrow(hardware,v[3]) as u64]);}
    if kind==2 || kind==3 {
        if let Some(result)=verified_tiff_float::integers16(hardware,v,kind==2) {
            reveal(sample::storage);return Some(result);
        }
    }
    let a=match sample::stored(v[0],kind){Ok(v)=>v,Err(_)=>return None};
    let b=match sample::stored(v[1],kind){Ok(v)=>v,Err(_)=>return None};
    let c=match sample::stored(v[2],kind){Ok(v)=>v,Err(_)=>return None};
    let d=match sample::stored(v[3],kind){Ok(v)=>v,Err(_)=>return None};
    let result=[a,b,c,d];
    assert forall|j:int|0<=j<4 implies sample::storage(v@[j],kind)==Some(result@[j]) by {if j==0{}else if j==1{}else if j==2{}else{assert(j==3);}}
    Some(result)
}
#[inline(always)]
fn four_software(error:u64,offset:u64,maximum:u64,q:[u32;4],kind:usize) -> (r:Option<[u64;4]>)
    requires kind<8,
    ensures r.is_some() ==> forall|j:int|0<=j<4 ==> sample::storage(
        (if num::less(num::sum(offset,num::scaled(error,q@[j])),maximum){num::sum(offset,num::scaled(error,q@[j]))}else{maximum}),kind)==Some(r.unwrap()@[j]),
{
    let mut result=[0u64;4];let mut i=0usize;
    while i<4
        invariant i<=4,kind<8,
            forall|j:int|0<=j<i ==> sample::storage(
                (if num::less(num::sum(offset,num::scaled(error,q@[j])),maximum){num::sum(offset,num::scaled(error,q@[j]))}else{maximum}),kind)==Some(result@[j]),
        decreases 4-i,
    {
        let value=num::minimum(num::plus(offset,num::scale(error,q[i])),maximum);
        result[i]=match sample::stored(value,kind){Ok(v)=>v,Err(_)=>return None};i+=1;
    }
    Some(result)
}
#[inline(always)]
pub(super) fn four_fast(error:u64,offset:u64,maximum:u64,q:[u32;4],kind:usize) -> (r:Option<[u64;4]>)
    requires kind<8,
    ensures r.is_some() ==> forall|j:int|0<=j<4 ==> sample::storage(
        (if num::less(num::sum(offset,num::scaled(error,q@[j])),maximum){num::sum(offset,num::scaled(error,q@[j]))}else{maximum}),kind)==Some(r.unwrap()@[j]),
{
    if (error/0x10000000000000u64)%2048==2047 || (offset/0x10000000000000u64)%2048==2047 || (maximum/0x10000000000000u64)%2048==2047{return None;}
    let hardware=match verified_tiff_float::detect(){Some(h)=>h,None=>return four_software(error,offset,maximum,q,kind)};
    if kind==6 {
        let v=match verified_tiff_float::reconstruct4_f32(hardware,error,offset,maximum,q){Some(v)=>v,None=>return None};
        let result=[v[0] as u64,v[1] as u64,v[2] as u64,v[3] as u64];
        assert forall|j:int|0<=j<4 implies sample::storage(
            (if num::less(num::sum(offset,num::scaled(error,q@[j])),maximum){num::sum(offset,num::scaled(error,q@[j]))}else{maximum}),kind)==Some(result@[j]) by {
            let value=if num::less(num::sum(offset,num::scaled(error,q@[j])),maximum){num::sum(offset,num::scaled(error,q@[j]))}else{maximum};
            sample::float_storage(value,v@[j]);
            if j==0{}else if j==1{}else if j==2{}else{assert(j==3);}
        }
        return Some(result);
    }
    let v=match verified_tiff_float::reconstruct4(hardware,error,offset,maximum,q){Some(v)=>v,None=>return None};
    let result=match typed4(v,kind,hardware){Some(v)=>v,None=>return None};
    assert forall|j:int|0<=j<4 implies sample::storage(
        (if num::less(num::sum(offset,num::scaled(error,q@[j])),maximum){num::sum(offset,num::scaled(error,q@[j]))}else{maximum}),kind)==Some(result@[j]) by {assert(sample::storage(v@[j],kind)==Some(result@[j]));}
    Some(result)
}
#[inline(always)]
pub(super) fn prepare_values(error:u64,offset:u64,maximum:u64,q:&packed::Array,kind:usize,values:&mut[u64;256]) -> (r:bool)
    requires kind<8,q.n<=256,
    ensures r ==> forall|j:int|0<=j<q.n ==> sample::storage(
        (if num::less(num::sum(offset,num::scaled(error,q.data@[j])),maximum){num::sum(offset,num::scaled(error,q.data@[j]))}else{maximum}),kind)==Some(final(values)@[j]),
{
    let mut i=0usize;
    while i<q.n
        invariant i<=q.n<=256,kind<8,
            forall|j:int|0<=j<i ==> sample::storage(
                (if num::less(num::sum(offset,num::scaled(error,q.data@[j])),maximum){num::sum(offset,num::scaled(error,q.data@[j]))}else{maximum}),kind)==Some(values@[j]),
        decreases q.n-i,
    {
        if q.n-i>=4 {
            let input=[q.data[i],q.data[i+1],q.data[i+2],q.data[i+3]];
            let batch=four_fast(error,offset,maximum,input,kind);
            if batch.is_none(){return false;}
            let b=batch.unwrap();
            values[i]=b[0];values[i+1]=b[1];values[i+2]=b[2];values[i+3]=b[3];
            i+=4;
        }else{
            let v=num::minimum(num::plus(offset,num::scale(error,q.data[i])),maximum);
            let value=sample::stored(v,kind);if value.is_err(){return false;}
            values[i]=value.unwrap();i+=1;
        }
    }
    true
}

pub(super) proof fn cached_row(s:Seq<u8>,h:Header,t:Tile,m:Mode,q:Seq<u32>,valid:Seq<u8>,maximum:u64,values:Seq<u64>,row:usize,j:usize,before:Seq<u64>,after:Seq<u64>)
    requires t.valid(h),h.depth==1,row<t.h,j<=t.w,m.flag==1,q.len()==t.w as int*t.h,values.len()==256,
        forall|p:int|0<=p<h.width as int*h.height ==> mask::valid(valid,p),
        forall|j:int|0<=j<q.len() ==> sample::storage((if num::less(num::sum(m.offset,num::scaled(h.error,q[j])),maximum){num::sum(m.offset,num::scaled(h.error,q[j]))}else{maximum}),h.kind)==Some(values[j]),
        before.len()==after.len(),h.width as int*h.height<=before.len(),
        forall|i:int|0<=i<after.len() ==> after[i]==if (t.y as int+row)*h.width+t.x+j<=i<(t.y as int+row)*h.width+t.x+t.w {values[row as int*t.w+i-((t.y as int+row)*h.width+t.x)]}else{before[i]},
    ensures finish(s,h,t,m,q,valid,maximum,(row*t.w+j) as usize,m.at,(row*t.w+j) as usize,before,(256-row*t.w-j) as nat)==
        finish(s,h,t,m,q,valid,maximum,((row+1)*t.w) as usize,m.at,((row+1)*t.w) as usize,after,(256-(row+1)*t.w) as nat),
    decreases t.w-j,
{
    let start=row as int*t.w;let base=(t.y as int+row)*h.width+t.x;
    assert(t.w as int*t.h<=256 && (row as int+1)*t.w==row as int*t.w+t.w) by(nonlinear_arith)
        requires t.w<=16,t.h<=16;
    if j==t.w {assert(before =~= after);return;}
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(start+j,t.w as int,row as int,j as int);
    assert(t.pixel(h,start+j)==base+j && t.target(h,start+j)==base+j);
    assert(0<=base+j<h.width as int*h.height) by(nonlinear_arith)
        requires t.y+row<h.height,t.x+j<h.width,base+j==(t.y as int+row)*h.width+t.x+j,h.width>0;
    reveal_with_fuel(finish,1);reveal(value);
    assert(mask::valid(valid,base+j));
    assert(0<=start+j<t.w as int*t.h<=256) by(nonlinear_arith) requires 0<=row<t.h,0<=j<t.w,t.w>0,start==row as int*t.w,t.w as int*t.h<=256;
    assert(value(s,h,m,q,m.at,(start+j) as usize,maximum)==Some(Step{value:values[start+j],at:m.at,q:(start+j+1) as usize}));
    let next=before.update(base+j,values[start+j]);
    cached_row(s,h,t,m,q,valid,maximum,values,row,(j+1) as usize,next,after);
}
pub(super) open spec fn staged_at(h:Header,m:Mode,k:int) -> usize {if m.flag==0{(m.at as int+k*num::type_size(h.kind)) as usize}else{m.at}}
pub(super) open spec fn staged_q(m:Mode,k:int) -> usize {if m.flag==1{k as usize}else{0usize}}
pub(super) open spec fn staged_item(s:Seq<u8>,h:Header,m:Mode,q:Seq<u32>,maximum:u64,values:Seq<u64>,k:int) -> bool {
    value(s,h,m,q,staged_at(h,m,k),staged_q(m,k),maximum)==Some(Step{value:values[k],at:staged_at(h,m,k+1),q:staged_q(m,k+1)})
}
pub(super) open spec fn staged(s:Seq<u8>,h:Header,t:Tile,m:Mode,q:Seq<u32>,maximum:u64,values:Seq<u64>) -> bool {
    forall|k:int|0<=k<t.w as int*t.h ==> staged_item(s,h,m,q,maximum,values,k)
}
#[inline(always)]
pub(super) fn prepare_staged<const K:usize>(s:&[u8],h:Header,t:Tile,m:Mode,q:&packed::Array,maximum:u64,values:&mut[u64;256]) -> (r:Option<usize>)
    requires t.valid(h),K==h.kind,m.at<=s.len(),m.flag<4,q.n<=256,
    ensures r.is_some() ==> staged(s@,h,t,m,q.data@.take(q.n as int),maximum,final(values)@),
        r.is_some() ==> m.at<=r.unwrap()<=s.len() && r.unwrap()==staged_at(h,m,t.w as int*t.h),
        r.is_some() && m.flag==1 ==> q.n==t.w as int*t.h,
        r.is_some() && m.flag==0 ==> m.at as int+num::type_size(h.kind)*t.w*t.h<=s.len(),
{
    assert(t.w as int*t.h<=256) by(nonlinear_arith) requires t.w<=16,t.h<=16;
    let count=t.w*t.h;let size=num::size(K);
    assert(count as int*size<=2048) by(nonlinear_arith) requires count<=256,size<=8;
    if m.flag==1 {
        if q.n!=count || !prepare_values(h.error,m.offset,maximum,q,K,values){return None;}
        assert forall|k:int|0<=k<count implies staged_item(s@,h,m,q.data@.take(q.n as int),maximum,values@,k) by {reveal(value);}
        return Some(m.at);
    }
    if m.flag==0 && count*size>s.len()-m.at{return None;}
    let constant=if m.flag==3 {match sample::stored(m.offset,K){Ok(v)=>v,Err(_)=>return None}}else{0u64};
    let mut k=0usize;
    while k<count
        invariant t.valid(h),count==t.w as int*t.h,count<=256,k<=count,m.at<=s.len(),m.flag<4,m.flag!=1,q.n<=256,
            size==num::type_size(h.kind),1<=size<=8,m.flag==0 ==> m.at as int+count*size<=s.len(),
            m.flag==3 ==> sample::storage(m.offset,h.kind)==Some(constant),
            m.flag!=3 ==> constant==0,
            forall|j:int|0<=j<k ==> staged_item(s@,h,m,q.data@.take(q.n as int),maximum,values@,j),
        decreases count-k,
    {
        let ghost before=values@;
        let v=if m.flag==0 {
            assert(m.at as int+k*size+size<=s.len()) by(nonlinear_arith) requires k<count,size>0,m.at as int+count*size<=s.len();
            match ns::read_word(s,m.at+k*size,size,true){Ok(v)=>v,Err(_)=>return None}
        }else{constant};
        values[k]=v;
        assert forall|j:int|0<=j<k as int+1 implies staged_item(s@,h,m,q.data@.take(q.n as int),maximum,values@,j) by {
            if j==k {
                reveal(value);
                assert(m.at as int+(k as int+1)*size==m.at as int+k*size+size) by(nonlinear_arith);
                if m.flag==0 {
                    assert(m.at as int+(k as int+1)*size<=s.len()) by(nonlinear_arith) requires k<count,size>0,m.at as int+count*size<=s.len();
                    assert(staged_at(h,m,k as int)==m.at as int+k*size);
                    assert(staged_at(h,m,k as int+1)==m.at as int+k*size+size);
                    assert(v as int==ns::word(s@,(m.at as int+k*size) as int,size,true));
                }else if m.flag==2 {assert(v==0);}else{assert(m.flag==3);assert(sample::storage(m.offset,h.kind)==Some(v));}
            }
            else {assert(staged_item(s@,h,m,q.data@.take(q.n as int),maximum,before,j));assert(values@[j]==before[j]);}
        }
        k+=1;
    }
    assert(num::type_size(h.kind)*t.w*t.h==count as int*size) by(nonlinear_arith)
        requires count==t.w as int*t.h,size==num::type_size(h.kind);
    if m.flag==0 {Some(m.at+count*size)}else{Some(m.at)}
}
pub(super) proof fn staged_row(s:Seq<u8>,h:Header,t:Tile,m:Mode,q:Seq<u32>,valid:Seq<u8>,maximum:u64,values:Seq<u64>,row:usize,j:usize,before:Seq<u64>,after:Seq<u64>)
    requires t.valid(h),h.depth==1,row<t.h,j<=t.w,m.flag<4,values.len()==256,
        staged(s,h,t,m,q,maximum,values),m.flag==1 ==> q.len()==t.w as int*t.h,
        m.flag==0 ==> m.at as int+num::type_size(h.kind)*t.w*t.h<=s.len(),
        forall|p:int|0<=p<h.width as int*h.height ==> mask::valid(valid,p),
        before.len()==after.len(),h.width as int*h.height<=before.len(),
        forall|i:int|0<=i<after.len() ==> after[i]==if (t.y as int+row)*h.width+t.x+j<=i<(t.y as int+row)*h.width+t.x+t.w {values[row as int*t.w+i-((t.y as int+row)*h.width+t.x)]}else{before[i]},
    ensures finish(s,h,t,m,q,valid,maximum,(row*t.w+j) as usize,staged_at(h,m,row as int*t.w+j),staged_q(m,row as int*t.w+j),before,(256-row*t.w-j) as nat)==
        finish(s,h,t,m,q,valid,maximum,((row+1)*t.w) as usize,staged_at(h,m,(row as int+1)*t.w),staged_q(m,(row as int+1)*t.w),after,(256-(row+1)*t.w) as nat),
    decreases t.w-j,
{
    let start=row as int*t.w;let base=(t.y as int+row)*h.width+t.x;
    assert(t.w as int*t.h<=256 && (row as int+1)*t.w==row as int*t.w+t.w) by(nonlinear_arith) requires t.w<=16,t.h<=16;
    if j==t.w {assert(before =~= after);return;}
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(start+j,t.w as int,row as int,j as int);
    assert(t.pixel(h,start+j)==base+j && t.target(h,start+j)==base+j);
    assert(0<=base+j<h.width as int*h.height) by(nonlinear_arith)
        requires t.y+row<h.height,t.x+j<h.width,base+j==(t.y as int+row)*h.width+t.x+j,h.width>0;
    assert(0<=start+j<t.w as int*t.h<=256) by(nonlinear_arith) requires 0<=row<t.h,0<=j<t.w,t.w>0,start==row as int*t.w,t.w as int*t.h<=256;
    reveal_with_fuel(finish,1);
    assert(mask::valid(valid,base+j));assert(staged_item(s,h,m,q,maximum,values,start+j));
    let next=before.update(base+j,values[start+j]);
    staged_row(s,h,t,m,q,valid,maximum,values,row,(j+1) as usize,next,after);
}
// Four reconstructed values refine the same per-pixel finish model without
// materializing a whole micro-block of native words.
pub(super) proof fn quantized_span(s:Seq<u8>,h:Header,t:Tile,m:Mode,q:Seq<u32>,valid:Seq<u8>,maximum:u64,bits:[u64;4],row:usize,col:usize,j:usize,before:Seq<u64>,after:Seq<u64>)
    requires t.valid(h),h.depth==1,row<t.h,col as int+4<=t.w,j<=4,m.flag==1,q.len()==t.w as int*t.h,
        forall|p:int|0<=p<h.width as int*h.height ==> mask::valid(valid,p),
        forall|i:int|0<=i<4 ==> sample::storage((if num::less(num::sum(m.offset,num::scaled(h.error,q[row as int*t.w+col+i])),maximum){num::sum(m.offset,num::scaled(h.error,q[row as int*t.w+col+i]))}else{maximum}),h.kind)==Some(bits@[i]),
        before.len()==after.len(),h.width as int*h.height<=before.len(),
        forall|i:int|0<=i<after.len() ==> after[i]==if (t.y as int+row)*h.width+t.x+col+j<=i<(t.y as int+row)*h.width+t.x+col+4 {bits@[i-((t.y as int+row)*h.width+t.x+col)]}else{before[i]},
    ensures finish(s,h,t,m,q,valid,maximum,(row*t.w+col+j) as usize,m.at,(row*t.w+col+j) as usize,before,(256-row*t.w-col-j) as nat)==
        finish(s,h,t,m,q,valid,maximum,(row*t.w+col+4) as usize,m.at,(row*t.w+col+4) as usize,after,(256-row*t.w-col-4) as nat),
    decreases 4-j,
{
    let start=row as int*t.w+col;let base=(t.y as int+row)*h.width+t.x+col;
    assert(t.w as int*t.h<=256) by(nonlinear_arith) requires t.w<=16,t.h<=16;
    if j==4 {assert(before =~= after);return;}
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(start+j,t.w as int,row as int,col as int+j);
    assert(t.pixel(h,start+j)==base+j && t.target(h,start+j)==base+j);
    assert(0<=base+j<h.width as int*h.height) by(nonlinear_arith)
        requires t.y+row<h.height,t.x+col+j<h.width,base+j==(t.y as int+row)*h.width+t.x+col+j,h.width>0;
    assert(0<=start+j<t.w as int*t.h<=256) by(nonlinear_arith)
        requires 0<=row<t.h,0<=col+j<t.w,t.w>0,start==row as int*t.w+col,t.w as int*t.h<=256;
    reveal_with_fuel(finish,1);reveal(value);assert(mask::valid(valid,base+j));
    assert(value(s,h,m,q,m.at,(start+j) as usize,maximum)==Some(Step{value:bits@[j as int],at:m.at,q:(start+j+1) as usize}));
    let next=before.update(base+j,bits@[j as int]);
    quantized_span(s,h,t,m,q,valid,maximum,bits,row,col,(j+1) as usize,next,after);
}

}
