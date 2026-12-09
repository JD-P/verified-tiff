//! Bounded input windows and resumable native reads at the unverified I/O
//! boundary. Packet, LZW dictionary, bit and Deflate steps are verified core
//! operations. Partial reads retain a budgeted cursor. Reads reaching the last
//! logical byte check the codec ending before committing their private output.
use super::*;
use verified_tiff::{native_stream as core,native_samples as ns,native,adapter_window as window,adapter_bounds as checked};
const WINDOW:usize=65536;
struct Input{data:Buf<u8>,len:usize,loaded:usize,count:usize,off:u64,at:usize,bit:usize,reverse:bool}
impl Input{
    fn new(source:&mut Source,off:u64,count:usize,reverse:bool)->R<Self>{
        if !checked::source_range(source.len,off,count){return Err((INVALID,"segment outside input"));}
        let data=Buf::zeros(count.min(WINDOW),source.input,&source.mem)?;
        let mut s=Self{data,len:0,loaded:0,count,off,at:0,bit:0,reverse};s.ensure(source,WINDOW)?;Ok(s)
    }
    #[inline(always)]
    fn ensure(&mut self,source:&mut Source,n:usize)->R<()>{
        if self.len-self.at>=n||self.loaded==self.count{return Ok(());}
        self.refill(source)
    }
    #[cold]
    fn refill(&mut self,source:&mut Source)->R<()>{
        let (rest,n,loaded)=window::refill_plan(self.data.len(),self.len,self.at,self.loaded,self.count).map_err(err)?;
        window::compact(&mut self.data,self.at,self.len).map_err(err)?;
        // Publish cursor updates only after the exact checked source span arrives.
        let off=checked::source_offset(self.off,self.loaded,n,source.len).map_err(err)?;
        source.read_into(off,&mut self.data[rest..rest+n])?;
        if self.reverse{ns::reverse_bits(&mut self.data[rest..rest+n]);}
        self.at=0;self.loaded=loaded;self.len=rest+n;Ok(())
    }
    fn remaining_bits(&self)->R<u128>{window::remaining(self.count,self.loaded,self.len,self.at,self.bit).map_err(err)}
}
#[derive(Clone, Copy)]
struct SegmentSpec {
    off: u64,
    count: usize,
    codec: u16,
    row: usize,
    needed: usize,
    cap: usize,
    reverse: bool,
}

enum Engine {
    Pack { data: usize, left: usize, repeat: bool },
    Lzw { state: core::Lzw, phrase: [u8;4096], at: usize, len: usize, previous_data: bool },
    LzwOutput(IndexedLzw),
    LzwDirect(DirectLzw),
    Zlib(core::Inflater),
}

struct DirectLzw {
    state: verified_tiff::LzwOutput,
    first: bool,
    previous_data: bool,
    legacy: bool,
}

struct IndexedLzw {
    decoder: DirectLzw,
    samples: Buf<u8>,
}

impl DirectLzw {
    // Work through one resident window at a time so the bit cursor stays local.
    // Charge for both code actions and every output byte of each data phrase.
    fn advance(&mut self, output: &mut [u8], input: &mut Input, source: &mut Source,
               end: usize, finish: bool,
               budget: &mut Budget) -> R<bool> {
        let needed = output.len();
        while self.state.written() < end || finish {
            input.ensure(source, 3)?;
            let bytes = &input.data[..input.len];
            let last = input.loaded == input.count;
            let (mut at, mut bit) = (input.at, input.bit);
            let start = self.state.written();
            // Every code consumes at least nine bits. This upper bound admits
            // the whole batch before any of its dictionary or copy work.
            let bound = 2 * (bytes.len() - at) + (needed - start) + 1;
            if bound > budget.remaining { return Err((LIMIT, "LZW window work limit")); }
            let mut done = false;
            while (self.state.written() < end || finish) && (last || bytes.len() - at >= 3) {
                if self.state.written() == needed && self.previous_data && last
                    && window::remaining(input.count, input.loaded, input.len, at, bit).map_err(err)? < 8 {
                    done = true;
                    break;
                }
                let code;
                (code, at, bit) = core::lzw_code(bytes, at, bit, self.state.width(self.legacy), self.legacy).map_err(err)?;
                if self.first && code != 256 { return Err((INVALID, "missing initial LZW clear")); }
                self.first = false;
                self.previous_data = code != 256 && code != 257;
                match code {
                    256 => self.state.clear(output, needed),
                    257 => {
                        if self.state.written() != needed || !last
                            || window::remaining(input.count, input.loaded, input.len, at, bit).map_err(err)? >= 8 {
                            return Err((INVALID, "LZW ending/length"));
                        }
                        done = true;
                        break;
                    }
                    _ => {
                        self.state.append(code, self.legacy, needed, output).map_err(err)?;
                    }
                }
            }
            // A code advances at least one whole input byte, even from a
            // nonzero bit cursor. Two units per byte cover both code actions.
            let work = 2 * (at - input.at) + (self.state.written() - start) + usize::from(done);
            verified_tiff::spend(budget, work).map_err(err)?;
            input.at = at;
            input.bit = bit;
            if done { return Ok(true); }
        }
        Ok(false)
    }
}

