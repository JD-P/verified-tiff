// Bounded RFC 1950/1951 interpreter. The model uses unbounded byte strings;
// the executable refines them with a fixed 32 KiB circular history.
use super::*;
use crate::deflate_bits::*;
use crate::deflate_header::*;
verus! {

pub(super) open spec fn lb(c:int) -> int {
    seq![3int,4,5,6,7,8,9,10,11,13,15,17,19,23,27,31,35,43,51,59,67,83,99,115,131,163,195,227,258][c-257]
}
pub(super) open spec fn lext(c:int) -> int {if c<=264 || c==285 {0} else {(c-261)/4}}
pub(super) open spec fn db(c:int) -> int {
    seq![1int,2,3,4,5,7,9,13,17,25,33,49,65,97,129,193,257,385,513,769,1025,1537,2049,3073,4097,6145,8193,12289,16385,24577][c]
}
pub(super) open spec fn dext(c:int) -> int {if c<4 {0} else {c/2-1}}
fn length_info(c:usize) -> (r:(usize,usize))
    requires 257<=c<=285,
    ensures r.0==lb(c as int),r.1==lext(c as int),3<=r.0<=258,r.1<=5,r.0+pow(r.1 as int)-1<=258,
{
    let base=&[3usize,4,5,6,7,8,9,10,11,13,15,17,19,23,27,31,35,43,51,59,67,83,99,115,131,163,195,227,258];
    (base[c-257],if c<=264 || c==285 {0} else {(c-261)/4})
}
fn distance_info(c:usize) -> (r:(usize,usize))
    requires c<30,
    ensures r.0==db(c as int),r.1==dext(c as int),1<=r.0<=24577,r.1<=13,r.0+pow(r.1 as int)-1<=32768,
{
    let base=&[1usize,2,3,4,5,7,9,13,17,25,33,49,65,97,129,193,257,385,513,769,1025,1537,2049,3073,4097,6145,8193,12289,16385,24577];
    (base[c],if c<4 {0} else {c/2-1})
}
pub(super) open spec fn adler1(b:Seq<u8>) -> int decreases b.len() {
    if b.len()==0 {1} else {(adler1(b.drop_last())+b.last() as int)%65521}
}
pub(super) open spec fn adler2(b:Seq<u8>) -> int decreases b.len() {
    if b.len()==0 {0} else {(adler2(b.drop_last())+adler1(b))%65521}
}
proof fn adler_byte(prefix:Seq<u8>, byte:u8, a:int, b:int)
    requires a%65521==adler1(prefix), b%65521==adler2(prefix),
    ensures (a+byte)%65521==adler1(prefix.push(byte)), (b+a+byte)%65521==adler2(prefix.push(byte)),
{
    assert(prefix.push(byte).drop_last() =~= prefix);
    assert((a+byte)%65521==(a%65521+byte as int)%65521);
    assert((b+a+byte)%65521==(b%65521+(a+byte)%65521)%65521);
}

/// The fixed-value SIMD sums refine sixteen ordinary Adler byte steps.
proof fn adler_span(history:Seq<u8>,bytes:Seq<u8>,n:nat,a:int,b:int)
    requires n<=bytes.len(),a%65521==adler1(history),b%65521==adler2(history),
    ensures (a+verified_tiff_simd::byte_sum(bytes,n))%65521==adler1(history+bytes.take(n as int)),
        (b+n*a+verified_tiff_simd::weighted_sum(bytes,n))%65521==adler2(history+bytes.take(n as int)),
    decreases n,
{
    reveal_with_fuel(verified_tiff_simd::byte_sum,1);
    reveal_with_fuel(verified_tiff_simd::weighted_sum,1);
    if n==0 {assert(history+bytes.take(0) =~= history);}
    else {
        adler_span(history,bytes,(n-1) as nat,a,b);
        let prior=history+bytes.take(n as int-1);
        let aa=a+verified_tiff_simd::byte_sum(bytes,(n-1) as nat);
        let bb=b+(n-1)*a+verified_tiff_simd::weighted_sum(bytes,(n-1) as nat);
        adler_byte(prior,bytes[n as int-1],aa,bb);
        assert(prior.push(bytes[n as int-1]) =~= history+bytes.take(n as int));
        reveal_with_fuel(verified_tiff_simd::byte_sum,1);
        reveal_with_fuel(verified_tiff_simd::weighted_sum,1);
        assert(bb+aa+bytes[n as int-1]==b+n*a+verified_tiff_simd::weighted_sum(bytes,n)) by(nonlinear_arith)
            requires bb==b+(n-1)*a+verified_tiff_simd::weighted_sum(bytes,(n-1) as nat),aa==a+verified_tiff_simd::byte_sum(bytes,(n-1) as nat),n>0,
                verified_tiff_simd::weighted_sum(bytes,n)==verified_tiff_simd::weighted_sum(bytes,(n-1) as nat)+verified_tiff_simd::byte_sum(bytes,n),
                verified_tiff_simd::byte_sum(bytes,n)==verified_tiff_simd::byte_sum(bytes,(n-1) as nat)+bytes[n as int-1];
    }
}
proof fn zero_extension(bytes:Seq<u8>,cut:nat,n:nat)
    requires cut<=n<=bytes.len(),forall|j:int|cut<=j<n ==> #[trigger] bytes[j]==0,
    ensures verified_tiff_simd::byte_sum(bytes,n)==verified_tiff_simd::byte_sum(bytes,cut),
        verified_tiff_simd::weighted_sum(bytes,n)==verified_tiff_simd::weighted_sum(bytes,cut)+(n-cut)*verified_tiff_simd::byte_sum(bytes,cut),
    decreases n-cut,
{
    if n>cut {
        zero_extension(bytes,cut,(n-1) as nat);
        reveal_with_fuel(verified_tiff_simd::byte_sum,1);reveal_with_fuel(verified_tiff_simd::weighted_sum,1);
        assert(bytes[n as int-1]==0);
        assert(verified_tiff_simd::weighted_sum(bytes,n)==verified_tiff_simd::weighted_sum(bytes,cut)+(n-cut)*verified_tiff_simd::byte_sum(bytes,cut)) by(nonlinear_arith)
            requires verified_tiff_simd::weighted_sum(bytes,n)==verified_tiff_simd::weighted_sum(bytes,(n-1) as nat)+verified_tiff_simd::byte_sum(bytes,n),
                verified_tiff_simd::byte_sum(bytes,n)==verified_tiff_simd::byte_sum(bytes,cut),
                verified_tiff_simd::weighted_sum(bytes,(n-1) as nat)==verified_tiff_simd::weighted_sum(bytes,cut)+(n-1-cut)*verified_tiff_simd::byte_sum(bytes,cut),n>cut;
    }else{
        assert(n==cut);
        assert((n-cut)*verified_tiff_simd::byte_sum(bytes,cut)==0) by(nonlinear_arith) requires n==cut;
    }
}
proof fn sum_bounds(bytes:Seq<u8>,n:nat)
    requires n<=bytes.len(),
    ensures 0<=verified_tiff_simd::byte_sum(bytes,n)<=n*255,0<=verified_tiff_simd::weighted_sum(bytes,n),
        2*verified_tiff_simd::weighted_sum(bytes,n)<=255*n*(n+1),
    decreases n,
{
    reveal_with_fuel(verified_tiff_simd::byte_sum,1);reveal_with_fuel(verified_tiff_simd::weighted_sum,1);
    if n>0 {
        sum_bounds(bytes,(n-1) as nat);
        assert(2*verified_tiff_simd::weighted_sum(bytes,n)<=255*n*(n+1)) by(nonlinear_arith)
            requires 2*verified_tiff_simd::weighted_sum(bytes,(n-1) as nat)<=255*(n-1)*n,
                verified_tiff_simd::weighted_sum(bytes,n)==verified_tiff_simd::weighted_sum(bytes,(n-1) as nat)+verified_tiff_simd::byte_sum(bytes,n),
                0<=verified_tiff_simd::byte_sum(bytes,n)<=n*255,n>0;
    }
}
/// Twice the largest unreduced Adler B value after `p` bytes. Keeping the
/// factor of two makes the triangular byte-weight bound exact in invariants.
pub(super) open spec fn checksum_b_bound(p:int) -> int {
    131040 + 131040*p + 255*p*(p+1)
}
proof fn checksum_b_fits(p:int,b:int)
    requires 0<=p<=4096,0<=b,2*b<=checksum_b_bound(p),
    ensures b<=usize::MAX,
{
    reveal(checksum_b_bound);
    assert(0<=4096-p && 0<=4097+p);
    assert(0<=(4096-p)*(4097+p)) by(nonlinear_arith)
        requires 0<=4096-p,0<=4097+p;
    assert(p*(p+1)<=4096*4097) by(nonlinear_arith)
        requires 0<=(4096-p)*(4097+p);
    assert(checksum_b_bound(p)<=4816105440) by(nonlinear_arith)
        requires p<=4096,p*(p+1)<=4096*4097;
    assert(2*b<=4816105440);
    assert(b<=2408052720) by(nonlinear_arith) requires 2*b<=4816105440;
    assert(2408052720<=usize::MAX);
}
#[inline(always)]
fn checksum_eight(bytes:&[u8],a:usize,b:usize,pending:usize,Ghost(history):Ghost<Seq<u8>>) -> (r:(usize,usize))
    requires bytes.len()==8,pending+8<=4096,a<=65520+pending*255,
        2*(b as int)<=checksum_b_bound(pending as int),
        a%65521==adler1(history),b%65521==adler2(history),
    ensures r.0<=65520+(pending+8)*255,
        2*(r.1 as int)<=checksum_b_bound((pending+8) as int),
        r.0%65521==adler1(history+bytes@),r.1%65521==adler2(history+bytes@),
{
    let input=[bytes[0],bytes[1],bytes[2],bytes[3],bytes[4],bytes[5],bytes[6],bytes[7],0u8,0,0,0,0,0,0,0];
    let sums=verified_tiff_simd::adler16(input);
    proof {
        assert forall|j:int|8<=j<16 implies input@[j]==0 by {if j==8{}else if j==9{}else if j==10{}else if j==11{}else if j==12{}else if j==13{}else if j==14{}else{assert(j==15);}}
        zero_extension(input@,8,16);sum_bounds(input@,8);adler_span(history,input@,8,a as int,b as int);
        assert(input@.take(8) =~= bytes@);
    }
    let ghost total=verified_tiff_simd::byte_sum(input@,8);
    let ghost weighted=verified_tiff_simd::weighted_sum(input@,8);
    assert(sums.0 as int==total);
    assert(sums.1 as int==weighted+8*total);
    assert(0<=total<=2040);
    assert(0<=weighted<=9180) by(nonlinear_arith) requires 0<=weighted,2*weighted<=255*8*9;
    assert(sums.0<=2040 && 8*sums.0 as int<=sums.1 && sums.1 as int-8*sums.0<=9180);
    let weight=sums.1-8*sums.0;
    assert(2*(b as int+8*a+weight)<=checksum_b_bound((pending+8) as int)) by(nonlinear_arith)
        requires 2*(b as int)<=checksum_b_bound(pending as int),
            a<=65520+pending*255,2*weight<=255*8*9;
    proof {checksum_b_fits((pending+8) as int,b as int+8*a+weight);}
    (a+sums.0 as usize,b+8*a+weight as usize)
}
/// Four bytes advance B by four times the initial A plus their weighted sum.
#[inline(always)]
fn checksum_span(bytes:&[u8], mut a:usize, mut b:usize, pending:usize, Ghost(history):Ghost<Seq<u8>>) -> (r:(usize,usize))
    requires pending+bytes.len()<=4096, a<=65520+pending*255,
        2*(b as int)<=checksum_b_bound(pending as int),
        a%65521==adler1(history), b%65521==adler2(history),
    ensures r.0<=65520+(pending+bytes.len())*255,
        2*(r.1 as int)<=checksum_b_bound((pending+bytes.len()) as int),
        r.0%65521==adler1(history+bytes@), r.1%65521==adler2(history+bytes@),
{
    let mut i=0usize;
    while i<bytes.len()
        invariant i<=bytes.len(), pending+bytes.len()<=4096,
            a<=65520+(pending+i)*255,
            2*(b as int)<=checksum_b_bound((pending+i) as int),
            a%65521==adler1(history+bytes@.take(i as int)), b%65521==adler2(history+bytes@.take(i as int)),
        decreases bytes.len()-i,
    {
        let ghost prior=history+bytes@.take(i as int);
        if bytes.len()-i>=64 && verified_tiff_simd::available() {
            let span=&bytes[i..i+64];
            let input=[span[0],span[1],span[2],span[3],span[4],span[5],span[6],span[7],
                span[8],span[9],span[10],span[11],span[12],span[13],span[14],span[15],
                span[16],span[17],span[18],span[19],span[20],span[21],span[22],span[23],
                span[24],span[25],span[26],span[27],span[28],span[29],span[30],span[31],
                span[32],span[33],span[34],span[35],span[36],span[37],span[38],span[39],
                span[40],span[41],span[42],span[43],span[44],span[45],span[46],span[47],
                span[48],span[49],span[50],span[51],span[52],span[53],span[54],span[55],
                span[56],span[57],span[58],span[59],span[60],span[61],span[62],span[63]];
            assert(input@ =~= span@);
            let sums=verified_tiff_simd::adler64(input);
            proof {adler_span(prior,input@,64,a as int,b as int);}
            assert(input@.take(64) =~= input@);
            assert(prior+input@ =~= history+bytes@.take(i as int+64));
            assert((a as int+sums.0)%65521==adler1(history+bytes@.take(i as int+64)));
            assert((b as int+64*a+sums.1)%65521==adler2(history+bytes@.take(i as int+64)));
            assert(a as int+sums.0<=65520+(pending+i+64)*255);
            proof {sum_bounds(input@,64);}
            assert(2*(b as int+64*a+sums.1)<=checksum_b_bound((pending+i+64) as int)) by(nonlinear_arith)
                requires 2*(b as int)<=checksum_b_bound((pending+i) as int),
                    a<=65520+(pending+i)*255,2*(sums.1 as int)<=255*64*65;
            proof {checksum_b_fits((pending+i+64) as int,b as int+64*a+sums.1);}
            b+=64*a+sums.1 as usize;a+=sums.0 as usize;i+=64;
            continue;
        }
        if bytes.len()-i>=16 && verified_tiff_simd::available() {
            let span=&bytes[i..i+16];
            let input=[span[0],span[1],span[2],span[3],span[4],span[5],span[6],span[7],span[8],span[9],span[10],span[11],span[12],span[13],span[14],span[15]];
            assert(input@ =~= span@);
            let sums=verified_tiff_simd::adler16(input);
            proof {adler_span(prior,input@,16,a as int,b as int);}
            assert(input@.take(16) =~= input@);
            assert(prior+input@ =~= history+bytes@.take(i as int+16));
            assert((a as int+sums.0)%65521==adler1(history+bytes@.take(i as int+16)));
            assert((b as int+16*a+sums.1)%65521==adler2(history+bytes@.take(i as int+16)));
            assert(a as int+sums.0<=65520+(pending+i+16)*255);
            proof {sum_bounds(input@,16);}
            assert(2*(b as int+16*a+sums.1)<=checksum_b_bound((pending+i+16) as int)) by(nonlinear_arith)
                requires 2*(b as int)<=checksum_b_bound((pending+i) as int),
                    a<=65520+(pending+i)*255,2*(sums.1 as int)<=255*16*17;
            proof {checksum_b_fits((pending+i+16) as int,b as int+16*a+sums.1);}
            b+=16*a+sums.1 as usize;a+=sums.0 as usize;i+=16;
            continue;
        }
        if bytes.len()-i>=8 && verified_tiff_simd::available() {
            let span=&bytes[i..i+8];
            let (aa,bb)=checksum_eight(span,a,b,pending+i,Ghost(prior));
            assert(prior+span@ =~= history+bytes@.take(i as int+8));
            a=aa;b=bb;i+=8;continue;
        }
        let x=bytes[i] as usize;
        proof {adler_byte(prior,bytes@[i as int],a as int,b as int);}
        if bytes.len()-i>=4 {
            let y=bytes[i+1] as usize;
            let z=bytes[i+2] as usize;
            let t=bytes[i+3] as usize;
            proof {
                let p1=prior.push(x as u8);
                let p2=p1.push(y as u8);
                let p3=p2.push(z as u8);
                adler_byte(p1,y as u8,a as int+x,b as int+a+x);
                adler_byte(p2,z as u8,a as int+x+y,b as int+2*a+2*x+y);
                adler_byte(p3,t as u8,a as int+x+y+z,b as int+3*a+3*x+2*y+z);
                assert(p3.push(t as u8) =~= history+bytes@.take(i as int+4));
                assert(2*(4*x+3*y+2*z+t)<=255*4*5) by(nonlinear_arith)
                    requires x<=255,y<=255,z<=255,t<=255;
                assert(2*(b as int+4*a+4*x+3*y+2*z+t)<=checksum_b_bound((pending+i+4) as int)) by(nonlinear_arith)
                    requires 2*(b as int)<=checksum_b_bound((pending+i) as int),
                        a<=65520+(pending+i)*255,2*(4*x+3*y+2*z+t)<=255*4*5;
                checksum_b_fits((pending+i+4) as int,b as int+4*a+4*x+3*y+2*z+t);
            }
            b += 4*a + 4*x + 3*y + 2*z + t;
            a += x+y+z+t;
            i += 4;
        } else {
            assert(prior.push(x as u8) =~= history+bytes@.take(i as int+1));
            assert(2*(b as int+a+x)<=checksum_b_bound((pending+i+1) as int)) by(nonlinear_arith)
                requires 2*(b as int)<=checksum_b_bound((pending+i) as int),
                    a<=65520+(pending+i)*255,x<=255;
            proof {checksum_b_fits((pending+i+1) as int,b as int+a+x);}
            a += x;
            b += a;
            i += 1;
        }
    }
    assert(bytes@.take(bytes.len() as int) =~= bytes@);
    (a,b)
}

pub(super) struct Model {
    pub pos:int,pub mode:u8,pub left:usize,pub distance:usize,pub last:bool,
    pub lit:HModel,pub dist:HModel,pub bytes:Seq<u8>,pub window:usize,
}
pub(super) open spec fn append(v:Model,b:u8) -> Model {Model {bytes:v.bytes.push(b),..v}}
pub(super) open spec fn advance(v:Model) -> Model {Model {mode:if v.last {4u8} else {0u8},..v}}
#[verifier::opaque]
pub(super) open spec fn transition(s:Seq<u8>,end:int,cap:int,v:Model) -> Option<Model> {
    if v.mode==0 {
        if v.pos+3>end*8 {None} else {
            let last=field(s,v.pos,1)!=0;let kind=field(s,v.pos+1,2);let q=v.pos+3;
            if kind==0 {
                let p=(q+7)/8*8;let n=field(s,p,16);let inv=field(s,p+16,16);
                if p+32>end*8 || n+inv!=65535 {None}
                else {Some(Model {pos:p+32,mode:1,left:n as usize,last,..v})}
            } else if kind==1 {
                if !tree_ok(fixed_lens(false),false) || !tree_ok(fixed_lens(true),false) {None}
                else {Some(Model {pos:q,mode:2,last,lit:huff(fixed_lens(false)),dist:huff(fixed_lens(true)),..v})}
            } else if kind==2 {
                let d=dynamic_model(s,q,end);
                if d.is_none() {None} else {let (p,lit,dist)=d.unwrap();Some(Model {pos:p,mode:2,last,lit,dist,..v})}
            } else {None}
        }
    } else if v.mode==1 {
        if v.left==0 {Some(advance(v))}
        else if v.pos+8>end*8 || v.bytes.len()>=cap {None}
        else {Some(append(Model {pos:v.pos+8,left:(v.left-1) as usize,..v},field(s,v.pos,8) as u8))}
    } else if v.mode==2 {
        let sym=symbol(s,v.pos,end,v.lit,1,0,0);
        if sym.is_none() {None} else {
            let (c,p)=sym.unwrap();
            if c<256 {if v.bytes.len()>=cap {None} else {Some(append(Model {pos:p,..v},c as u8))}}
            else if c==256 {Some(advance(Model {pos:p,..v}))}
            else if c>285 {None}
            else {
                let n=lb(c)+field(s,p,lext(c) as nat);let q=p+lext(c);
                let ds=symbol(s,q,end,v.dist,1,0,0);
                if q>end*8 || ds.is_none() {None} else {
                    let (d,r)=ds.unwrap();
                    if d>=30 {None} else {
                        let distance=db(d)+field(s,r,dext(d) as nat);
                        if r+dext(d)>end*8 || distance>v.bytes.len() || distance>v.window || v.bytes.len()+n>cap {None}
                        else {Some(Model {pos:r+dext(d),mode:3,left:n as usize,distance:distance as usize,..v})}
                    }
                }
            }
        }
    } else if v.mode==3 {
        if v.left==0 {Some(Model {mode:2,..v})}
        else if v.bytes.len()>=cap || v.distance==0 || v.distance>v.bytes.len() || v.distance>v.window {None}
        else {Some(append(Model {left:(v.left-1) as usize,..v},v.bytes[v.bytes.len() as int-v.distance]))}
    } else if v.mode==4 {
        if (v.pos+7)/8!=end || word32(s,end,false)!=adler2(v.bytes)*65536+adler1(v.bytes) {None}
        else {Some(Model {mode:5,..v})}
    } else {None}
}

// Nonoverlapping match and aligned stored runs are chunks of the original
// one-byte transition model. Overlapping references retain the scalar model.
pub(super) open spec fn chunk_bytes(s:Seq<u8>,v:Model,n:nat)->Seq<u8>{
    if v.mode==1{s.subrange(v.pos/8,v.pos/8+n)}
    else{v.bytes.subrange(v.bytes.len() as int-v.distance,v.bytes.len() as int-v.distance+n)}
}
pub(super) open spec fn chunk(s:Seq<u8>,v:Model,n:nat)->Model{
    if n==0{v}else{Model{pos:v.pos+if v.mode==1{8*n as int}else{0int},left:(v.left-n) as usize,bytes:v.bytes+chunk_bytes(s,v,n),..v}}
}
pub(super) open spec fn chunk_ok(s:Seq<u8>,end:int,cap:int,v:Model,n:nat)->bool{
    &&& 0<=v.pos<=end*8 && 0<=end<=s.len()
    &&& n<=v.left && v.bytes.len()+n<=cap
    &&& if v.mode==1{v.pos%8==0 && v.pos+8*n<=end*8}
        else{v.mode==3 && 0<v.distance<=v.bytes.len() && v.distance<=v.window && n<=v.distance}
}
pub(super) proof fn chunk_step(s:Seq<u8>,end:int,cap:int,v:Model,n:nat)
    requires n>0,chunk_ok(s,end,cap,v,n),
    ensures transition(s,end,cap,v).is_some(),
        chunk_ok(s,end,cap,transition(s,end,cap,v).unwrap(),(n-1) as nat),
        chunk(s,v,n)==chunk(s,transition(s,end,cap,v).unwrap(),(n-1) as nat),
        transition(s,end,cap,v).unwrap().bytes.len()==v.bytes.len()+1,
{
    reveal(transition);
    if v.mode==1{crate::deflate_bits::aligned_byte(s,v.pos/8);}
    let next=transition(s,end,cap,v).unwrap();
    if n==1{
        assert(chunk_bytes(s,v,n) =~= seq![next.bytes.last()]);
        assert(chunk(s,v,n).bytes =~= next.bytes);
    }else{
        assert(chunk(s,v,n).bytes =~= chunk(s,next,(n-1) as nat).bytes) by{
            assert forall|k:int|0<=k<chunk(s,v,n).bytes.len() implies chunk(s,v,n).bytes[k]==chunk(s,next,(n-1) as nat).bytes[k] by{
                if k>=v.bytes.len(){
                    if k==v.bytes.len(){}else if v.mode==3{assert(next.bytes[k-v.distance]==v.bytes[k-v.distance]);}
                }
            };
        }
    }
}
pub(super) proof fn finish_chunk(s:Seq<u8>,end:int,cap:int,v:Model,n:nat,fuel:nat)
    requires chunk_ok(s,end,cap,v,n),n<=fuel,
    ensures finish(s,end,cap,v,fuel)==finish(s,end,cap,chunk(s,v,n),(fuel-n) as nat),
    decreases n,
{
    if n>0{
        chunk_step(s,end,cap,v,n);reveal_with_fuel(finish,1);
        finish_chunk(s,end,cap,transition(s,end,cap,v).unwrap(),(n-1) as nat,(fuel-1) as nat);
    }
}

pub(super) struct Cursor<const RING:usize=32768> {
    pub bits:Bits,pub mode:u8,pub left:usize,pub distance:usize,pub last:bool,pub lit:Huff,pub dist:Huff,
    pub ring:[u8;RING],pub produced:usize,pub window:usize,pub a:usize,pub b:usize,pub pending:usize,
    pub history:Ghost<Seq<u8>>,
}
impl<const RING:usize> Cursor<RING> {
    pub(super) open spec fn model(&self) -> Model {
        Model {pos:self.bits.pos(),mode:self.mode,left:self.left,distance:self.distance,last:self.last,
            lit:self.lit.model(),dist:self.dist.model(),bytes:self.history@,window:self.window}
    }
    pub(super) open spec fn end(&self) -> int {self.bits.end as int}
    pub(super) open spec fn state_valid(&self,s:Seq<u8>,cap:int) -> bool {
        &&& self.bits.valid(s) && self.bits.end as int+4<=s.len()
        &&& self.mode<=5 && self.lit.valid() && self.dist.valid()
        &&& 1<=self.window<=32768 && self.left<=65535
        &&& self.history@.len()==self.produced && self.produced<=cap
    }

    /// Parse a block header or Huffman token without publishing a literal.
    /// Both history representations use exactly the same transition parser.
    #[inline(always)]
    fn control(&mut self,s:&[u8],cap:usize) -> (r:Result<Option<u8>,Error>)
        requires old(self).state_valid(s@,cap as int),
            old(self).mode==0 || old(self).mode==2 || (old(self).mode==1 || old(self).mode==3) && old(self).left==0,
        ensures r.is_ok()==transition(s@,old(self).end(),cap as int,old(self).model()).is_some(),
            r.is_ok() ==> final(self).state_valid(s@,cap as int) && final(self).end()==old(self).end() && final(self).mode<5,
            r.is_ok() && final(self).mode==1 ==> final(self).bits.bit==0,
            r.is_ok() ==> final(self).produced==old(self).produced && final(self).history@==old(self).history@,
            r.is_ok() ==> final(self).a==old(self).a && final(self).b==old(self).b
                && final(self).pending==old(self).pending && final(self).ring@==old(self).ring@,
            r.is_ok() ==> match r.unwrap() {
                Some(byte)=>final(self).produced<cap
                    && append(final(self).model(),byte)==transition(s@,old(self).end(),cap as int,old(self).model()).unwrap(),
                None=>final(self).model()==transition(s@,old(self).end(),cap as int,old(self).model()).unwrap(),
            },
    {
        reveal(transition);
        if self.mode==0 {
            let last=self.bits.read(s,1)?!=0;let kind=self.bits.read(s,2)?;
            if kind==0 {
                self.bits.align();
                let n=self.bits.read(s,16)?;let inv=self.bits.read(s,16)?;
                if n+inv!=65535 {return Err(Error::Invalid);}
                self.left=n;self.mode=1;
            } else if kind==1 {
                self.lit=fixed(false)?;self.dist=fixed(true)?;self.mode=2;
            } else if kind==2 {
                let (lit,dist)=dynamic(s,&mut self.bits)?;
                self.lit=lit;self.dist=dist;self.mode=2;
            } else {return Err(Error::Invalid);}
            self.last=last;
        } else if self.mode==2 {
            let c=self.lit.read(s,&mut self.bits)?;
            if c<256 {
                if self.produced==cap {return Err(Error::Invalid);}
                return Ok(Some(c as u8));
            } else if c==256 {
                self.mode=if self.last {4} else {0};
            } else {
                if c>285 {return Err(Error::Invalid);}
                let (base,nb)=length_info(c);
                let n=base+self.bits.read(s,nb)?;
                let d=self.dist.read(s,&mut self.bits)?;
                if d>=30 {return Err(Error::Invalid);}
                let (base,nb)=distance_info(d);
                let distance=base+self.bits.read(s,nb)?;
                if distance>self.produced || distance>self.window || n>cap-self.produced {return Err(Error::Invalid);}
                self.distance=distance;self.left=n;self.mode=3;
            }
        } else if self.mode==1 {
            self.mode=if self.last {4} else {0};
        } else {
            self.mode=2;
        }
        Ok(None)
    }

    pub(super) fn done(&self) -> (r:bool) ensures r==(self.model().mode==5) {self.mode==5}
}
impl Cursor {
    pub(super) open spec fn valid(&self,s:Seq<u8>,cap:int) -> bool {
        &&& self.state_valid(s,cap)
        &&& self.a%65521==adler1(self.history@) && self.b%65521==adler2(self.history@)
            && self.pending<=4096 && self.a<=65520+self.pending*255
            && 2*(self.b as int)<=checksum_b_bound(self.pending as int)
        &&& forall|k:int| 0<=k<self.produced && self.produced as int-32768<=k ==> self.ring@[k%32768]==self.history@[k]
    }
    #[inline(always)]
    pub(super) fn push(&mut self,byte:u8,cap:usize)
        requires old(self).produced==old(self).history@.len(),old(self).produced<cap,
            old(self).a%65521==adler1(old(self).history@),old(self).b%65521==adler2(old(self).history@),
            old(self).pending<=4096,old(self).a<=65520+old(self).pending*255,
            2*(old(self).b as int)<=checksum_b_bound(old(self).pending as int),
            forall|k:int| 0<=k<old(self).produced && old(self).produced as int-32768<=k ==> old(self).ring@[k%32768]==old(self).history@[k],
        ensures
            final(self).produced==old(self).produced+1 && final(self).produced<=cap,
            final(self).model()==append(old(self).model(),byte),
            final(self).a%65521==adler1(final(self).history@) && final(self).b%65521==adler2(final(self).history@)
                && final(self).pending<=4096 && final(self).a<=65520+final(self).pending*255
                && 2*(final(self).b as int)<=checksum_b_bound(final(self).pending as int),
            forall|k:int| 0<=k<final(self).produced && final(self).produced as int-32768<=k ==> final(self).ring@[k%32768]==final(self).history@[k],
            final(self).bits==old(self).bits,final(self).lit==old(self).lit,final(self).dist==old(self).dist,
            final(self).history@.len()==final(self).produced,
    {
        let at=self.produced%32768;
        self.ring[at]=byte;
        // Accumulate bounded chunks; reduction is needed only every 4 KiB.
        if self.pending==4096 {
            self.a=self.a%65521;self.b=self.b%65521;self.pending=0;
        }
        let ghost prior_a=self.a;let ghost prior_b=self.b;let ghost prior_pending=self.pending;
        proof {
            assert(2*(prior_b as int+prior_a+byte as int)<=checksum_b_bound(prior_pending as int+1)) by(nonlinear_arith)
                requires 2*(prior_b as int)<=checksum_b_bound(prior_pending as int),
                    prior_a<=65520+prior_pending*255,byte<=255;
            checksum_b_fits(prior_pending as int+1,prior_b as int+prior_a+byte as int);
        }
        self.a=self.a+byte as usize;self.b=self.b+self.a;self.pending=self.pending+1;
        proof {
            assert(self.a%65521==(prior_a%65521+byte as int)%65521);
            assert(self.b%65521==(prior_b%65521+self.a%65521)%65521);
            assert(2*(self.b as int)<=checksum_b_bound(self.pending as int)) by(nonlinear_arith)
                requires 2*(prior_b as int)<=checksum_b_bound(prior_pending as int),
                    prior_a<=65520+prior_pending*255,byte<=255,
                    self.b as int==prior_b as int+prior_a as int+byte as int,
                    self.pending==prior_pending+1;
        }
        proof {self.history=Ghost(self.history@.push(byte));}
        self.produced=self.produced+1;
        proof {
            assert(self.history@==old(self).history@.push(byte));
            assert(self.history@.drop_last() =~= old(self).history@) by {
                assert forall|k:int| 0<=k<old(self).history@.len() implies self.history@.drop_last()[k]==old(self).history@[k] by {};
            }
            assert(self.history@.last()==byte);
            reveal_with_fuel(adler1,2);reveal_with_fuel(adler2,2);
        }
        assert forall|k:int| 0<=k<self.produced && self.produced as int-32768<=k implies self.ring@[k%32768]==self.history@[k] by {
            if k==old(self).produced {assert(k%32768==at);} else {
                assert(old(self).ring@[k%32768]==old(self).history@[k]);
                if k%32768==at {
                    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(k,32768);
                    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(old(self).produced as int,32768);
                    let n=old(self).produced as int;
                    assert(false) by(nonlinear_arith)
                        requires k%32768==n%32768,n-32768<k<n,
                            k==k/32768*32768+k%32768,n==n/32768*32768+n%32768;
                }
            }
        }
    }
    #[inline(always)]
    pub(super) fn emit(&mut self,byte:u8,cap:usize) -> (r:Result<(),Error>)
        requires old(self).produced==old(self).history@.len(),old(self).produced<=cap,
            old(self).a%65521==adler1(old(self).history@),old(self).b%65521==adler2(old(self).history@),
            old(self).pending<=4096,old(self).a<=65520+old(self).pending*255,
            2*(old(self).b as int)<=checksum_b_bound(old(self).pending as int),
            forall|k:int| 0<=k<old(self).produced && old(self).produced as int-32768<=k ==> old(self).ring@[k%32768]==old(self).history@[k],
        ensures r.is_ok()==(old(self).produced<cap),
            r.is_ok() ==> final(self).produced==old(self).produced+1 && final(self).produced<=cap,
            r.is_ok() ==> final(self).model()==append(old(self).model(),byte),
            r.is_ok() ==> final(self).a%65521==adler1(final(self).history@) && final(self).b%65521==adler2(final(self).history@)
                && final(self).pending<=4096 && final(self).a<=65520+final(self).pending*255
                && 2*(final(self).b as int)<=checksum_b_bound(final(self).pending as int),
            r.is_ok() ==> forall|k:int| 0<=k<final(self).produced && final(self).produced as int-32768<=k ==> final(self).ring@[k%32768]==final(self).history@[k],
            final(self).bits==old(self).bits,final(self).lit==old(self).lit,final(self).dist==old(self).dist,
            r.is_ok() ==> final(self).history@.len()==final(self).produced,
    {
        if self.produced==cap{return Err(Error::Invalid);}
        self.push(byte,cap);Ok(())
    }

    /// Append a nonwrapping ring span and fold the original Adler recurrence.
    #[inline(always)]
    pub(super) fn append_block(&mut self,bytes:&[u8],cap:usize)
        requires old(self).produced==old(self).history@.len(),old(self).produced<=cap,
            bytes.len()<=cap-old(self).produced,bytes.len()<=32768-old(self).produced%32768,
            old(self).a%65521==adler1(old(self).history@),old(self).b%65521==adler2(old(self).history@),
            old(self).pending<=4096,old(self).a<=65520+old(self).pending*255,
            2*(old(self).b as int)<=checksum_b_bound(old(self).pending as int),
            forall|k:int|0<=k<old(self).produced && old(self).produced as int-32768<=k ==> old(self).ring@[k%32768]==old(self).history@[k],
        ensures final(self).produced==old(self).produced+bytes.len(),final(self).produced<=cap,
            final(self).model()==(Model{bytes:old(self).history@+bytes@,..old(self).model()}),
            final(self).a%65521==adler1(final(self).history@),final(self).b%65521==adler2(final(self).history@),
            final(self).pending<=4096,final(self).a<=65520+final(self).pending*255,
            2*(final(self).b as int)<=checksum_b_bound(final(self).pending as int),
            forall|k:int|0<=k<final(self).produced && final(self).produced as int-32768<=k ==> final(self).ring@[k%32768]==final(self).history@[k],
            final(self).bits==old(self).bits,final(self).lit==old(self).lit,final(self).dist==old(self).dist,
    {
        let start=self.produced;let dst=start%32768;let n=bytes.len();
        copy_byte_run(bytes,0,&mut self.ring,dst,n,false);
        let ghost ring=self.ring@;let mut i=0usize;
        while i<n
            invariant i<=n,n==bytes.len(),start==old(self).produced,dst==start%32768,n<=32768-dst,n<=cap-start,
                self.produced==start,self.history@==old(self).history@+bytes@.take(i as int),
                self.a%65521==adler1(self.history@),self.b%65521==adler2(self.history@),
                self.pending<=4096,self.a<=65520+self.pending*255,
                2*(self.b as int)<=checksum_b_bound(self.pending as int),
                self.ring@==ring,self.bits==old(self).bits,self.mode==old(self).mode,self.left==old(self).left,
                self.distance==old(self).distance,self.last==old(self).last,self.window==old(self).window,
                self.lit==old(self).lit,self.dist==old(self).dist,
            decreases n-i,
        {
            if self.pending==4096{self.a=self.a%65521;self.b=self.b%65521;self.pending=0;}
            // Fold a bounded checksum span. The reduction check is outside
            // the byte loop, including for an input ending exactly at 4 KiB.
            let count = (4096-self.pending).min(n-i);
            let end = i+count;
            let (_,tail)=bytes.split_at(i);
            let (span,_)=tail.split_at(count);
            let (a,b)=checksum_span(span,self.a,self.b,self.pending,Ghost(self.history@));
            self.a=a; self.b=b; self.pending+=count;
            assert(self.history@+span@ =~= old(self).history@+bytes@.take(end as int));
            proof {self.history=Ghost(self.history@+span@);}
            i=end;
        }
        self.produced=start+n;
        assert(self.history@ =~= old(self).history@+bytes@);
        assert forall|k:int|0<=k<self.produced && self.produced as int-32768<=k implies self.ring@[k%32768]==self.history@[k] by {
            quotient_remainder(start as int,32768);quotient_remainder(k,32768);
            if k>=start{
                let j=k-start;
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(k,32768,start as int/32768,dst as int+j);
                assert(self.ring@[dst as int+j]==bytes@[j]);
            }else{
                if dst<=k%32768<dst+n{
                    assert(false) by(nonlinear_arith) requires k<start,start+n-32768<=k,
                        k==k/32768*32768+k%32768,start==start as int/32768*32768+dst,
                        dst<=k%32768<dst+n;
                }
                assert(self.ring@[k%32768]==old(self).ring@[k%32768]);
                assert(old(self).ring@[k%32768]==old(self).history@[k]);
            }
        };
    }
    #[inline(always)]
    pub(super) fn copy_run(&mut self,s:&[u8],cap:usize,out:&mut[u8],base:usize,n:usize)
        requires old(self).valid(s@,cap as int),n>0,
            chunk_ok(s@,old(self).end(),cap as int,old(self).model(),n as nat),
            n<=32768-old(self).produced%32768,base as int+n<=old(out).len(),
            old(self).mode==3 ==> n<=32768-(old(self).produced-old(self).distance)%32768,
        ensures final(self).valid(s@,cap as int),final(self).end()==old(self).end(),
            final(self).model()==chunk(s@,old(self).model(),n as nat),
            final(self).produced==old(self).produced+n,
            final(out).len()==old(out).len(),
            forall|k:int|0<=k<n ==> #[trigger] final(out)@[base as int+k]==final(self).history@[old(self).produced as int+k],
            forall|k:int|0<=k<old(out).len() && !(base<=k<base as int+n) ==> final(out)@[k]==old(out)@[k],
    {
        let prior=self.produced;
        if self.mode==1{
            proof{
                quotient_remainder(self.bits.pos(),8);
                assert(self.bits.bit==0);
                assert(self.bits.pos()/8==self.bits.at);
            }
            copy_byte_run(s,self.bits.at,out,base,n,false);
            assert forall|k:int|0<=k<n implies #[trigger] out@[base as int+k]==chunk_bytes(s@,old(self).model(),n as nat)[k] by{
                assert(out@[base as int+k]==s@[self.bits.at as int+k]);
            };
        }else{
            let src=(self.produced-self.distance)%32768;
            proof{
                quotient_remainder((self.produced-self.distance) as int,32768);
                assert forall|k:int|0<=k<n implies #[trigger] self.ring@[src as int+k]==self.history@[self.produced as int-self.distance+k] by{
                    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(self.produced as int-self.distance+k,32768,(self.produced as int-self.distance)/32768,src as int+k);
                };
            }
            copy_byte_run(&self.ring,src,out,base,n,false);
            assert forall|k:int|0<=k<n implies #[trigger] out@[base as int+k]==chunk_bytes(s@,old(self).model(),n as nat)[k] by{
                assert(out@[base as int+k]==self.ring@[src as int+k]);
                assert(self.ring@[src as int+k]==self.history@[self.produced as int-self.distance+k]);
            };
        }
        let (_,tail)=out.split_at(base);let (bytes,_)=tail.split_at(n);
        assert(bytes@ =~= chunk_bytes(s@,old(self).model(),n as nat)) by{
            assert forall|k:int|0<=k<n implies #[trigger] bytes@[k]==chunk_bytes(s@,old(self).model(),n as nat)[k] by{
                assert(bytes@[k]==out@[base as int+k]);
            };
        }
        self.append_block(bytes,cap);
        self.left=self.left-n;
        if self.mode==1{self.bits.at=self.bits.at+n;}
    }
    #[inline(always)]
    pub(super) fn match_byte(&mut self,s:&[u8],cap:usize) -> (byte:u8)
        requires old(self).valid(s@,cap as int),old(self).mode==3,old(self).left>0,
            0<old(self).distance<=old(self).produced,old(self).distance<=old(self).window,old(self).produced<cap,
        ensures final(self).valid(s@,cap as int),final(self).end()==old(self).end(),
            Some(final(self).model())==transition(s@,old(self).end(),cap as int,old(self).model()),
            final(self).produced==old(self).produced+1,final(self).history@==old(self).history@.push(byte),
            final(self).mode==3,final(self).left+1==old(self).left,final(self).distance==old(self).distance,
            final(self).bits==old(self).bits,final(self).window==old(self).window,
    {
        reveal(transition);
        let byte=self.ring[(self.produced-self.distance)%32768];
        assert(byte==self.history@[self.produced as int-self.distance]);
        self.left=self.left-1;
        self.push(byte,cap);byte
    }
    /// One already-bounded, aligned stored byte, with no fallible bit read.
    #[inline(always)]
    pub(super) fn stored_byte(&mut self,s:&[u8],cap:usize)->(byte:u8)
        requires old(self).valid(s@,cap as int),old(self).mode==1,old(self).left>0,
            old(self).bits.bit==0,old(self).bits.at<old(self).bits.end,old(self).produced<cap,
        ensures final(self).valid(s@,cap as int),final(self).end()==old(self).end(),
            Some(final(self).model())==transition(s@,old(self).end(),cap as int,old(self).model()),
            final(self).produced==old(self).produced+1,final(self).history@==old(self).history@.push(byte),
            byte==s@[old(self).bits.at as int],
            final(self).mode==1,final(self).left+1==old(self).left,
            final(self).bits.at==old(self).bits.at+1,final(self).bits.bit==0,
            final(self).window==old(self).window,
    {
        reveal(transition);proof{crate::deflate_bits::aligned_byte(s@,self.bits.at as int);}
        let byte=s[self.bits.at];self.bits.at=self.bits.at+1;self.left=self.left-1;
        self.push(byte,cap);byte
    }
    #[inline(always)]
    pub(super) fn step(&mut self,s:&[u8],cap:usize) -> (r:Result<Option<u8>,Error>)
        requires old(self).valid(s@,cap as int),old(self).mode<5,
        ensures r.is_ok()==transition(s@,old(self).end(),cap as int,old(self).model()).is_some(),
            r.is_ok() ==> final(self).valid(s@,cap as int),
            r.is_ok() ==> final(self).end()==old(self).end(),
            r.is_ok() ==> final(self).model()==transition(s@,old(self).end(),cap as int,old(self).model()).unwrap(),
            r.is_ok() ==> match r.unwrap() {
                Some(byte)=>final(self).produced==old(self).produced+1 && final(self).history@==old(self).history@.push(byte),
                None=>final(self).produced==old(self).produced && final(self).history@==old(self).history@,
            },
    {
        reveal(transition);
        if self.mode==0 || self.mode==2 || (self.mode==1 || self.mode==3) && self.left==0 {
            let value=self.control(s,cap)?;
            if let Some(byte)=value {self.push(byte,cap);}
            Ok(value)
        } else if self.mode==1 {
            let v=self.bits.read(s,8)? as u8;self.left=self.left-1;self.emit(v,cap)?;Ok(Some(v))
        } else if self.mode==3 {
            if self.distance==0 || self.distance>self.produced || self.distance>self.window {return Err(Error::Invalid);}
            let at=(self.produced-self.distance)%32768;let byte=self.ring[at];
            assert(byte==self.history@[self.produced as int-self.distance]);
            self.left=self.left-1;self.emit(byte,cap)?;Ok(Some(byte))
        } else {
            if (self.bits.at!=self.bits.end && self.bits.end-self.bits.at!=1)
                || (self.bits.at!=self.bits.end && self.bits.bit==0) {return Err(Error::Invalid);}
            let checksum=read32(s,self.bits.end,false)?;
            if checksum as usize!=(self.b%65521)*65536+self.a%65521 {return Err(Error::Invalid);}
            self.mode=5;Ok(None)
        }
    }
}

