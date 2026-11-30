//! Finish a bounded, single-strip grayscale read before publishing caller pixels.
use super::*;
use std::{mem::MaybeUninit, slice};
use verified_tiff::{adapter_geometry, gray_rows, native, spend};

/// LLVM and C may assume alignment for word stores. Unaligned rasters,
/// padded regions and horizontal reversals use the byte-oriented renderer.
#[no_mangle]
pub unsafe extern "C" fn vt_try_gray(
    p: *mut c_void, x: u32, y: u32, width: u32, height: u32,
    orientation: u32, dst: *mut u32,
) -> i32 {
    guard(-1, || {
        let h = handle(p)?;
        if matches!(h.meta.compression,2|3|4) {
            return fax_gray(h,x,y,width,height,orientation,dst);
        }
        let m = &mut h.meta;
        if m.compression != 5 || m.tiled || m.offsets.len() != 1
            || m.ch != 1 || m.planar != 1 || m.format != 1 || m.photo > 1
            || !matches!(m.bits, 1 | 8) || m.predictor != 1 || m.fill != 1
            || !m.extra.is_empty() || h.cache.is_some() || h.stream.is_some()
            || dst.is_null() || !dst.is_aligned()
        {
            return Ok(0);
        }
        let (x, y, w, rows) = (x as usize, y as usize, width as usize, height as usize);
        if w == 0 || rows == 0 || w > 65536 || x > m.width || w > m.width - x
            || y > m.height || rows != m.height - y || (m.bits == 1 && x % 8 != 0)
        {
            return Ok(0);
        }
        // A crop ending earlier uses the resumable reader and leaves the suffix unread.
        let (flip_x, flip_y) = adapter_geometry::orientation(m.orientation, orientation as usize).map_err(err)?;
        if flip_x { return Ok(0); }

        let stride = m.row_bytes(m.width)?;
        let needed = product(stride, m.height)?;
        // Small strips already have a checked cache. Limit the extra workspace
        // independently of the handle's configured maximums for larger strips.
        const MAX_SCRATCH: usize = 64 << 20;
        if needed <= 65536 || needed > MAX_SCRATCH || needed > h.limits.max_output {
            return Ok(0);
        }
        let pixels = product(w, rows)?;
        let output_bytes = product(pixels, std::mem::size_of::<u32>())?;
        if output_bytes > h.limits.max_output || output_bytes > isize::MAX as usize {
            return Err((LIMIT, "RGBA output limit"));
        }
        let dst_end = (dst as usize).checked_add(output_bytes).ok_or((INVALID, "RGBA address wrap"))?;
        let count = usize::try_from(m.counts.get(&mut h.source, 0)?)
            .map_err(|_| (LIMIT, "encoded strip count overflow"))?;
        if count > MAX_SCRATCH - needed || count > h.source.input { return Ok(0); }
        h.rendered = None;
        if !h.source.mem.fits(count.max(needed), count + needed) { return Ok(0); }

        let quota = native::work_limit(count, needed).map_err(err)?;
        // Keep both streaming reservations. The direct renderer also accounts
        // for every published pixel and the fixed-size bilevel lookup table.
        let both = product(quota, 2)?;
        if both > h.work { return Err((LIMIT, "LZW validation/decode budget")); }
        let presentation = pixels + if m.bits == 1 { 256 * 8 } else { 0 };
        if presentation > h.work - both { return Ok(0); }
        let mut budget = Budget { remaining: h.work - presentation };
        spend(&mut budget, quota).map_err(err)?; // native::decode charges the other reservation.
        let off = m.offsets.get(&mut h.source, 0)?;
        let mut raw = match Buf::zeros(count, h.source.input, &h.source.mem) {
            Ok(b) => b, Err(_) => return Ok(0),
        };
        let mut plane = match Buf::zeros(needed, h.limits.max_output, &h.source.mem) {
            Ok(b) => b, Err(_) => return Ok(0),
        };
        h.source.read_into(off, &mut raw)?;
        native::decode(&raw, 5, stride, needed, needed, &mut plane, &mut budget).map_err(err)?;
        drop(raw);

        let start = plane.as_ptr() as usize;
        let end = start.checked_add(plane.len()).ok_or((INVALID, "decoded strip address wrap"))?;
        if (dst as usize) < end && start < dst_end { return Err((INVALID, "overlapping RGBA output")); }
        // The complete source and destination rectangles are in bounds before
        // the first store. No further callback, allocation or decode can fail.
        let skip = if m.bits == 1 { x / 8 } else { x };
        let source = &plane[y * stride .. (y + rows) * stride];
        let out = slice::from_raw_parts_mut(dst.cast::<MaybeUninit<u32>>(), pixels);
        let invert = m.photo == 0;
        let table = (m.bits == 1).then(|| gray_rows::bilevel_table(invert));
        for (i, dest) in out.chunks_exact_mut(w).enumerate() {
            let row = if flip_y { rows - 1 - i } else { i };
            let src = &source[row * stride + skip .. (row + 1) * stride];
            if let Some(lut) = &table { gray_rows::bilevel(src, lut, dest); }
            else { gray_rows::gray8(src, invert, dest); }
        }
        Ok(1)
    })
}