impl IndexedLzw {
    fn advance(&mut self, input: &mut Input, source: &mut Source, end: usize, finish: bool,
               budget: &mut Budget) -> R<bool> {
        self.decoder.advance(&mut self.samples, input, source, end, finish, budget)
    }
}

struct Stream {
    input: Input,
    produced: usize,
    needed: usize,
    cap: usize,
    row: usize,
    done: bool,
    budget: Budget,
}

impl Stream {
    fn open(source: &mut Source, spec: SegmentSpec, quota: usize, retain_lzw_output: bool,
            direct_lzw_output: Option<&[u8]>) -> R<(Self, Engine)> {
        let SegmentSpec { off, count, codec, row, needed, cap, reverse } = spec;
        if row == 0 || needed == 0 || needed > cap { return Err((INVALID, "stream geometry")); }
        let mut input = Input::new(source, off, count, reverse)?;
        let engine = match codec {
            32773 => Engine::Pack { data: 0, left: 0, repeat: false },
            5 => {
                if input.len < 2 { return Err((INVALID, "short LZW stream")); }
                let legacy = input.data[0] == 0 && input.data[1] & 1 != 0;
                // Recorded phrase positions can use the private decoded prefix
                // directly. Leave space for later rows and predictor scratch.
                let decoder = |output: &[u8]| DirectLzw {
                    state: verified_tiff::LzwOutput::new(output, needed),
                    first: true, previous_data: false, legacy,
                };
                let retained_total = needed.checked_mul(4);
                let samples = if direct_lzw_output.is_none() && retain_lzw_output
                    && retained_total.is_some_and(|total| source.mem.fits(needed, total)) {
                    Buf::zeros(needed, needed, &source.mem).ok()
                } else { None };
                if let Some(output) = direct_lzw_output {
                    Engine::LzwDirect(decoder(output))
                } else if let Some(samples) = samples {
                    Engine::LzwOutput(IndexedLzw { decoder: decoder(&samples), samples })
                } else {
                    Engine::Lzw { state: core::Lzw::new(legacy), phrase: [0;4096], at: 0, len: 0, previous_data: false }
                }
            }
            8 | 32946 => {
                let state = core::Inflater::new(&input.data[..input.len], cap).map_err(err)?;
                input.at = 2;
                Engine::Zlib(state)
            }
            _ => return Err((NOTIMPL, "codec requires a complete segment")),
        };
        let stream = Self { input, produced: 0, needed, cap, row, done: false, budget: Budget { remaining: quota } };
        Ok((stream, engine))
    }