pub(super) open spec fn initial(s:Seq<u8>,start:int,count:int) -> Option<Model> {
    if !range_ok(s.len() as int,start,count) || count<6 {None} else {
        let cmf=s[start] as int;let flg=s[start+1] as int;
        if cmf%16!=8 || cmf/16>7 || (flg/32)%2!=0 || (cmf*256+flg)%31!=0 {None}
        else {Some(Model {pos:(start+2)*8,mode:0,left:0,distance:0,last:false,
            lit:huff(Seq::new(288,|i:int|0u8)),dist:huff(Seq::new(288,|i:int|0u8)),
            bytes:Seq::empty(),window:pow(cmf/16+8) as usize})}
    }
}
impl<const RING:usize> Cursor<RING> {
    fn new_state(s:&[u8],start:usize,count:usize,cap:usize) -> (r:Result<Self,Error>)
        ensures r.is_ok()==initial(s@,start as int,count as int).is_some(),
            r.is_ok() ==> r.unwrap().state_valid(s@,cap as int),
            r.is_ok() ==> r.unwrap().model()==initial(s@,start as int,count as int).unwrap(),
            r.is_ok() ==> r.unwrap().end()==start as int+count-4 && r.unwrap().produced==0,
            r.is_ok() ==> r.unwrap().a==1 && r.unwrap().b==0 && r.unwrap().pending==0,
    {
        if !checked_range(s.len(),start,count) {return Err(Error::Truncated);}
        if count<6 {return Err(Error::Invalid);}
        let cmf=s[start] as usize;let flg=s[start+1] as usize;
        if cmf%16!=8 || cmf/16>7 || (flg/32)%2!=0 || (cmf*256+flg)%31!=0 {return Err(Error::Invalid);}
        let sizes=[256usize,512,1024,2048,4096,8192,16384,32768];
        let window=sizes[cmf/16];
        let lens=[0u8;288];
        assert(lens@==Seq::new(288,|i:int|0u8));
        let mut counts=[0usize;16];counts[0]=288;
        assert forall|i:int| 0<=i<16 implies counts@[i]==number(lens@,i,288) by {
            zero_number(i,288);
        }
        let blank=Huff {lens:Ghost(lens@),counts,offsets:[0u16;16],limits:[0u16;16],symbols:[0u16;288],short:[0u16;256]};
        assert(counts@==huff(lens@).counts);
        assert forall|n:int|1<=n<=15 implies crate::webp_code_ranges::bucket(blank.limits@,blank.counts@,n) by {
            assert(blank.counts@[n]==0);
            let shift=(15-n) as u32;
            assert((0u32>>shift)<<shift==0u32) by(bit_vector);
        }
        assert(blank.model()==huff(Seq::new(288,|i:int|0u8)));
        let history=Ghost(Seq::empty());
        Ok(Self {bits:Bits {at:start+2,bit:0,end:start+count-4},mode:0,left:0,distance:0,last:false,
            lit:blank,dist:blank,ring:[0u8;RING],produced:0,window,a:1,b:0,pending:0,history})
    }
}
impl Cursor {
    pub(super) fn new(s:&[u8],start:usize,count:usize,cap:usize) -> (r:Result<Self,Error>)
        ensures r.is_ok()==initial(s@,start as int,count as int).is_some(),
            r.is_ok() ==> r.unwrap().valid(s@,cap as int),
            r.is_ok() ==> r.unwrap().model()==initial(s@,start as int,count as int).unwrap(),
            r.is_ok() ==> r.unwrap().end()==start as int+count-4 && r.unwrap().produced==0,
    {
        let cursor=Self::new_state(s,start,count,cap)?;
        reveal_with_fuel(adler1,1);reveal_with_fuel(adler2,1);
        Ok(cursor)
    }
}
proof fn zero_number(i:int,n:nat)
    requires n<=288,
    ensures number(Seq::new(288,|j:int|0u8),i,n)==if i==0 {n as int} else {0int},
    decreases n,
{ if n>0 {zero_number(i,(n-1) as nat);} }

