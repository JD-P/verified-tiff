//! Byte-string LZ history semantics and framed output operations.
use super::*;
verus! {
pub(super) open spec fn matched(prefix:Seq<u8>,distance:usize,count:usize) -> Seq<u8> {
    prefix+Seq::new(count as nat,|i:int|prefix[prefix.len() as int-distance+i%(distance as int)])
}
pub(super) fn append_match(out:&mut[u8],at:usize,distance:usize,count:usize)
    requires 0<distance<=at<=old(out).len(),count<=old(out).len()-at,
    ensures final(out).len()==old(out).len(),
        final(out)@.take(at as int+count)==matched(old(out)@.take(at as int),distance,count),
        forall|k:int|at as int+count<=k<old(out).len() ==> final(out)@[k]==old(out)@[k],
{
    let n = count.min(distance);
    if distance == 1 {
        let byte = out[at-1];
        fill_byte_run(out, at, count, byte);
    } else {
        copy_from_prefix(out, at-distance, at, n);
        assert forall|j:int| 0 <= j < n implies #[trigger] out@[at as int+j] == old(out)@[at as int-distance+j%(distance as int)] by {
            vstd::arithmetic::div_mod::lemma_small_mod(j as nat, distance as nat);
        }
        // Double the initialized period for overlapping matches.
        let mut done = n;
        while done < count
            invariant 0 < distance <= at, done <= count <= out.len()-at, out.len()==old(out).len(),
                done < count ==> done > 0 && (done as int) % (distance as int) == 0,
                forall|k:int| 0 <= k < at ==> out@[k] == old(out)@[k],
                forall|j:int| 0 <= j < done ==> #[trigger] out@[at as int+j] == old(out)@[at as int-distance+j%(distance as int)],
                forall|k:int| at as int+count <= k < out.len() ==> out@[k] == old(out)@[k],
            decreases count-done,
        {
            let block = done.min(count-done);
            let ghost prior = out@;
            copy_from_prefix(out, at, at+done, block);
            assert forall|j:int| done <= j < done+block implies #[trigger] out@[at as int+j] == old(out)@[at as int-distance+j%(distance as int)] by {
                let d = distance as int;
                vstd::arithmetic::div_mod::lemma_add_mod_noop(done as int, j-done, d);
                quotient_remainder(j-done,d);
                vstd::arithmetic::div_mod::lemma_small_mod(((j-done)%d) as nat, distance as nat);
                assert(j % d == (j-done) % d);
                assert(prior[at as int+(j-done)] == old(out)@[at as int-distance+(j-done)%d]);
                assert(out@[at as int+done+(j-done)] == prior[at as int+(j-done)]);
            }
            proof {
                if done+block < count {
                    assert(block == done);
                    vstd::arithmetic::div_mod::lemma_small_mod(0, distance as nat);
                    vstd::arithmetic::div_mod::lemma_add_mod_noop(done as int, done as int, distance as int);
                    assert((done as int + block) % (distance as int) == 0);
                }
            }
            done += block;
        }
    }
    assert(out@.take(at as int+count) =~= matched(old(out)@.take(at as int),distance,count)) by {
        assert forall|k:int|0<=k<at as int+count implies out@[k]==matched(old(out)@.take(at as int),distance,count)[k] by {
            if k >= at {
                quotient_remainder(k-at,distance as int);
                assert(out@[at as int+(k-at)] == old(out)@[at as int-distance+(k-at)%(distance as int)]);
            }
        }
    }
}
pub(super) fn append_literals(input:&[u8],start:usize,count:usize,out:&mut[u8],at:usize)
    requires start<=input.len(),count<=input.len()-start,at<=old(out).len(),count<=old(out).len()-at,
    ensures final(out).len()==old(out).len(),
        final(out)@.take(at as int+count)==old(out)@.take(at as int)+input@.subrange(start as int,start as int+count),
        forall|k:int|at as int+count<=k<old(out).len() ==> final(out)@[k]==old(out)@[k],
{
    copy_byte_run(input,start,out,at,count,false);
    let ghost expected=old(out)@.take(at as int)+input@.subrange(start as int,start as int+count);
    assert forall|k:int|0<=k<at as int+count implies out@[k]==expected[k] by {
        if k<at {}else{assert(out@[at as int+(k-at)]==input@[start as int+(k-at)]);}
    }
    assert(out@.take(at as int+count) =~= expected);
}

pub(super) fn append_repeat(out:&mut[u8],at:usize,count:usize,value:u8)
    requires at<=old(out).len(),count<=old(out).len()-at,
    ensures final(out).len()==old(out).len(),
        final(out)@.take(at as int+count)==old(out)@.take(at as int)+Seq::new(count as nat,|i:int|value),
        forall|k:int|at as int+count<=k<old(out).len() ==> final(out)@[k]==old(out)@[k],
{
    let mut i=0usize;
    while i<count
        invariant i<=count,at<=out.len(),count<=out.len()-at,out.len()==old(out).len(),
            forall|k:int|0<=k<at ==> out@[k]==old(out)@[k],
            forall|k:int|at<=k<at as int+i ==> out@[k]==value,
            forall|k:int|at as int+count<=k<out.len() ==> out@[k]==old(out)@[k],
        decreases count-i,
    {out[at+i]=value;i=i+1;}
    assert(out@.take(at as int+count) =~= old(out)@.take(at as int)+Seq::new(count as nat,|i:int|value));
}
}