    /// Decode up to one output span. When skipping, skip_until is the absolute
    /// start of the requested output, even across scratch-buffer boundaries.
    fn pull(&mut self, engine: &mut Engine, source: &mut Source, out: &mut [u8], skip_until: usize) -> R<usize> {
        let discard = self.produced < skip_until;
        let mut written = 0;
        let input = &mut self.input;
        match engine {
            Engine::Pack { data, left, repeat } => {
                let mut row_left = self.row - self.produced % self.row;
                while written < out.len() {
                    if *left != 0 {
                        // The previous byte-sized request stopped inside a packet.
                        let n = (*left).min(out.len() - written);
                        verified_tiff::spend(&mut self.budget, 1 + n).map_err(err)?;
                        if !discard {
                            if *repeat { out[written..written+n].fill(input.data[*data]); }
                            else { out[written..written+n].copy_from_slice(&input.data[*data..*data+n]); }
                        }
                        if !*repeat { *data += n; }
                        *left -= n;
                        self.produced += n;
                        written += n;
                        row_left -= n;
                        if row_left == 0 { row_left = self.row; }
                        continue;
                    }
                    input.ensure(source, 129)?;
                    if input.at == input.len {
                        verified_tiff::spend(&mut self.budget, 1).map_err(err)?;
                        if self.produced != self.needed { return Err((INVALID, "short PackBits stream")); }
                        self.done = true;
                        break;
                    }
                    // Consume complete packets against one stable input slice.
                    // A partial final packet stays live until the next call.
                    let bytes = &input.data[..input.len];
                    let last_window = input.loaded == input.count;
                    let mut at = input.at;
                    let mut produced = self.produced;
                    while written < out.len() && at < bytes.len() && (last_window || bytes.len() - at >= 129) {
                        let (next, pos, n, run) = core::packet(bytes, at, row_left, 0, self.needed - produced).map_err(err)?;
                        at = next;
                        verified_tiff::spend(&mut self.budget, 1).map_err(err)?;
                        if n == 0 { continue; }
                        if n > out.len() - written {
                            (*data, *left, *repeat) = (pos, n, run);
                            break;
                        }
                        verified_tiff::spend(&mut self.budget, n + 1).map_err(err)?;
                        if !discard {
                            if run { out[written..written+n].fill(bytes[pos]); }
                            else { out[written..written+n].copy_from_slice(&bytes[pos..pos+n]); }
                        }
                        written += n;
                        produced += n;
                        row_left = if n == row_left { self.row } else { row_left - n };
                    }
                    input.at = at;
                    self.produced = produced;
                }
            }
            Engine::Lzw { state, phrase, at, len, previous_data } => {
                while written < out.len() {
                    if *at == *len {
                        verified_tiff::spend(&mut self.budget, 1).map_err(err)?;
                        if self.produced == self.needed && *previous_data && input.remaining_bits()? < 8 {
                            self.done = true;
                            break;
                        }
                        input.ensure(source, 3)?;
                        let (code, next, bit) = core::lzw_code(&input.data[..input.len], input.at, input.bit, state.width(), state.is_legacy()).map_err(err)?;
                        input.at = next;
                        input.bit = bit;
                        // Any phrase skipped this way ends before the first
                        // requested byte, even if it spans two scratch buffers.
                        let phrase_len = state.phrase_len(code).map_err(err)?;
                        let skip_phrase = skip_until.saturating_sub(self.produced) >= phrase_len;
                        *len = if skip_phrase { state.skip(code) } else { state.code(code, phrase) }.map_err(err)?;
                        *at = 0;
                        if *len > self.needed - self.produced { return Err((INVALID, "excess LZW output")); }
                        *previous_data = code != 256 && code != 257;
                        if code == 257 {
                            if self.produced != self.needed || input.remaining_bits()? >= 8 { return Err((INVALID, "LZW ending/length")); }
                            self.done = true;
                            break;
                        }
                        if *len == 0 { continue; }
                    }
                    let n = (*len - *at).min(out.len() - written);
                    verified_tiff::spend(&mut self.budget, 1 + n).map_err(err)?;
                    if !discard { out[written..written+n].copy_from_slice(&phrase[*at..*at+n]); }
                    *at += n;
                    self.produced += n;
                    written += n;
                }
            }
            Engine::LzwOutput(lzw) => {
                let available = self.needed - self.produced;
                written = available.min(out.len());
                let end = self.produced + written;
                self.done = lzw.advance(input, source, end, out.len() > available, &mut self.budget)?;
                if !discard { out[..written].copy_from_slice(&lzw.samples[self.produced..end]); }
                self.produced = end;
            }
            Engine::LzwDirect(lzw) => {
                // This mode is selected only for one complete private output.
                // Its verified dictionary positions refer to this exact slice.
                if self.produced != 0 || out.len() != self.needed {
                    return Err((INVALID, "non-contiguous direct LZW output"));
                }
                written = out.len();
                self.done = lzw.advance(out, input, source, self.needed, true, &mut self.budget)?;
                self.produced = self.needed;
            }
            Engine::Zlib(state) => {
                while written < out.len() {
                    input.ensure(source, 1024)?;
                    let last = input.loaded == input.count;
                    if state.mode() == 4 && !last { return Err((INVALID, "bytes after zlib checksum")); }
                    if input.len < 4 { return Err((INVALID, "short zlib window")); }
                    let space = out.len() - written;
                    let (at, bit, n, done) = state.pull(&input.data[..input.len], input.at, input.bit, input.len-4,
                        last, &mut out[written..], space, &mut self.budget).map_err(err)?;
                    input.at = at;
                    input.bit = bit;
                    written += n;
                    self.produced += n;
                    if done {
                        if self.produced < self.needed || self.produced > self.cap { return Err((INVALID, "zlib output length")); }
                        self.done = true;
                        break;
                    }
                }
            }
        }
        Ok(written)
    }