#[verifier::opaque]
pub(super) open spec fn finish(s:Seq<u8>,end:int,cap:int,v:Model,fuel:nat) -> Option<Seq<u8>>
    decreases fuel,
{
    if v.mode==5 {Some(v.bytes)} else if fuel==0 {None} else {
        let next=transition(s,end,cap,v);
        if next.is_none() {None} else {finish(s,end,cap,next.unwrap(),(fuel-1) as nat)}
    }
}
#[verifier::opaque]
pub(super) open spec fn result(s:Seq<u8>,start:int,count:int,cap:int,fuel:nat) -> Option<Seq<u8>> {
    let init=initial(s,start,count);
    if init.is_none() {None} else {finish(s,start+count-4,cap,init.unwrap(),fuel)}
}
// Every transition either keeps history or appends exactly one specified byte.
proof fn transition_prefix(s:Seq<u8>,end:int,cap:int,v:Model)
    ensures transition(s,end,cap,v).is_some() ==> {
        let b=transition(s,end,cap,v).unwrap().bytes;
        b.len()>=v.bytes.len() && b.subrange(0,v.bytes.len() as int)==v.bytes
    },
{reveal(transition);}
pub(super) proof fn finish_prefix(s:Seq<u8>,end:int,cap:int,v:Model,fuel:nat)
    requires finish(s,end,cap,v,fuel).is_some(),
    ensures finish(s,end,cap,v,fuel).unwrap().len()>=v.bytes.len(),
        finish(s,end,cap,v,fuel).unwrap().subrange(0,v.bytes.len() as int)==v.bytes,
    decreases fuel,
{
    reveal_with_fuel(finish,1);
    if v.mode!=5 {
        let next=transition(s,end,cap,v).unwrap();
        transition_prefix(s,end,cap,v);
        finish_prefix(s,end,cap,next,(fuel-1) as nat);
        let b=finish(s,end,cap,next,(fuel-1) as nat).unwrap();
        assert(b.subrange(0,v.bytes.len() as int)==v.bytes) by {
            assert forall|i:int| 0<=i<v.bytes.len() implies b.subrange(0,v.bytes.len() as int)[i]==v.bytes[i] by {
                assert(b[i]==next.bytes[i]);
            }
        }
    }
}