/// Validate every touched strip in private packed storage, then initialize the
/// caller's words. No allocation, callback or fallible decoder follows a store.
unsafe fn fax_gray(h:&mut Handle,x:u32,y:u32,width:u32,height:u32,orientation:u32,dst:*mut u32)->R<i32>{
    let m=&h.meta;
    if m.tiled || m.ch!=1 || m.planar!=1 || m.format!=1 || m.photo>1 || m.bits!=1
        || m.predictor!=1 || !matches!(m.fill,1|2) || !m.extra.is_empty()
        || h.cache.is_some() || h.stream.is_some() || dst.is_null() || !dst.is_aligned() {return Ok(0);}
    let (x,y,w,rows)=(x as usize,y as usize,width as usize,height as usize);
    if w==0 || rows==0 || w>65536 || x%8!=0 || x>m.width || w>m.width-x || y>m.height || rows!=m.height-y {return Ok(0);}
    let (flip_x,flip_y)=adapter_geometry::orientation(m.orientation,orientation as usize).map_err(err)?;
    if flip_x{return Ok(0);}
    let first_strip=y/m.bh;let first_row=product(first_strip,m.bh)?;
    let stride=m.row_bytes(m.width)?;let needed=product(stride,m.height-first_row)?;
    let pixels=product(w,rows)?;let output_bytes=product(pixels,4)?;
    const MAX_SCRATCH:usize=64<<20;
    if needed>MAX_SCRATCH || needed>h.limits.max_output{return Ok(0);}
    if output_bytes>h.limits.max_output || output_bytes>isize::MAX as usize{return Err((LIMIT,"RGBA output limit"));}
    let dst_end=(dst as usize).checked_add(output_bytes).ok_or((INVALID,"RGBA address wrap"))?;
    let mut quota=pixels.checked_add(256*8).ok_or((LIMIT,"RGBA presentation work"))?;
    if quota>h.work{return Ok(0);}
    let mut max_count=0usize;
    let segments=h.meta.per_plane()?;
    for k in first_strip..segments{
        let rows=h.meta.segment_rows(k)?;
        let count=usize::try_from(h.meta.counts.get(&mut h.source,k)?).map_err(|_|(LIMIT,"encoded strip count overflow"))?;
        max_count=max_count.max(count);
        let fee=product(count,64)?.checked_add(product(product(h.meta.bw,rows)?,4)?)
            .and_then(|n|n.checked_add(rows.checked_mul(64)?)).and_then(|n|n.checked_add(1))
            .ok_or((LIMIT,"fax work overflow"))?;
        quota=quota.checked_add(product(fee,if h.meta.compression==2{1}else{2})?).ok_or((LIMIT,"fax work overflow"))?;
        if quota>h.work || max_count>MAX_SCRATCH-needed || max_count>h.source.input{return Ok(0);}
    }
    if quota>h.work || max_count>MAX_SCRATCH-needed || max_count>h.source.input
        || !h.source.mem.fits(max_count.max(needed),max_count+needed) {return Ok(0);}
    h.rendered=None;
    let mut plane=match Buf::zeros(needed,h.limits.max_output,&h.source.mem){Ok(b)=>b,Err(_)=>return Ok(0)};
    let mut budget=Budget{remaining:h.work-pixels-256*8};
    for k in first_strip..segments{
        let off=h.meta.offsets.get(&mut h.source,k)?;
        let count=usize::try_from(h.meta.counts.get(&mut h.source,k)?).map_err(|_|(LIMIT,"encoded strip count overflow"))?;
        let raw=h.source.read(off,count)?;
        let strip_rows=h.meta.segment_rows(k)?;
        let start=product(product(k-first_strip,h.meta.bh)?,stride)?;
        let end=start.checked_add(product(stride,strip_rows)?).ok_or((LIMIT,"fax plane extent"))?;
        h.fax_into(&raw,strip_rows,&mut plane[start..end],&mut budget)?;
    }
    let start=plane.as_ptr() as usize;let end=start.checked_add(plane.len()).ok_or((INVALID,"decoded plane address wrap"))?;
    if (dst as usize)<end && start<dst_end{return Err((INVALID,"overlapping RGBA output"));}
    let out=slice::from_raw_parts_mut(dst.cast::<MaybeUninit<u32>>(),pixels);
    let table=gray_rows::bilevel_table(h.meta.photo==0);
    for (i,dest) in out.chunks_exact_mut(w).enumerate(){
        let row=y-first_row+if flip_y{rows-1-i}else{i};
        gray_rows::bilevel(&plane[row*stride+x/8..(row+1)*stride],&table,dest);
    }
    Ok(1)
}