    fn range(&mut self, engine: &mut Engine, source: &mut Source, start: usize, out: &mut [u8], finish: bool) -> R<()> {
        if start < self.produced || start > self.needed || out.len() > self.needed - start {
            return Err((INVALID, "stream range"));
        }
        if self.produced < start {
            let mut discard = [0u8;4096];
            while self.produced < start {
                let n = (start - self.produced).min(discard.len());
                if self.pull(engine, source, &mut discard[..n], start)? != n { return Err((INVALID, "short stream before requested range")); }
            }
        }
        if self.pull(engine, source, out, 0)? != out.len() { return Err((INVALID, "short stream range")); }
        if finish && !self.done {
            let mut discard = [0u8;4096];
            // Consume permitted final-strip padding, then the codec ending.
            while !self.done { self.pull(engine, source, &mut discard, usize::MAX)?; }
        }
        Ok(())
    }
}
// The cache remains owned by the handle until the C caller commits the result.
enum NativeRange {
    Owned(Buf<u8>),
    Cached(std::ops::Range<usize>),
}

/// A live cursor owns the input window, dictionary/checksum and remaining
/// segment quota. Its decoded prefix is not a whole-segment cache entry.
pub struct Cached {
    segment: usize,
    stream: Stream,
    engine: Buf<Engine>,
    reserved_in_call: bool,
}

impl Cached {
    fn read(&mut self, source: &mut Source, first: usize, out: &mut [u8], finish: bool, budget: &mut Budget) -> R<()> {
        if !self.reserved_in_call {
            // Pay for the remaining work before the operation opens any more segments.
            verified_tiff::spend(budget, self.stream.budget.remaining).map_err(err)?;
        }
        self.stream.range(&mut self.engine[0], source, first, out, finish)?;
        self.reserved_in_call = true;
        Ok(())
    }
}

impl Handle {
    pub fn read_budget(&mut self) -> Budget {
        if let Some(cursor) = &mut self.stream {
            cursor.reserved_in_call = false;
        }
        Budget { remaining: self.work }
    }