pub(super) fn validate(s:&[u8],start:usize,count:usize,cap:usize,fuel:usize) -> (r:Result<usize,Error>)
    ensures r.is_ok()==result(s@,start as int,count as int,cap as int,fuel as nat).is_some(),
        r.is_ok() ==> r.unwrap()==result(s@,start as int,count as int,cap as int,fuel as nat).unwrap().len(),
        r.is_ok() ==> r.unwrap()<=cap,
{
    let mut output=[0u8;0];
    process(s,start,count,cap,fuel,&mut output,0)
}

spec fn repeated(v:Model,n:nat)->Seq<u8> {
    Seq::new(n,|i:int|v.bytes[v.bytes.len() as int-v.distance+i%(v.distance as int)])
}

spec fn repeated_match(v:Model,n:nat)->Model {
    Model{left:(v.left-n) as usize,bytes:v.bytes+repeated(v,n),..v}
}

// An overlapping reference repeats the last distance bytes. After one
// transition those bytes rotate by one, which preserves the remaining run.
proof fn repeat_step(s:Seq<u8>,end:int,cap:int,v:Model,n:nat)
    requires v.mode==3,0<n<=v.left,0<v.distance<=v.bytes.len(),v.distance<=v.window,
        v.bytes.len()+n<=cap,
    ensures transition(s,end,cap,v).is_some(),
        repeated_match(v,n)==repeated_match(transition(s,end,cap,v).unwrap(),(n-1) as nat),
        transition(s,end,cap,v).unwrap().bytes.len()==v.bytes.len()+1,
        transition(s,end,cap,v).unwrap().left==v.left-1,
        transition(s,end,cap,v).unwrap().mode==3,
        transition(s,end,cap,v).unwrap().distance==v.distance,
        transition(s,end,cap,v).unwrap().window==v.window,
{
    reveal(transition);
    let next=transition(s,end,cap,v).unwrap();
    let start=v.bytes.len() as int;let distance=v.distance as int;
    let whole=repeated_match(v,n).bytes;
    let tail=repeated_match(next,(n-1) as nat).bytes;
    assert(next.bytes==v.bytes.push(v.bytes[start-distance]));
    assert(whole.len()==start+n && tail.len()==start+n);
    assert(whole =~= tail) by {
        assert forall|k:int|0<=k<start+n implies whole[k]==tail[k] by {
            if k<start {
                assert(whole[k]==v.bytes[k]);
                assert(tail[k]==next.bytes[k]);
            } else if k==start {
                quotient_remainder(0,distance);
                assert(whole[k]==v.bytes[start-distance]);
                assert(tail[k]==next.bytes[k]);
                assert(next.bytes[k]==v.bytes[start-distance]);
            } else {
                let j=k-start-1;
                quotient_remainder(j,distance);
                let lane=j%distance;
                let from=start+1-distance+lane;
                assert(0<=from<=start);
                if lane+1==distance {
                    assert(j+1==distance*(j/distance+1)) by(nonlinear_arith)
                        requires j==distance*(j/distance)+lane,lane+1==distance;
                    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(j+1,distance,j/distance+1,0);
                    assert(next.bytes[from]==v.bytes[start-distance]);
                } else {
                    assert(j+1==distance*(j/distance)+lane+1) by(nonlinear_arith)
                        requires j==distance*(j/distance)+lane;
                    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(j+1,distance,j/distance,lane+1);
                    assert(next.bytes[from]==v.bytes[from]);
                }
                assert(tail[k]==next.bytes[from]);
                assert(whole[k]==v.bytes[start-distance+(j+1)%distance]);
            }
        };
    };
}

