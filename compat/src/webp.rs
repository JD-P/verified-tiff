//! Native WebP workspace ownership, ALPH framing and TIFF channel presentation.
use super::*;
use verified_tiff::{native_webp,native_vp8};

impl Handle {
    fn with_lossless_plan<T>(&self, encoded: &[u8], w: usize, h: usize, budget: &mut Budget,
        decode: impl FnOnce(native_webp::LosslessPlan<'_, '_>, &mut [native_webp::EntropyGroup], &mut Budget) -> R<T>,
    ) -> R<T> {
        let mem = &self.source.mem;
        let count = native_webp::scratch_len(w,h).map_err(err)?;
        if product(count,4)? > self.limits.max_output {return Err((LIMIT,"WebP transform scratch limit"));}
        let mut scratch = Buf::filled(count,[0u8;4],mem)?;
        let plan = native_webp::prepare_lossless(encoded,w,h,&mut scratch,budget).map_err(err)?;
        let groups = plan.groups();
        let mut tables = Buf::new(groups,mem)?;
        for _ in 0..groups {tables.push(native_webp::EntropyGroup::empty())?;}
        decode(plan,&mut tables,budget)
    }

    fn webp_lossless(&self,encoded:&[u8],w:usize,h:usize,budget:&mut Budget)->R<Buf<[u8;4]>>{
        self.with_lossless_plan(encoded,w,h,budget,|plan,tables,budget| {
            let mut rgba=Buf::filled(product(w,h)?,[0u8;4],&self.source.mem)?;
            plan.decode(tables,&mut rgba,budget).map_err(err)?;
            Ok(rgba)
        })
    }

    fn compressed_alpha(&self,alpha:&[u8],w:usize,h:usize,rgba:&mut [[u8;4]],budget:&mut Budget)->R<Buf<u8>> {
        let mem = &self.source.mem;
        let mut mask = Buf::zeros(rgba.len(),self.limits.max_output,mem)?;
        // ALPH omits the five-byte VP8L image header.
        let chunk=alpha.len().checked_add(4).ok_or((LIMIT,"WebP alpha framing overflow"))?;
        let total=chunk.checked_add(20+chunk%2).ok_or((LIMIT,"WebP alpha framing overflow"))?;
        let size=u32::try_from(chunk).map_err(|_|(LIMIT,"WebP alpha chunk too large"))?;
        let riff=u32::try_from(total-8).map_err(|_|(LIMIT,"WebP alpha container too large"))?;
        let mut stream=Buf::zeros(total,self.limits.max_output,mem)?;
        stream[..4].copy_from_slice(b"RIFF");stream[4..8].copy_from_slice(&riff.to_le_bytes());stream[8..16].copy_from_slice(b"WEBPVP8L");
        stream[16..20].copy_from_slice(&size.to_le_bytes());stream[20]=47;
        let dimensions=(w-1) as u32|(((h-1) as u32)<<14);stream[21..25].copy_from_slice(&dimensions.to_le_bytes());
        stream[25..25+alpha.len()-1].copy_from_slice(&alpha[1..]);
        self.with_lossless_plan(&stream,w,h,budget,|plan,tables,budget| {
            if !plan.try_decode_alpha(tables,&mut mask,budget).map_err(err)? {
                // Cross-channel prediction and cache hashing need all four
                // channels. Reuse the final color destination before rendering.
                plan.decode(tables,rgba,budget).map_err(err)?;
                for (dst,pixel) in mask.iter_mut().zip(rgba.iter()) {*dst=pixel[1];}
            }
            Ok(())
        })?;
        Ok(mask)
    }

    fn webp_lossy(&self,encoded:&[u8],w:usize,h:usize,container:native_webp::Container,budget:&mut Budget)->R<Buf<[u8;4]>>{
        let mem=&self.source.mem;
        let mut rgba=Buf::filled(product(w,h)?,[0u8;4],mem)?;
        let mut alpha=None;
        if container.alpha_start!=0 {
            let payload=&encoded[container.alpha_start..container.alpha_end];
            let header=native_webp::inspect_alpha(payload).map_err(err)?;
            let mask=if header.compressed {
                Some(self.compressed_alpha(payload,w,h,&mut rgba,budget)?)
            }else{
                if payload.len()-1!=rgba.len(){return Err((INVALID,"WebP alpha plane size mismatch"));}
                None
            };
            alpha=Some((header.filter,&payload[1..],mask));
        }
        {
            let info=native_vp8::storage(w,h).map_err(err)?;
            let mut yuv=Buf::zeros(info.bytes,self.limits.max_output,mem)?;
            let mut columns=Buf::new(info.columns,mem)?;for _ in 0..info.columns{columns.push(native_vp8::Context::empty())?;}
            let mut filters=Buf::new(info.blocks,mem)?;for _ in 0..info.blocks{filters.push(native_vp8::Filter::empty())?;}
            native_vp8::decode_yuv(encoded,w,h,&mut yuv,&mut columns,&mut filters,budget).map_err(err)?;
            native_vp8::render_rgba(&yuv,w,h,&mut rgba,budget).map_err(err)?;
        }
        if let Some((filter,payload,mask))=alpha {
            // A raw plane can borrow the input until the color workspace is freed.
            let mut mask=match mask {
                Some(decoded)=>decoded,
                None=>{
                    let mut decoded=Buf::zeros(payload.len(),self.limits.max_output,mem)?;
                    decoded.copy_from_slice(payload);
                    decoded
                }
            };
            native_webp::unfilter_alpha(&mut mask,w,h,filter,budget).map_err(err)?;
            for (pixel,alpha) in rgba.iter_mut().zip(mask.iter()){pixel[3]=*alpha;}
        }
        Ok(rgba)
    }
    pub fn webp(&self,encoded:&[u8],rows:usize,needed:usize,budget:&mut Budget)->R<Buf<u8>>{
        let m=&self.meta;
        if m.bits!=8 || !matches!(m.format,1|4) || m.photo!=2 || m.planar!=1 || !matches!(m.ch,3|4) || m.predictor!=1 || m.fill!=1{
            return Err((NOTIMPL,"WebP requires contiguous 8-bit RGB or RGBA"));
        }
        let container=native_webp::inspect(encoded,m.bw,rows).map_err(err)?;
        let rgba=if container.lossless{self.webp_lossless(encoded,m.bw,rows,budget)?}else{self.webp_lossy(encoded,m.bw,rows,container,budget)?};
        let bytes=product(rgba.len(),m.ch)?;
        if m.ch==4 && bytes==needed && needed<=self.limits.max_output {
            return Ok(rgba.into_bytes());
        }
        let mut out=Buf::zeros(needed,self.limits.max_output,&self.source.mem)?;
        if bytes>out.len(){return Err((INVALID,"WebP sample size mismatch"));}
        if m.ch==4{out[..bytes].copy_from_slice(rgba.as_flattened());}
        else{for (dst,pixel) in out[..bytes].chunks_exact_mut(3).zip(rgba.iter()){
            dst[0]=pixel[0];dst[1]=pixel[1];dst[2]=pixel[2];
        }}
        Ok(out)
    }
}