    /// Stage consecutive RGBA source rows together when they fit.
    pub fn rgba_rows(&mut self, k:usize, needed:usize, row:usize, first_row:usize,
                     rows:usize, complete:bool, budget:&mut Budget)->R<Option<Buf<u8>>>{
        let bytes=if complete {needed} else {product(row,rows)?};
        if self.meta.compression==1 {
            if !complete || rows<=1 || rows.checked_mul(row)!=Some(needed) || self.meta.predictor!=1
                || (self.meta.bits>8 && self.meta.le!=cfg!(target_endian="little"))
                || bytes>256*1024 || bytes>self.limits.max_output || bytes>self.source.input
                || !self.source.mem.fits(bytes,bytes) {
                return Ok(None);
            }
            // The grouped uncompressed read must retain each row's fixed charge.
            let per_read=native::work_limit(0,0).map_err(err)?;
            verified_tiff::spend(budget,product(rows-1,per_read)?).map_err(err)?;
        } else {
            if !matches!(self.meta.compression,5|8|32946|32773) || (!complete && rows<=1)
                || bytes>1024*1024 || bytes>self.limits.max_output {return Ok(None);}
            let count=usize::try_from(self.meta.counts.get(&mut self.source,k)?).map_err(|_|(LIMIT,"segment count overflow"))?;
            if needed <= WINDOW && count <= WINDOW {
                if complete || self.meta.tiled { return Ok(None); }
                let copies = if self.meta.predictor == 1 && self.meta.le == cfg!(target_endian="little") { 1 } else { 3 };
                if !self.source.mem.fits(bytes.max(count), bytes * copies + count) { return Ok(None); }
            } else if !self.fits_stream_buffer(bytes,count)? { return Ok(None); }
        }
        self.native_range(k,product(first_row,row)?,bytes,self.meta.tiled,budget).map(Some)
    }
    fn fits_stream_buffer(&self,bytes:usize,count:usize)->R<bool>{
        let window=count.min(WINDOW);
        let engine=std::mem::size_of::<Engine>();
        let copies=if self.meta.predictor==1 && self.meta.le==cfg!(target_endian="little") {1} else {3};
        let total=product(bytes,copies)?.checked_add(window).and_then(|n|n.checked_add(engine))
            .ok_or((LIMIT,"stream staging overflow"))?;
        Ok(bytes<=self.limits.max_output && window<=self.source.input
            && self.source.mem.fits(bytes.max(window).max(engine),total))
    }
    pub fn rgba_cached_segment(&mut self,k:usize,needed:usize,complete:bool)->R<bool>{
        if !self.streaming_codec(){return Ok(true);}
        if self.meta.compression==1||needed>65536||(!complete && !self.meta.tiled){return Ok(false);}
        Ok(self.meta.counts.get(&mut self.source,k)?<=65536)
    }
    pub fn streaming_codec(&self)->bool{matches!(self.meta.compression,1|32773|5|8|32946)}
    pub fn transform_native(&self,raw:Buf<u8>,row:usize)->R<Buf<u8>>{
        let m=&self.meta;let n=raw.len();let mem=&self.source.mem;
        if !(1..=6).contains(&m.format)||(m.format==3&&!matches!(m.bits,16|24|32|64))||(matches!(m.format,5|6)&&!matches!(m.bits,16|32|64|128)){return Err((NOTIMPL,"native sample format"));}
        if m.predictor==3{
            if m.format!=3||!matches!(m.bits,16|24|32|64)||!matches!(m.compression,5|8|32946|50000){return Err((NOTIMPL,"floating predictor layout"));}
            let mut out=Buf::zeros(n,self.limits.max_output,mem)?;
            let ch=if m.planar==2{1}else{m.ch};
            let r=match (ch,m.bits){
                (1,16)=>verified_tiff::native_fp::decode_fused(&raw,row,1,2,cfg!(target_endian="little"),&mut out),
                (1,24)=>verified_tiff::native_fp::decode_fused(&raw,row,1,3,cfg!(target_endian="little"),&mut out),
                (1,32)=>verified_tiff::native_fp::decode_fused(&raw,row,1,4,cfg!(target_endian="little"),&mut out),
                (1,64)=>verified_tiff::native_fp::decode_fused(&raw,row,1,8,cfg!(target_endian="little"),&mut out),
                _=>verified_tiff::native_fp::decode_fused(&raw,row,ch,m.bits/8,cfg!(target_endian="little"),&mut out),
            };r.map_err(err)?;Ok(out)
        }else if m.predictor==2{
            if !matches!(m.bits,8|16|32|64)||matches!(m.format,5|6)||!matches!(m.compression,5|8|32946|50000){return Err((NOTIMPL,"horizontal predictor layout"));}
            let mut out=Buf::zeros(n,self.limits.max_output,mem)?;
            let channels=if m.planar==2{1}else{m.ch};
            let r=match (m.bits/8,channels){
                (1,1)=>ns::convert(&raw,row,1,1,m.le,true,cfg!(target_endian="little"),&mut out),
                (2,1)=>ns::convert(&raw,row,1,2,m.le,true,cfg!(target_endian="little"),&mut out),
                (1,3)=>ns::convert(&raw,row,3,1,m.le,true,cfg!(target_endian="little"),&mut out),
                (2,3)=>ns::convert(&raw,row,3,2,m.le,true,cfg!(target_endian="little"),&mut out),
                (4,1)=>ns::convert(&raw,row,1,4,m.le,true,cfg!(target_endian="little"),&mut out),
                (bytes,ch)=>ns::convert(&raw,row,ch,bytes,m.le,true,cfg!(target_endian="little"),&mut out),
            };r.map_err(err)?;Ok(out)
        }else if m.predictor==1{
            let bytes=if matches!(m.format,5|6){m.bits/16}else{m.bits/8};
            if m.le!=cfg!(target_endian="little")&&matches!(m.bits,16|24|32|64|128)&&bytes>1{
                let mut out=Buf::zeros(n,self.limits.max_output,mem)?;ns::swap_components(&raw,bytes,&mut out).map_err(err)?;Ok(out)
            }else{Ok(raw)}
        }else{Err((NOTIMPL,"sample predictor"))}
    }
    pub fn native_range(&mut self,k:usize,start:usize,len:usize,finish_tile:bool,budget:&mut Budget)->R<Buf<u8>>{
        match self.prepare_range(k, start, len, budget, None, finish_tile)? {
            NativeRange::Owned(bytes) => Ok(bytes),
            NativeRange::Cached(range) => {
                let bytes = &self.cache.as_ref().unwrap().1[range];
                let mut out = Buf::new(bytes.len(), &self.source.mem)?;
                out.extend(bytes)?;
                Ok(out)
            }
        }
    }