proof fn finish_repeat(s:Seq<u8>,end:int,cap:int,v:Model,n:nat,fuel:nat)
    requires v.mode==3,n<=v.left,0<v.distance<=v.bytes.len(),v.distance<=v.window,
        v.bytes.len()+n<=cap,n<=fuel,
    ensures finish(s,end,cap,v,fuel)==finish(s,end,cap,repeated_match(v,n),(fuel-n) as nat),
    decreases n,
{
    if n==0 {
        assert(v.bytes+repeated(v,0) =~= v.bytes);
    } else {
        repeat_step(s,end,cap,v,n);
        reveal_with_fuel(finish,1);
        finish_repeat(s,end,cap,transition(s,end,cap,v).unwrap(),(n-1) as nat,(fuel-1) as nat);
    }
}

/// The copied prefix grows by at least a factor of two for overlapping
/// references. Every read stays in already-initialized output.
#[inline(always)]
#[verifier::spinoff_prover]
fn copy_match(out:&mut[u8],start:usize,distance:usize,count:usize)
    requires 0<distance<=start,start as int+count<=old(out).len(),
    ensures final(out).len()==old(out).len(),
        forall|k:int|0<=k<count ==> #[trigger] final(out)@[start as int+k]
            ==old(out)@[start as int-distance+k%(distance as int)],
        forall|i:int|0<=i<old(out).len() && !(start<=i<start as int+count)
            ==> final(out)@[i]==old(out)@[i],
{
    let source=start-distance;
    if distance==1 {
        let value=out[source];
        fill_byte_run(out,start,count,value);
        assert forall|k:int|0<=k<count implies #[trigger] out@[start as int+k]
            ==old(out)@[start as int-distance+k%(distance as int)] by {quotient_remainder(k,1);}
        return;
    }
    let mut written=0usize;
    while written<count
        invariant 0<distance<=start,source as int==start as int-distance,written<=count,
            written<count ==> (written as int)%(distance as int)==0,
            start as int+count<=out.len(),out.len()==old(out).len(),
            forall|k:int|0<=k<written ==> #[trigger] out@[start as int+k]
                ==old(out)@[source as int+k%(distance as int)],
            forall|i:int|0<=i<old(out).len() && !(start<=i<start as int+written)
                ==> #[trigger] out@[i]==old(out)@[i],
        decreases count-written,
    {
        let size=(distance+written).min(count-written);
        let ghost before=out@;
        copy_from_prefix(out,source,start+written,size);
        assert forall|k:int|0<=k<written+size implies #[trigger] out@[start as int+k]
            ==old(out)@[source as int+k%(distance as int)] by {
            if k>=written {
                let j=k-written;
                let d=distance as int;
                quotient_remainder(j,d);quotient_remainder(written as int,d);
                assert(k==d*((written as int)/d+j/d)+j%d) by(nonlinear_arith)
                    requires k==written as int+j,written as int==d*((written as int)/d),
                        j==d*(j/d)+j%d;
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(k,d,(written as int)/d+j/d,j%d);
                assert(0<=j<size);
                assert(out@[start as int+written+j]==before[source as int+j]);
                if j<distance {
                    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(j,d,0,j);
                    assert(before[source as int+j]==old(out)@[source as int+j]);
                } else {
                    assert(0<=j-d<written);
                    assert(source as int+j==start as int+(j-d));
                    quotient_remainder(j-d,d);
                    assert(j==d*((j-d)/d+1)+(j-d)%d) by(nonlinear_arith)
                        requires j-d==d*((j-d)/d)+(j-d)%d;
                    vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(j,d,(j-d)/d+1,(j-d)%d);
                }
            } else {assert(out@[start as int+k]==before[start as int+k]);}
        };
        assert forall|i:int|0<=i<out.len() && !(start<=i<start as int+written+size)
            implies out@[i]==old(out)@[i] by {assert(out@[i]==before[i]);};
        proof {
            if written+size<count {
                let d=distance as int;let end=written as int+size;
                quotient_remainder(written as int,d);
                assert(end==d*(2*((written as int)/d)+1)) by(nonlinear_arith)
                    requires size as int==d+written,written as int==d*((written as int)/d),end==written as int+size;
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(end,d,2*((written as int)/d)+1,0);
            }
        }
        written+=size;
    }
}

