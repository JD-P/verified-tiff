//! Context propagation and residual reconstruction for one VP8 macroblock.
use super::*;
use crate::vp8_bool as ar;
use crate::vp8_coeff as co;
use crate::vp8_quant as q;
use crate::vp8_transform as tx;
verus! {
#[derive(Clone,Copy)]
pub(super) struct Residual {pub reader:ar::Reader,pub top:[bool;9],pub left:[bool;9],pub dc:[i32;16],pub blocks:[[i32;16];24],pub shapes:[u8;24],pub empty:bool}
pub(super) struct Model {pub reader:ar::Reader,pub top:Seq<u8>,pub left:Seq<u8>,pub dc:Seq<i32>,pub blocks:Seq<Seq<i32>>,pub empty:bool}
pub(super) open spec fn flags_model(v:[bool;9]) -> Seq<u8> {Seq::new(9,|i:int|if v@[i]{1u8}else{0u8})}
#[inline(always)]
fn set_flag(v:&mut[bool;9],i:usize,value:bool)
    requires i<9,
    ensures flags_model(*final(v))==flags_model(*old(v)).update(i as int,if value{1u8}else{0u8}),
{
    v[i]=value;
    assert(flags_model(*v) =~= flags_model(*old(v)).update(i as int,if value{1u8}else{0u8}));
}
#[inline(always)]
fn flags(v:[u8;9]) -> (r:[bool;9])
    requires forall|i:int|0<=i<9 ==> #[trigger] v@[i]<=1,
    ensures flags_model(r)==v@,
{
    let r=[v[0]!=0,v[1]!=0,v[2]!=0,v[3]!=0,v[4]!=0,v[5]!=0,v[6]!=0,v[7]!=0,v[8]!=0];
    assert forall|i:int|0<=i<9 implies #[trigger] flags_model(r)[i]==v@[i] by {
        if i==0 {}else if i==1 {}else if i==2 {}else if i==3 {}else if i==4 {}else if i==5 {}else if i==6 {}else if i==7 {}else{}
    }
    assert(flags_model(r) =~= v@);r
}
#[inline(always)]
pub(super) fn bytes(v:[bool;9]) -> (r:[u8;9])
    ensures r@==flags_model(v),forall|i:int|0<=i<9 ==> #[trigger] r@[i]<=1,
{
    let r=[if v[0]{1u8}else{0},if v[1]{1}else{0},if v[2]{1}else{0},if v[3]{1}else{0},if v[4]{1}else{0},if v[5]{1}else{0},if v[6]{1}else{0},if v[7]{1}else{0},if v[8]{1}else{0}];
    assert forall|i:int|0<=i<9 implies #[trigger] r@[i]==flags_model(v)[i] && r@[i]<=1 by {
        if i==0 {}else if i==1 {}else if i==2 {}else if i==3 {}else if i==4 {}else if i==5 {}else if i==6 {}else if i==7 {}else{}
    }
    assert(r@ =~= flags_model(v));r
}
impl Residual {
    pub(super) open spec fn model(self) -> Model {Model {reader:self.reader,top:flags_model(self.top),left:flags_model(self.left),dc:self.dc@,blocks:Seq::new(24,|i:int|self.blocks[i]@),empty:self.empty}}
    pub(super) open spec fn valid(self,s:Seq<u8>) -> bool {
        self.reader.valid(s) &&
        (forall|i:int|0<=i<16 ==> -32768<=#[trigger] self.dc@[i]<=32767) &&
        (forall|i:int,j:int|0<=i<24 && 0<=j<16 ==> -32768<=#[trigger] self.blocks[i][j]<=32767) &&
        (forall|i:int|0<=i<24 ==> #[trigger] self.shapes@[i]<=2) &&
        (forall|i:int,j:int|0<=i<24 && 0<=j<16 && (self.shapes@[i]==0 || self.shapes@[i]==1 && j>0) ==> #[trigger] self.blocks[i][j]==0)
    }
}
pub(super) open spec fn initial(r:ar::Reader,top:Seq<u8>,left:Seq<u8>) -> Model {Model {reader:r,top,left,dc:Seq::new(16,|i:int|0i32),blocks:Seq::new(24,|i:int|Seq::new(16,|j:int|0i32)),empty:true}}
pub(super) fn start(r:ar::Reader,top:[u8;9],left:[u8;9]) -> (v:Residual)
    requires forall|i:int|0<=i<9 ==> #[trigger] top@[i]<=1,forall|i:int|0<=i<9 ==> #[trigger] left@[i]<=1,
    ensures v.model()==initial(r,top@,left@),v.reader==r,flags_model(v.top)==top@,flags_model(v.left)==left@,v.empty,forall|b:int|0<=b<24 ==> #[trigger] v.shapes@[b]==0,
        forall|i:int|0<=i<16 ==> #[trigger] v.dc@[i]==0,forall|i:int,j:int|0<=i<24 && 0<=j<16 ==> #[trigger] v.blocks[i][j]==0,
{let tf=flags(top);let lf=flags(left);let v=Residual {reader:r,top:tf,left:lf,dc:[0i32;16],blocks:[[0i32;16];24],shapes:[0u8;24],empty:true};assert forall|i:int|0<=i<24 implies v.model().blocks[i]==initial(r,top@,left@).blocks[i] by {assert(v.blocks[i]@ =~= Seq::new(16,|j:int|0i32));}
 assert(v.model().blocks =~= initial(r,top@,left@).blocks);assert(v.dc@ =~= initial(r,top@,left@).dc);v}
#[inline(always)]
fn reset(r:ar::Reader,top:[u8;9],left:[u8;9],m:&mut Residual)
    requires forall|i:int|0<=i<9 ==> #[trigger] top@[i]<=1,forall|i:int|0<=i<9 ==> #[trigger] left@[i]<=1,
    ensures final(m).model()==initial(r,top@,left@),final(m).reader==r,flags_model(final(m).top)==top@,flags_model(final(m).left)==left@,final(m).empty,
        forall|b:int|0<=b<24 ==> #[trigger] final(m).shapes@[b]==0,
        forall|i:int|0<=i<16 ==> #[trigger] final(m).dc@[i]==0,
        forall|i:int,j:int|0<=i<24 && 0<=j<16 ==> #[trigger] final(m).blocks[i][j]==0,
{
    m.reader=r;m.top=flags(top);m.left=flags(left);m.dc=[0i32;16];m.blocks=[[0i32;16];24];m.shapes=[0u8;24];m.empty=true;
    assert forall|i:int|0<=i<24 implies m.model().blocks[i]==initial(r,top@,left@).blocks[i] by {assert(m.blocks[i]@ =~= Seq::new(16,|j:int|0i32));}
    assert(m.model().blocks =~= initial(r,top@,left@).blocks);assert(m.dc@ =~= initial(r,top@,left@).dc);
}
pub(super) open spec fn dc_stage(s:Seq<u8>,h:Seq<i32>,segment:usize,small:bool,m:Model) -> Option<Model> {
    if small{Some(m)}else{
        let state=co::State {reader:m.reader,n:0,ctx:(m.top[8]+m.left[8]) as usize,zero:false,done:false};
        let d=co::finish(s,h,1,q::factor(h,segment,1,false),q::factor(h,segment,1,true),state,Seq::new(16,|i:int|0i32),17);
        if d.is_none(){None}else{
            let nz=if d.unwrap().0.n>0{1u8}else{0u8};
            Some(Model {reader:d.unwrap().0.reader,top:m.top.update(8,nz),left:m.left.update(8,nz),
                dc:Seq::new(16,|i:int|tx::sample(d.unwrap().1,i,true)),..m})
        }
    }
}
fn dc(s:&[u8],h:&[i32;1096],segment:usize,small:bool,m:&mut Residual) -> (res:Result<(),Error>)
    requires old(m).valid(s@),segment<4,forall|i:int|0<=i<1096 ==> -255<=#[trigger] h@[i]<=255,
    ensures res.is_ok()==dc_stage(s@,h@,segment,small,old(m).model()).is_some(),
        res.is_ok() ==> final(m).model()==dc_stage(s@,h@,segment,small,old(m).model()).unwrap() && final(m).valid(s@),
        final(m).blocks==old(m).blocks,final(m).shapes==old(m).shapes,
{
    if small{return Ok(());}
    let ghost before=m.model();
    let mut c=[0i32;16];assert(c@ =~= Seq::new(16,|i:int|0i32));let q0=q::scale(h,segment,1,false);let q1=q::scale(h,segment,1,true);
    let n=co::decode(s,&mut m.reader,h,1,(if m.top[8]{1usize}else{0})+(if m.left[8]{1usize}else{0}),0,q0,q1,&mut c)?;
    let d=tx::transform(&c,true);set_flag(&mut m.top,8,n>0);set_flag(&mut m.left,8,n>0);m.dc=d;
    assert(m.dc@ =~= Seq::new(16,|i:int|tx::sample(c@,i,true)));
    assert(m.model().top =~= before.top.update(8,if n>0{1u8}else{0u8}));
    assert(m.model().left =~= before.left.update(8,if n>0{1u8}else{0u8}));
    assert(m.model().blocks =~= before.blocks);Ok(())
}
pub(super) open spec fn coordinates(i:usize) -> (usize,usize,usize) {
    if i<16{((i%4) as usize,(i/4) as usize,0usize)}else{
        let base=4+(i-16)/4*2;((base+i%2) as usize,(base+(i%4)/2) as usize,2usize)
    }
}
#[inline(always)]
fn location(i:usize) -> (r:(usize,usize,usize))
    requires i<24,
    ensures r==coordinates(i),r.0<8,r.1<8,r.2==0 || r.2==2,
{
    if i<16{(i%4,i/4,0)}else{let base=4+(i-16)/4*2;(base+i%2,base+(i%4)/2,2)}
}
pub(super) open spec fn advance(s:Seq<u8>,h:Seq<i32>,segment:usize,small:bool,m:Model,i:usize) -> Option<Model> {
    let xy=coordinates(i);let first=if i<16 && !small{1usize}else{0usize};let kind=if i>=16{2usize}else if small{3usize}else{0usize};
    let c=Seq::new(16,|k:int|if k==0 && i<16{m.dc[i as int]}else{0i32});
    let state=co::State {reader:m.reader,n:first,ctx:(m.top[xy.0 as int]+m.left[xy.1 as int]) as usize,zero:false,done:false};
    let d=co::finish(s,h,kind,q::factor(h,segment,xy.2,false),q::factor(h,segment,xy.2,true),state,c,17);
    if d.is_none(){None}else{
        let n=d.unwrap().0.n;let nz=if n>first{1u8}else{0u8};
        Some(Model {reader:d.unwrap().0.reader,top:m.top.update(xy.0 as int,nz),left:m.left.update(xy.1 as int,nz),
            blocks:m.blocks.update(i as int,d.unwrap().1),empty:m.empty && n<=1 && d.unwrap().1[0]==0,..m})
    }
}
fn block<const KIND:usize,const FIRST:usize>(s:&[u8],h:&[i32;1096],segment:usize,small:bool,m:&mut Residual,i:usize,scales:&[u16;4]) -> (res:Result<(),Error>)
    requires old(m).valid(s@),segment<4,i<24,forall|k:int|0<=k<16 ==> #[trigger] old(m).blocks[i as int][k]==0,forall|j:int|0<=j<1096 ==> -255<=#[trigger] h@[j]<=255,
        scales@[0]==q::factor(h@,segment,0,false),scales@[1]==q::factor(h@,segment,0,true),
        scales@[2]==q::factor(h@,segment,2,false),scales@[3]==q::factor(h@,segment,2,true),
        KIND==if i>=16{2usize}else if small{3usize}else{0usize},FIRST==if i<16 && !small{1usize}else{0usize},
    ensures res.is_ok()==advance(s@,h@,segment,small,old(m).model(),i).is_some(),
        res.is_ok() ==> final(m).model()==advance(s@,h@,segment,small,old(m).model(),i).unwrap() && final(m).valid(s@),
        forall|b:int,k:int|0<=b<24 && b!=i && 0<=k<16 ==> #[trigger] final(m).blocks[b][k]==old(m).blocks[b][k],
{
    let ghost before=m.model();
    let class=KIND;let original=i;
    assert(i&7usize<=7 && i&15usize<=15) by(bit_vector);
    let i=if class==2{(i&7)+16}else{i&15};
    assert(i==original) by(bit_vector) requires original<24,class==if original>=16{2usize}else if small{3usize}else{0usize},i==if class==2{((original&7)+16) as usize}else{original&15};
    let (x,y,source_plane)=location(i);let plane=if KIND==2{2usize}else{0usize};assert(plane==source_plane);
    let first=FIRST;let kind=KIND;
    if KIND!=2{m.blocks[i][0]=m.dc[i];}
    let ghost initial=m.blocks[i as int]@;
    assert(initial =~= Seq::new(16,|k:int|if k==0 && i<16{m.dc@[i as int]}else{0i32}));
    let q0=scales[plane];let q1=scales[plane+1];
    let n=co::decode(s,&mut m.reader,h,kind,(if m.top[x]{1usize}else{0})+(if m.left[y]{1usize}else{0}),first,q0,q1,&mut m.blocks[i])?;
    set_flag(&mut m.top,x,n>first);set_flag(&mut m.left,y,n>first);m.shapes[i]=if n<=1 {if m.blocks[i][0]==0 {0}else{1}}else{2};m.empty=m.empty && n<=1 && m.blocks[i][0]==0;
    assert(m.model().top =~= before.top.update(x as int,if n>first{1u8}else{0u8}));
    assert(m.model().left =~= before.left.update(y as int,if n>first{1u8}else{0u8}));
    assert(m.model().blocks =~= before.blocks.update(i as int,m.blocks[i as int]@));Ok(())
}
#[verifier::opaque]
pub(super) open spec fn finish(s:Seq<u8>,h:Seq<i32>,segment:usize,small:bool,m:Model,i:usize,fuel:nat) -> Option<Model> decreases fuel {
    if i==24{Some(m)}else if fuel==0{None}else{
        let next=advance(s,h,segment,small,m,i);if next.is_none(){None}else{finish(s,h,segment,small,next.unwrap(),(i+1) as usize,(fuel-1) as nat)}
    }
}
pub(super) open spec fn decoded(s:Seq<u8>,h:Seq<i32>,segment:usize,small:bool,skip:bool,r:ar::Reader,top:Seq<u8>,left:Seq<u8>) -> Option<Model> {
    let m=initial(r,top,left);
    if skip{Some(Model {top:Seq::new(9,|i:int|if i==8 && small{top[i]}else{0u8}),left:Seq::new(9,|i:int|if i==8 && small{left[i]}else{0u8}),..m})}
    else{let d=dc_stage(s,h,segment,small,m);if d.is_none(){None}else{finish(s,h,segment,small,d.unwrap(),0,24)}}
}
#[inline(always)]
#[verifier::spinoff_prover]
pub(super) fn decode(s:&[u8],h:&[i32;1096],segment:usize,small:bool,skip:bool,r:ar::Reader,top:[u8;9],left:[u8;9],m:&mut Residual) -> (res:Result<(),Error>)
    requires r.valid(s@),segment<4,forall|j:int|0<=j<1096 ==> -255<=#[trigger] h@[j]<=255,
        forall|i:int|0<=i<9 ==> #[trigger] top@[i]<=1,forall|i:int|0<=i<9 ==> #[trigger] left@[i]<=1,
    ensures res.is_ok()==decoded(s@,h@,segment,small,skip,r,top@,left@).is_some(),
        res.is_ok() ==> final(m).model()==decoded(s@,h@,segment,small,skip,r,top@,left@).unwrap() && final(m).valid(s@),
{
    reset(r,top,left,m);assert(m.valid(s@));
    if skip{
        let mut i=0usize;
        while i<9
            invariant i<=9,m.reader==r,m.dc@==initial(r,top@,left@).dc,m.model().blocks==initial(r,top@,left@).blocks,m.empty,
                forall|j:int|0<=j<9 ==> #[trigger] flags_model(m.top)[j]==(if j<i && (j!=8 || !small){0u8}else{top@[j]}),
                forall|j:int|0<=j<9 ==> #[trigger] flags_model(m.left)[j]==(if j<i && (j!=8 || !small){0u8}else{left@[j]}),
                forall|j:int|0<=j<9 ==> #[trigger] top@[j]<=1,forall|j:int|0<=j<9 ==> #[trigger] left@[j]<=1,r.valid(s@),
                forall|b:int|0<=b<24 ==> #[trigger] m.shapes@[b]==0,
            decreases 9-i,
        {if i!=8 || !small{set_flag(&mut m.top,i,false);set_flag(&mut m.left,i,false);}i=i+1;}
        assert(flags_model(m.top) =~= decoded(s@,h@,segment,small,skip,r,top@,left@).unwrap().top);
        assert(flags_model(m.left) =~= decoded(s@,h@,segment,small,skip,r,top@,left@).unwrap().left);
        assert(m.model().blocks =~= initial(r,top@,left@).blocks);return Ok(());
    }
    dc(s,h,segment,small,m)?;
    let scales=[q::scale(h,segment,0,false),q::scale(h,segment,0,true),q::scale(h,segment,2,false),q::scale(h,segment,2,true)];
    let ghost goal=decoded(s@,h@,segment,small,skip,r,top@,left@);let mut i=0usize;
    loop
        invariant i<=24,m.valid(s@),segment<4,!skip,goal==decoded(s@,h@,segment,small,skip,r,top@,left@),
            goal==finish(s@,h@,segment,small,m.model(),i,(24-i) as nat),
            forall|b:int,k:int|i<=b<24 && 0<=k<16 ==> #[trigger] m.blocks[b][k]==0,
            forall|j:int|0<=j<1096 ==> -255<=#[trigger] h@[j]<=255,
            scales@[0]==q::factor(h@,segment,0,false),scales@[1]==q::factor(h@,segment,0,true),
            scales@[2]==q::factor(h@,segment,2,false),scales@[3]==q::factor(h@,segment,2,true),
        decreases 24-i,
    {
        reveal_with_fuel(finish,1);if i==24{return Ok(());}
        if i<16 {
            if small{block::<3,0>(s,h,segment,small,m,i,&scales)?;}else{block::<0,1>(s,h,segment,small,m,i,&scales)?;}
        }else{block::<2,0>(s,h,segment,small,m,i,&scales)?;}
        i=i+1;
    }
}
}