    pub fn read_native(&mut self, k:usize, start:usize, len:usize, budget:&mut Budget) -> R<&[u8]> {
        // The normal forward scan can reuse both live buffers in place. This
        // cursor was opened under the current directory and sample settings.
        if self.meta.predictor == 1 && (self.meta.le == cfg!(target_endian="little") || self.meta.bits <= 8) {
            if let (Some(cursor), Some(row)) = (&mut self.stream, &mut self.rendered) {
                if cursor.segment == k && start == cursor.stream.produced && len == cursor.stream.row && row.len() == len {
                    let finish = len == cursor.stream.needed - start;
                    let result = cursor.read(&mut self.source, start, row, finish, budget);
                    if finish || result.is_err() { self.stream = None; }
                    result?;
                    return Ok(self.rendered.as_ref().unwrap());
                }
            }
        }
        let previous = self.rendered.take().filter(|b| b.len() == len);
        match self.prepare_range(k, start, len, budget, previous, false)? {
            NativeRange::Owned(bytes) => Ok(self.rendered.insert(bytes)),
            NativeRange::Cached(range) => Ok(&self.cache.as_ref().unwrap().1[range]),
        }
    }

    fn prepare_range(&mut self, k:usize, start:usize, len:usize, budget:&mut Budget,
                     previous:Option<Buf<u8>>, finish_tile:bool) -> R<NativeRange> {
        let segment_rows=self.meta.segment_rows(k)?;
        let (row,rows)=self.native_layout(self.meta.bw,segment_rows)?;let needed=product(row,rows)?;
        if start>needed||len>needed-start{return Err((INVALID,"native range outside segment"));}
        if self.meta.compression != 1 && self.cache.as_ref().is_some_and(|(index, _)| *index == k) {
            return Ok(NativeRange::Cached(start..start+len));
        }
        let (off, count) = match &self.stream {
            Some(cursor) if cursor.segment == k => (cursor.stream.input.off, cursor.stream.input.count),
            _ => {
                let off = self.meta.offsets.get(&mut self.source, k)?;
                let count = usize::try_from(self.meta.counts.get(&mut self.source, k)?).map_err(|_| (LIMIT, "segment count overflow"))?;
                (off, count)
            }
        };
        if len==0{return Buf::new(0,&self.source.mem).map(NativeRange::Owned);}
        if self.meta.compression==1&&self.streaming_codec(){
            if count<needed||off>self.source.len||count as u64>self.source.len-off{return Err((INVALID,"uncompressed segment range"));}
            let (first,last)=checked::row_range(needed,row,start,len).map_err(err)?;let end=start+len;
            if last-first>self.limits.max_output || last-first>self.source.input {return Err((LIMIT,"native range byte limit"));}
            let cost=native::work_limit(last-first,last-first).map_err(err)?;
            if cost>budget.remaining{return Err((LIMIT,"native range work limit"));}budget.remaining-=cost;
            let offset = checked::source_offset(off, first, last-first, self.source.len).map_err(err)?;
            let mut raw = match previous.filter(|b| b.len() == last-first) {
                Some(mut bytes) => { self.source.read_into(offset, &mut bytes)?; bytes }
                None => self.source.read(offset, last-first)?,
            };
            if self.meta.fill==2{ns::reverse_bits(&mut raw);}
            let raw=self.transform_native(raw,row)?;
            if first==start&&last==end{return Ok(NativeRange::Owned(raw));}
            let mut out=Buf::zeros(len,self.limits.max_output,&self.source.mem)?;out.copy_from_slice(&raw[start-first..end-first]);return Ok(NativeRange::Owned(out));
        }
        let small = needed <= 65536 && count <= 65536;
        let whole = start == 0 && len == needed;
        let previous = previous.filter(|_| !whole);
        // A full stored 64 KiB Deflate block is a few framing bytes larger
        // than the old 64 KiB streaming cutoff. Admit that bounded fringe to
        // the already-verified complete decoder instead of opening a 32 KiB
        // persistent inflater solely because of zlib framing overhead.
        let direct_deflate = whole && matches!(self.meta.compression,8|32946)
            && needed<=WINDOW && count<=WINDOW+1024;
        // For modest complete strips, use the private output prefix as
        // Deflate history. Admission covers simultaneous encoded and output
        // allocations, including a possible predictor or byte-order buffer.
        let direct_complete_deflate = whole && matches!(self.meta.compression,8|32946)
            && needed<=256*1024 && count<=256*1024
            && needed<=self.limits.max_output && count<=self.source.input
            && self.source.mem.fits(needed.max(count),2*needed+count);
        if !self.streaming_codec() || (whole && (small || direct_deflate
            || direct_complete_deflate && self.meta.predictor!=1)) {
            self.stream = None;
            self.segment(k, budget)?;
            return Ok(NativeRange::Cached(start..start + len));
        }
        if direct_complete_deflate && (self.meta.tiled || segment_rows==self.meta.bh) {
            // Preserve the large-window reservation before fetching the payload.
            let work_cap = if self.meta.tiled { needed } else { product(row,self.meta.bh)? };
            let quota = native::work_limit(count,work_cap).map_err(err)?;
            verified_tiff::spend(budget,product(quota,2)?).map_err(err)?;
            self.stream = None;
            self.segment(k,&mut Budget{remaining:quota})?;
            return Ok(NativeRange::Cached(start..start + len));
        }
        let cap = if matches!(self.meta.compression, 8 | 32946) && !self.meta.tiled {
            let (stride, groups) = self.native_layout(self.meta.bw, self.meta.bh)?;
            product(stride, groups)?
        } else {
            needed
        };
        if small && cap > self.limits.max_output { return Err((LIMIT, "native segment output limit")); }
        if whole && self.meta.compression == 5 && needed <= 1048576 && count <= 1048576
            && needed <= self.limits.max_output && count <= self.source.input {
            let copies = if self.meta.predictor == 1 && self.meta.le == cfg!(target_endian="little") { 1 } else { 3 };
            let peak = product(needed, copies)?.checked_add(count).ok_or((LIMIT, "LZW staging extent"))?;
            if self.source.mem.fits(needed.max(count), peak) {
                self.stream = None;
                self.cache = None;
                let quota = native::work_limit(count, needed).map_err(err)?;
                verified_tiff::spend(budget, product(quota, 2)?).map_err(err)?;
                let encoded = self.source.read(off, count)?;
                return self.decode_segment(k, encoded, &mut Budget { remaining: quota }).map(NativeRange::Owned);
            }
        }

        let end = start + len;
        // Predictors and component swaps need their complete source rows.
        let (first, last) = if self.meta.predictor == 1
            && (self.meta.le == cfg!(target_endian="little") || self.meta.bits <= 8) {
            (start, end)
        } else {
            checked::row_range(needed, row, start, len).map_err(err)?
        };
        let cached = self.stream.take().filter(|c| c.segment == k && c.stream.produced <= first);
        if cached.is_none() { self.cache = None; }
        let mut raw = match previous.filter(|buf| buf.len() == last - first) {
            Some(buf) => buf,
            None => Buf::zeros(last - first, self.limits.max_output, &self.source.mem)?,
        };
        let finish = end == needed || finish_tile;
        let next = if let Some(mut cursor) = cached {
            cursor.read(&mut self.source, first, &mut raw, finish, budget)?;
            if finish { None } else { Some(cursor) }
        } else {
            // Subsampled Deflate strips retain the original conservative work
            // allowance for every image row. Codec output uses storage bands.
            let work_cap = if !small && !self.meta.tiled && matches!(self.meta.compression, 8 | 32946) {
                product(row, self.meta.bh)?
            } else { cap };
            let quota = native::work_limit(count, work_cap).map_err(err)?;
            let reservation = if small { quota } else { product(quota, 2)? };
            verified_tiff::spend(budget, reservation).map_err(err)?;
            let spec = SegmentSpec { off, count, codec: self.meta.compression, row, needed, cap, reverse: self.meta.fill == 2 };
            self.open_range(k, spec, quota, first, &mut raw, finish)?
        };
        let native = self.transform_native(raw, row)?;
        let result = if first == start && last == end {
            native
        } else {
            let mut out = Buf::new(len, &self.source.mem)?;
            out.extend(&native[start-first..end-first])?;
            out
        };
        self.stream = next;
        Ok(NativeRange::Owned(result))
    }