fn output_adler(out:&[u8],len:usize)->(r:usize)
    requires len<=out.len(),
    ensures r==65536*adler2(out@.take(len as int))+adler1(out@.take(len as int)),
{
    let mut start=0usize;let mut a=1usize;let mut b=0usize;
    while start<len
        invariant start<=len<=out.len(),a<=65520,b<=65520,
            a==adler1(out@.take(start as int)),b==adler2(out@.take(start as int)),
        decreases len-start,
    {
        let n=(len-start).min(4096);
        let (_,tail)=out.split_at(start);let (span,_)=tail.split_at(n);
        let (new_a,new_b)=checksum_span(span,a,b,0,Ghost(out@.take(start as int)));
        assert(out@.take(start as int)+span@ =~= out@.take(start as int+n));
        a=new_a%65521;b=new_b%65521;
        start+=n;
    }
    b*65536+a
}

// A full private decode buffer already retains the entire history. Defer
// the checksum until all bytes are available, then fold them in wide batches.
#[verifier::spinoff_prover]
fn process_output(s:&[u8],start:usize,count:usize,cap:usize,fuel:usize,output:&mut[u8])->(r:Result<usize,Error>)
    requires cap<=old(output).len(),
    ensures r.is_ok()==result(s@,start as int,count as int,cap as int,fuel as nat).is_some(),
        r.is_ok() ==> r.unwrap()==result(s@,start as int,count as int,cap as int,fuel as nat).unwrap().len(),
        r.is_ok() ==> r.unwrap()<=cap,
        final(output).len()==old(output).len(),
        r.is_ok() ==> forall|k:int|0<=k<r.unwrap() ==> final(output)@[k]
            ==result(s@,start as int,count as int,cap as int,fuel as nat).unwrap()[k],
        forall|k:int|cap<=k<old(output).len() ==> final(output)@[k]==old(output)@[k],
{
    reveal(result);
    let mut cursor=Cursor::<0>::new_state(s,start,count,cap)?;
    assert(output@.take(0) =~= cursor.history@);
    let mut left=fuel;
    while left>0
        invariant cursor.state_valid(s@,cap as int),cursor.mode<5,cursor.mode==1 ==> cursor.bits.bit==0,
            left<=fuel,cursor.end()==start as int+count-4,
            result(s@,start as int,count as int,cap as int,fuel as nat)
                ==finish(s@,cursor.end(),cap as int,cursor.model(),left as nat),
            cap<=output.len(),output.len()==old(output).len(),
            output@.take(cursor.produced as int)==cursor.history@,
            forall|k:int|cap<=k<output.len() ==> #[trigger] output@[k]==old(output)@[k],
        decreases left,
    {
        reveal_with_fuel(finish,1);
        let ghost prior=cursor.model();
        let ghost before=output@;
        let pos=cursor.produced;
        if cursor.mode==4 {
            reveal(transition);
            if (cursor.bits.at!=cursor.bits.end && cursor.bits.end-cursor.bits.at!=1)
                || (cursor.bits.at!=cursor.bits.end && cursor.bits.bit==0) {return Err(Error::Invalid);}
            let checksum=read32(s,cursor.bits.end,false)?;
            if checksum as usize!=output_adler(output,pos) {return Err(Error::Invalid);}
            assert(transition(s@,cursor.end(),cap as int,prior)==Some(Model{mode:5,..prior}));
            reveal_with_fuel(finish,2);
            return Ok(pos);
        }
        if cursor.left>0 && (cursor.mode==1 || cursor.mode==3) {
            reveal(transition);
            let n=cursor.left.min(left).min(cap-pos);
            let (size,Ghost(next))=if cursor.mode==1 {
                let at=cursor.bits.at;
                if at==cursor.bits.end {return Err(Error::Truncated);}
                if n==0 {return Err(Error::Invalid);}
                let size=n.min(cursor.bits.end-at);
                proof {finish_chunk(s@,cursor.end(),cap as int,prior,size as nat,left as nat);}
                copy_byte_run(s,at,output,pos,size,false);
                cursor.bits.at+=size;
                let ghost next=chunk(s@,prior,size as nat);
                assert forall|q:int|0<=q<pos as int+size implies #[trigger] output@[q]==next.bytes[q] by {
                    if q<pos {
                        assert(output@[q]==before[q]);
                        assert(before[q]==prior.bytes[q]);
                    } else {
                        let j=q-pos;
                        assert(0<=j<size);
                        assert(output@[pos as int+j]==s@[at as int+j]);
                    }
                };
                (size,Ghost(next))
            } else {
                let distance=cursor.distance;
                if distance==0 || distance>pos || distance>cursor.window || n==0 {return Err(Error::Invalid);}
                proof {finish_repeat(s@,cursor.end(),cap as int,prior,n as nat,left as nat);}
                copy_match(output,pos,distance,n);
                let ghost next=repeated_match(prior,n as nat);
                assert forall|q:int|0<=q<pos as int+n implies #[trigger] output@[q]==next.bytes[q] by {
                    if q<pos {
                        assert(output@[q]==before[q]);
                        assert(before[q]==prior.bytes[q]);
                    } else {
                        let j=q-pos;
                        let source=pos as int-distance+j%(distance as int);
                        quotient_remainder(j,distance as int);
                        assert(output@[pos as int+j]==before[source]);
                        assert(before[source]==prior.bytes[source]);
                    }
                };
                (n,Ghost(next))
            };
            cursor.produced+=size;cursor.left-=size;
            cursor.history=Ghost(next.bytes);
            assert(output@.take(cursor.produced as int) =~= cursor.history@);
            assert(cursor.model()==next);
            left-=size;
        } else {
            if let Some(byte)=cursor.control(s,cap)? {
                output[pos]=byte;
                cursor.produced+=1;
                cursor.history=Ghost(cursor.history@.push(byte));
                assert(output@.take(cursor.produced as int) =~= cursor.history@);
            }
            left-=1;
        }
    }
    reveal_with_fuel(finish,1);
    Err(Error::Limit)
}