    fn open_range(&mut self, segment: usize, spec: SegmentSpec, quota: usize, first: usize,
                  out: &mut [u8], finish: bool) -> R<Option<Cached>> {
        // Small segments formerly used a stack decoder. Keep that option when
        // a persistent codec state would exceed the handle's allocation limits.
        let size = std::mem::size_of::<Engine>();
        let window = spec.count.min(WINDOW);
        let small = spec.needed <= WINDOW && spec.count <= WINDOW;
        let transforms = self.meta.predictor != 1 || (self.meta.bits > 8 && self.meta.le != cfg!(target_endian="little"));
        let retain = !small || self.source.mem.fits(size.max(window), size + window + if transforms { 3 * out.len() } else { 0 });
        let mut storage = if retain { Some(Buf::new(1, &self.source.mem)?) } else { None };
        let direct_lzw = spec.codec == 5 && first == 0 && out.len() == spec.needed && finish;
        // A retained prefix pays off for ordinary strips and genuinely late
        // seeks.  Reserving a multi-megabyte image merely to serve an early
        // row defeats the incremental API, so large strips stay streaming
        // until the requested prefix itself is substantial.  Complete reads
        // still use the direct private-output path below regardless.
        let retain_lzw_output = retain
            && (spec.needed <= 1024*1024 || first >= 1024*1024)
            && spec.needed <= self.limits.max_output;
        let direct_output = if direct_lzw { Some(&out[..]) } else { None };
        let (mut stream, mut engine) = Stream::open(&mut self.source, spec, quota,
                                                    retain_lzw_output, direct_output)?;
        stream.range(&mut engine, &mut self.source, first, out, finish)?;
        if !finish {
            if let Some(mut storage) = storage.take() {
                storage.push(engine)?;
                return Ok(Some(Cached { segment, stream, engine: storage, reserved_in_call: true }));
            }
        }
        Ok(None)
    }

}