// Validate and emit in the same traversal. The original validator uses an
// empty sink; TIFF's combined path supplies the visible strip buffer.
pub(super) fn process(s:&[u8],start:usize,count:usize,cap:usize,fuel:usize,output:&mut [u8],write:usize) -> (r:Result<usize,Error>)
    requires write<=old(output).len(),
    ensures r.is_ok()==result(s@,start as int,count as int,cap as int,fuel as nat).is_some(),
        r.is_ok() ==> r.unwrap()==result(s@,start as int,count as int,cap as int,fuel as nat).unwrap().len(),
        r.is_ok() ==> r.unwrap()<=cap,
        final(output).len()==old(output).len(),
        r.is_ok() ==> forall|k:int| 0<=k<write && k<r.unwrap() ==> final(output)@[k]==result(s@,start as int,count as int,cap as int,fuel as nat).unwrap()[k],
        forall|k:int| write<=k<old(output).len() ==> final(output)@[k]==old(output)@[k],
{
    if cap==write {return process_output(s,start,count,cap,fuel,output);}
    reveal(result);
    let mut c=Cursor::new(s,start,count,cap)?;
    let mut left=fuel;
    while !c.done() && left>0
        invariant c.valid(s@,cap as int),left<=fuel,c.end()==start as int+count-4,
            result(s@,start as int,count as int,cap as int,fuel as nat)==finish(s@,c.end(),cap as int,c.model(),left as nat),
            output.len()==old(output).len(),write<=output.len(),
            forall|k:int| 0<=k<write && k<c.produced ==> output@[k]==c.history@[k],
            forall|k:int| write<=k<output.len() ==> output@[k]==old(output)@[k],
        decreases left,
    {
        if c.produced<write && c.left>0 && (c.mode==1 && c.bits.bit==0 || c.mode==3 && c.distance>0 && c.distance<=c.produced && c.distance<=c.window){
            let mut n=c.left.min(left).min(write-c.produced).min(cap-c.produced).min(32768-c.produced%32768);
            if c.mode==1{n=n.min(c.bits.end-c.bits.at);}
            else{n=n.min(c.distance).min(32768-(c.produced-c.distance)%32768);}
            if n>=8{
                proof{finish_chunk(s@,c.end(),cap as int,c.model(),n as nat,left as nat);}
                let pos=c.produced;let ghost before=c.history@;let ghost before_output=output@;
                c.copy_run(s,cap,output,pos,n);left=left-n;
                assert forall|k:int|0<=k<write && k<c.produced implies output@[k]==c.history@[k] by{
                    if k<pos{
                        assert(output@[k]==before_output[k]);
                        assert(before_output[k]==before[k]);
                        assert(c.history@[k]==before[k]);
                    }else{
                        assert(output@[pos as int+(k-pos)]==c.history@[pos as int+(k-pos)]);
                    }
                };
                continue;
            }
        }
        if c.produced<write && c.produced<cap && c.left>0 && (c.mode==1 && c.bits.bit==0 && c.bits.at<c.bits.end || c.mode==3 && c.distance>0 && c.distance<=c.produced && c.distance<=c.window){
            let mut n=c.left.min(left).min(write-c.produced).min(cap-c.produced);
            let stored=c.mode==1;if stored{n=n.min(c.bits.end-c.bits.at);}
            let base=c.produced;let pending=c.left;let prior_left=left;let at=c.bits.at;let mut i=0usize;
            while i<n
                invariant i<=n,n>0,n<=pending,n<=left+i,left+i==prior_left,
                    c.valid(s@,cap as int),c.end()==start as int+count-4,
                    c.produced==base+i,c.left+i==pending,n<=cap-base,n<=write-base,
                    stored==(c.mode==1),stored ==> c.bits.bit==0 && c.bits.at==at+i && at as int+n<=c.end(),
                    !stored ==> c.mode==3 && 0<c.distance<=c.produced && c.distance<=c.window,
                    result(s@,start as int,count as int,cap as int,fuel as nat)==finish(s@,c.end(),cap as int,c.model(),left as nat),
                    output.len()==old(output).len(),write<=output.len(),
                    forall|k:int|0<=k<write && k<c.produced ==> output@[k]==c.history@[k],
                    forall|k:int|write<=k<output.len() ==> output@[k]==old(output)@[k],
                decreases n-i,
            {
                reveal_with_fuel(finish,1);let ghost previous=c.history@;
                let byte=if stored{c.stored_byte(s,cap)}else{c.match_byte(s,cap)};
                output[base+i]=byte;i=i+1;left=left-1;
                assert forall|k:int|0<=k<write && k<c.produced implies output@[k]==c.history@[k] by{if k==base as int+i-1{}else{assert(c.history@[k]==previous[k]);}};
            }
            assert(left<prior_left);continue;
        }
        reveal_with_fuel(finish,1);
        let pos=c.produced;let ghost previous=c.history@;
        let next=c.step(s,cap)?;left=left-1;
        if let Some(byte)=next {
            if pos<write {output[pos]=byte;}
            assert forall|k:int| 0<=k<write && k<c.produced implies output@[k]==c.history@[k] by {
                if k==pos {assert(c.history@[k]==byte);} else {assert(c.history@[k]==previous[k]);}
            }
        }
    }
    reveal_with_fuel(finish,1);
    if !c.done() {return Err(Error::Limit);}
    Ok(c.produced)
}

// An inhabited codec model: a complete zlib stream containing one stored byte.
proof fn stored_stream_witness()
    ensures result(seq![120u8,1,1,1,0,254,255,65,0,66,0,66],0,12,1,162)==Some(seq![65u8]),
{
    let s=seq![120u8,1,1,1,0,254,255,65,0,66,0,66];
    reveal(field);
    assert(field(s,16,1)==1) by(compute);
    assert(field(s,17,2)==0) by(compute);
    assert(field(s,24,16)==1) by(compute);
    assert(field(s,40,16)==65534) by(compute);
    assert(field(s,56,8)==65) by(compute);
    assert(adler1(seq![65u8])==66) by(compute);
    assert(adler2(seq![65u8])==66) by(compute);
    assert(initial(s,0,12).is_some());
    let v0=initial(s,0,12).unwrap();
    let v1=Model {pos:56,mode:1,left:1,last:true,..v0};
    let v2=Model {pos:64,left:0,bytes:seq![65u8],..v1};
    let v3=Model {mode:4,..v2};
    let v4=Model {mode:5,..v3};
    reveal(transition);
    assert(transition(s,8,1,v0)==Some(v1));
    assert(transition(s,8,1,v1)==Some(v2)) by {assert(Seq::<u8>::empty().push(65) =~= seq![65u8]);}
    assert(transition(s,8,1,v2)==Some(v3));
    assert(transition(s,8,1,v3)==Some(v4));
    reveal_with_fuel(finish,1);
    assert(finish(s,8,1,v4,158)==Some(seq![65u8]));
    assert(finish(s,8,1,v3,159)==Some(seq![65u8]));
    assert(finish(s,8,1,v2,160)==Some(seq![65u8]));
    assert(finish(s,8,1,v1,161)==Some(seq![65u8]));
    assert(finish(s,8,1,v0,162)==Some(seq![65u8]));
    reveal(result);
}

}
