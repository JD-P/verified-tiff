//! Bounded TIFF writer for the C compatibility API.
//!
//! Encoded and irregular payloads remain in memory-accounted Rust buffers.
//! Identity uncompressed blocks and bounded scanlines can instead be published
//! directly at prevalidated offsets; completion bitmaps ensure that only
//! successful writes enter the final strile tables. The C shim publishes the
//! remaining scatter plan through the configured seek/write callbacks. Codec
//! encoding is deliberately limited to the lossless formats implemented here;
//! raw strip/tile APIs can carry any caller-encoded codec.
use super::*;

enum Segment {
    Plain(Buf<u8>),
    Encoded(Buf<u8>),
    Raw(Buf<u8>),
    PlainArena,
}

pub struct Writer {
    segments: Buf<Option<Segment>>,
    offsets: Buf<usize>,
    arena: Option<Buf<std::mem::MaybeUninit<u8>>>,
    scanlines: Option<Buf<u8>>,
    direct: Option<Direct>,
    direct_scanline: Option<DirectScanline>,
    plan: Option<Plan>,
}

impl Writer {
    fn direct_written(&self, index: usize) -> bool {
        self.direct
            .as_ref()
            .is_some_and(|direct| direct.written[index] != 0)
    }

    pub fn has_data(&self) -> bool {
        self.segments.iter().any(Option::is_some)
            || self.direct.as_ref().is_some_and(|direct| {
                direct.written.iter().any(|value| *value != 0)
                    || direct
                        .scanlines
                        .as_ref()
                        .is_some_and(|rows| rows.iter().any(|value| *value != 0))
            })
    }
}

struct Prepared {
    encoded: Buf<Option<Buf<u8>>>,
}

struct Plan {
    prepared: Prepared,
    prefix: Buf<u8>,
    offsets: Buf<u64>,
    lengths: Buf<usize>,
    padding: Buf<ZeroPiece>,
    zeroes: Buf<ZeroPiece>,
    zero: Buf<u8>,
    total: usize,
}

#[derive(Clone, Copy)]
struct ZeroPiece {
    offset: u64,
    len: usize,
}

struct Direct {
    base: u64,
    written: Buf<u8>,
    scanlines: Option<Buf<u8>>,
}

const DIRECT_SCANLINE_LIMIT: usize = 65_536;

struct ScanlineResult {
    index: usize,
    direct: Option<(u64, usize)>,
}

#[derive(Clone, Copy)]
struct DirectScanline {
    row_bytes: usize,
    height: usize,
    channels: usize,
    planar: usize,
    block_height: usize,
    per_plane: usize,
}

fn checked_add(a: usize, b: usize, message: &'static str) -> R<usize> {
    a.checked_add(b).ok_or((LIMIT, message))
}

fn align8(n: usize) -> R<usize> {
    checked_add(n, 7, "writer offset overflow").map(|v| v & !7)
}

fn append_number(b: &mut Buf<u8>, v: u64, w: usize, le: bool) -> R<()> {
    let a = if le { v.to_le_bytes() } else { v.to_be_bytes() };
    b.extend(if le { &a[..w] } else { &a[8 - w..] })
}

fn append_kind(b: &mut Buf<u8>, v: u64, kind: u16, le: bool) -> R<()> {
    let w = match kind {
        3 => 2,
        4 | 13 => 4,
        16 | 18 => 8,
        _ => return Err((INVALID, "invalid strile array type")),
    };
    if w < 8 && v >= (1u64 << (w * 8)) {
        return Err((LIMIT, "Classic TIFF strile value overflow"));
    }
    append_number(b, v, w, le)
}

fn read_word(bytes: &[u8], at: usize, width: usize, le: bool) -> u64 {
    let mut value = 0u64;
    if le {
        for i in 0..width {
            value |= (bytes[at + i] as u64) << (8 * i);
        }
    } else {
        for i in 0..width {
            value = (value << 8) | bytes[at + i] as u64;
        }
    }
    value
}

fn write_word(bytes: &mut [u8], at: usize, width: usize, le: bool, value: u64) {
    for i in 0..width {
        let shift = if le { 8 * i } else { 8 * (width - 1 - i) };
        bytes[at + i] = (value >> shift) as u8;
    }
}

fn charge(remaining: &mut usize, units: usize) -> R<()> {
    if units > *remaining {
        return Err((LIMIT, "writer work limit"));
    }
    *remaining -= units;
    Ok(())
}

fn packbits_row(input: &[u8], output: &mut Buf<u8>) -> R<()> {
    let mut at = 0usize;
    while at < input.len() {
        let mut run = 1usize;
        let limit = (input.len() - at).min(128);
        let repeated = u64::from_ne_bytes([input[at]; 8]);
        while run + 8 <= limit {
            let word = u64::from_ne_bytes(input[at + run..at + run + 8].try_into().unwrap());
            if word != repeated {
                break;
            }
            run += 8;
        }
        while run < limit && input[at + run] == input[at] {
            run += 1;
        }
        if run >= 3 {
            output.push((257 - run) as u8)?;
            output.push(input[at])?;
            at += run;
            continue;
        }
        let first = at;
        at += 1;
        while at < input.len() && at - first < 128 {
            let mut next_run = 1usize;
            while at + next_run < input.len() && input[at + next_run] == input[at] && next_run < 3 {
                next_run += 1;
            }
            if next_run >= 3 {
                break;
            }
            at += 1;
        }
        output.push((at - first - 1) as u8)?;
        output.extend(&input[first..at])?;
    }
    Ok(())
}

fn packbits(input: &[u8], row: usize, rows: usize, mem: &Mem) -> R<Buf<u8>> {
    let packets = checked_add(row, 127, "PackBits bound overflow")? / 128;
    let overhead = product(rows, packets)?;
    let cap = checked_add(input.len(), overhead, "PackBits bound overflow")?;
    let mut output = Buf::new(cap, mem)?;
    for line in input.chunks_exact(row) {
        packbits_row(line, &mut output)?;
    }
    Ok(output)
}

fn lzw_code(output: &mut Buf<u8>, accumulator: &mut u32, bits: &mut usize, code: u16) -> R<()> {
    *accumulator = (*accumulator << 9) | code as u32;
    *bits += 9;
    while *bits >= 8 {
        *bits -= 8;
        output.push((*accumulator >> *bits) as u8)?;
        *accumulator &= if *bits == 0 { 0 } else { (1u32 << *bits) - 1 };
    }
    Ok(())
}

/// A deliberately simple TIFF-LZW encoder. Literal runs are cleared before
/// the 9-bit code width changes. It is larger than dictionary compression,
/// but canonical, bounded, and accepted by strict TIFF readers.
fn lzw_literals(input: &[u8], mem: &Mem) -> R<Buf<u8>> {
    let extra_clears = input.len().saturating_sub(1) / 250;
    let codes = checked_add(
        checked_add(input.len(), extra_clears, "LZW bound overflow")?,
        2,
        "LZW bound overflow",
    )?;
    let cap = checked_add(product(codes, 9)?, 7, "LZW bound overflow")? / 8;
    let mut output = Buf::new(cap, mem)?;
    let mut accumulator = 0u32;
    let mut bits = 0usize;
    let mut literals = 0usize;
    lzw_code(&mut output, &mut accumulator, &mut bits, 256)?;
    for byte in input {
        if literals == 250 {
            lzw_code(&mut output, &mut accumulator, &mut bits, 256)?;
            literals = 0;
        }
        lzw_code(&mut output, &mut accumulator, &mut bits, *byte as u16)?;
        literals += 1;
    }
    lzw_code(&mut output, &mut accumulator, &mut bits, 257)?;
    if bits != 0 {
        output.push((accumulator << (8 - bits)) as u8)?;
    }
    Ok(output)
}

fn adler32(input: &[u8]) -> u32 {
    const MOD: u32 = 65_521;
    let mut a = 1u32;
    let mut b = 0u32;
    for chunk in input.chunks(5_552) {
        for byte in chunk {
            a += *byte as u32;
            b += a;
        }
        a %= MOD;
        b %= MOD;
    }
    (b << 16) | a
}

/// Emit a zlib stream containing bounded DEFLATE stored blocks. Compression
/// ratio is secondary to keeping this first encoder small and auditable.
fn deflate_stored(input: &[u8], mem: &Mem) -> R<Buf<u8>> {
    let blocks = input
        .len()
        .max(1)
        .checked_add(65_534)
        .ok_or((LIMIT, "Deflate bound overflow"))?
        / 65_535;
    let cap = checked_add(
        checked_add(input.len(), product(blocks, 5)?, "Deflate bound overflow")?,
        6,
        "Deflate bound overflow",
    )?;
    let mut output = Buf::new(cap, mem)?;
    output.extend(&[0x78, 0x01])?;
    if input.is_empty() {
        output.extend(&[1, 0, 0, 0xff, 0xff])?;
    } else {
        let mut at = 0usize;
        while at < input.len() {
            let len = (input.len() - at).min(65_535);
            output.push(u8::from(at + len == input.len()))?;
            output.extend(&(len as u16).to_le_bytes())?;
            output.extend(&(!(len as u16)).to_le_bytes())?;
            output.extend(&input[at..at + len])?;
            at += len;
        }
    }
    output.extend(&adler32(input).to_be_bytes())?;
    Ok(output)
}

impl Handle {
    fn transform_is_identity(&self) -> bool {
        let bits = self.meta.bits;
        let swapped_word =
            matches!(bits, 16 | 24 | 32 | 64) && self.meta.le != cfg!(target_endian = "little");
        self.meta.predictor == 1 && !swapped_word
    }

    fn plain_is_encoded(&self) -> bool {
        self.meta.compression == 1 && self.meta.fill == 1 && self.transform_is_identity()
    }

    fn write_check_with_work(&mut self, extra_work: usize) -> R<()> {
        if !self.writing {
            return Err((NOTIMPL, "reader is not writable"));
        }
        let mut setup_work = self.work;
        charge(&mut setup_work, extra_work)?;
        if self.writer.is_some() {
            return Ok(());
        }
        let le = self.header.little_endian;
        let sc = |key, default| scalar(&self.data, &self.meta.tags, key, default, le);
        let width = sc(256, 0)?;
        let height = sc(257, 0)?;
        let channels = sc(277, 1)?;
        let planar = sc(284, 1)?;
        if width == 0
            || height == 0
            || width > u32::MAX as u64
            || height > u32::MAX as u64
            || channels == 0
            || channels > 64
            || !matches!(planar, 1 | 2)
        {
            return Err((INVALID, "invalid writer image geometry"));
        }
        let tiled = find(&self.meta.tags, 322).is_some();
        let block_width = if tiled { sc(322, 0)? } else { width };
        let block_height = if tiled {
            sc(323, 0)?
        } else {
            sc(278, height)?.min(height)
        };
        if block_width == 0
            || block_height == 0
            || block_width > u32::MAX as u64
            || block_height > u32::MAX as u64
        {
            return Err((INVALID, "invalid writer block geometry"));
        }
        let count = product(
            product(
                ((width - 1) / block_width + 1) as usize,
                ((height - 1) / block_height + 1) as usize,
            )?,
            if planar == 2 { channels as usize } else { 1 },
        )?;
        if count > self.limits.max_segments {
            return Err((LIMIT, "writer segment count"));
        }
        let kind = if self.header.big { 16 } else { 4 };
        let bytes = product(count, container::field_size(kind))?;
        if bytes > self.limits.max_output {
            return Err((LIMIT, "writer strile table byte limit"));
        }
        let keys = if tiled { [324, 325] } else { [273, 279] };
        let missing = keys
            .iter()
            .filter(|key| find(&self.meta.tags, **key).is_none())
            .count();
        let extra = product(
            missing,
            checked_add(bytes, 1, "writer metadata size overflow")?,
        )?;
        let data_capacity = checked_add(self.data.len(), extra, "writer metadata size overflow")?;
        let tag_capacity = checked_add(self.meta.tags.len(), missing, "writer tag count overflow")?;
        if tag_capacity > self.limits.max_tags {
            return Err((LIMIT, "directory tag limit"));
        }
        let setup_units = checked_add(
            data_capacity,
            product(tag_capacity, std::mem::size_of::<Tag>())?,
            "writer setup work overflow",
        )?;
        charge(&mut setup_work, setup_units)?;
        let mut data = Buf::new(data_capacity, &self.source.mem)?;
        data.extend(&self.data)?;
        let mut tags = Buf::new(tag_capacity, &self.source.mem)?;
        tags.extend(&self.meta.tags)?;
        for key in keys {
            if find(&tags, key).is_none() {
                let at = data.len();
                for _ in 0..bytes {
                    data.push(0)?;
                }
                data.push(0)?;
                tags.push(Tag {
                    key,
                    kind,
                    count,
                    at,
                    remote: None,
                })?;
            }
        }
        tags.sort_by_key(|tag| tag.key);
        normalize_inks(&mut data, &mut tags, le, &self.limits)?;
        let (data, meta) = assemble(data, tags, 0, 0, le, &self.limits, false, &self.source.mem)?;
        let mut segments = Buf::new(meta.offsets.len(), &self.source.mem)?;
        for _ in 0..meta.offsets.len() {
            segments.push(None)?;
        }
        let converted = Buf::new(0, &self.source.mem)?;
        self.data = data;
        self.meta = meta;
        self.converted = converted;
        let mut offsets = Buf::new(self.meta.offsets.len() + 1, &self.source.mem)?;
        offsets.push(0)?;
        let mut total = 0usize;
        for index in 0..self.meta.offsets.len() {
            total = checked_add(total, self.plain_extent(index)?.2, "writer arena overflow")?;
            offsets.push(total)?;
        }
        self.writer = Some(Writer {
            segments,
            offsets,
            arena: None,
            scanlines: None,
            direct: None,
            direct_scanline: None,
            plan: None,
        });
        Ok(())
    }

    pub fn write_check(&mut self) -> R<()> {
        self.write_check_with_work(0)
    }

    fn plain_extent(&self, index: usize) -> R<(usize, usize, usize)> {
        if index >= self.meta.offsets.len() {
            return Err((INVALID, "writer segment index out of range"));
        }
        let rows = self.meta.segment_rows(index)?;
        let (row, groups) = self.native_layout(self.meta.bw, rows)?;
        Ok((row, groups, product(row, groups)?))
    }

    fn segment_scanline_range(&self, index: usize) -> R<(usize, usize, usize)> {
        if self.meta.tiled {
            return Err((INVALID, "scanline range requested for tiled image"));
        }
        let (row, rows, _) = self.plain_extent(index)?;
        let per_plane = (self.meta.height - 1) / self.meta.bh + 1;
        let strip = index % per_plane;
        let plane = if self.meta.planar == 2 {
            index / per_plane
        } else {
            0
        };
        let first = checked_add(
            product(plane, self.meta.height)?,
            product(strip, self.meta.bh)?,
            "writer scanline index overflow",
        )?;
        Ok((row, first, rows))
    }

    fn direct_segment(&self, index: usize) -> R<bool> {
        let Some(direct) = self.writer.as_ref().unwrap().direct.as_ref() else {
            return Ok(false);
        };
        if direct.written[index] != 0 {
            return Ok(true);
        }
        let Some(scanlines) = direct.scanlines.as_ref() else {
            return Ok(false);
        };
        let (_, first, rows) = self.segment_scanline_range(index)?;
        Ok(scanlines[first..first + rows]
            .iter()
            .any(|value| *value != 0))
    }

    fn encoded_configuration(&self) -> R<()> {
        if !matches!(self.meta.fill, 1 | 2) {
            return Err((NOTIMPL, "writer fill order is not implemented"));
        }
        if !(1..=8).contains(&self.meta.bits) && !(self.meta.bits <= 64 && self.meta.bits % 8 == 0)
        {
            return Err((NOTIMPL, "writer sample width is not implemented"));
        }
        match self.meta.compression {
            1 | 32773 if self.meta.predictor == 1 => Ok(()),
            5 | 8 | 32946 if self.meta.predictor == 1 => Ok(()),
            5 | 8 | 32946
                if self.meta.predictor == 2 && matches!(self.meta.bits, 8 | 16 | 32 | 64) =>
            {
                Ok(())
            }
            1 | 32773 => Err((NOTIMPL, "writer prediction requires LZW or Deflate")),
            5 | 8 | 32946 => Err((NOTIMPL, "writer predictor is not implemented")),
            _ => Err((
                NOTIMPL,
                "encoded writer codec is not implemented; use the raw API",
            )),
        }
    }

    fn metadata_end(&self) -> R<usize> {
        let big = self.header.big;
        let header = if big { 16usize } else { 8usize };
        let count_width = if big { 8usize } else { 2usize };
        let entry_width = if big { 20usize } else { 12usize };
        let slot = if big { 8usize } else { 4usize };
        let mut cursor = checked_add(
            checked_add(header, count_width, "writer directory overflow")?,
            checked_add(
                product(self.meta.tags.len(), entry_width)?,
                slot,
                "writer directory overflow",
            )?,
            "writer directory overflow",
        )?;
        for tag in self.meta.tags.iter() {
            let bytes = product(tag.count, container::field_size(tag.kind))?;
            if bytes > slot {
                cursor = checked_add(align8(cursor)?, bytes, "writer metadata size overflow")?;
            }
        }
        Ok(cursor)
    }

    fn ensure_direct_layout(&mut self) -> R<()> {
        if self
            .writer
            .as_ref()
            .is_some_and(|writer| writer.direct.is_some())
        {
            return Ok(());
        }
        let count = self.meta.offsets.len();
        let metadata_end = self.metadata_end()?;
        let logical_total = *self.writer.as_ref().unwrap().offsets.last().unwrap();
        let cursor = checked_add(metadata_end, logical_total, "writer file size overflow")?;
        if (!self.header.big && cursor > u32::MAX as usize) || cursor > self.limits.max_output {
            return Err((LIMIT, "writer output byte limit"));
        }
        let written = Buf::zeros(count, self.limits.max_output, &self.source.mem)?;
        self.writer.as_mut().unwrap().direct = Some(Direct {
            base: metadata_end as u64,
            written,
            scanlines: None,
        });
        Ok(())
    }

    fn direct_extent(&self, index: usize) -> R<(u64, usize)> {
        let writer = self.writer.as_ref().ok_or((5, "missing writer"))?;
        let direct = writer.direct.as_ref().ok_or((5, "missing direct layout"))?;
        let start = *writer
            .offsets
            .get(index)
            .ok_or((INVALID, "writer direct index out of range"))?;
        let end = *writer
            .offsets
            .get(index + 1)
            .ok_or((INVALID, "writer direct index out of range"))?;
        let length = end
            .checked_sub(start)
            .ok_or((5, "writer logical offsets are not monotonic"))?;
        let offset = direct
            .base
            .checked_add(start as u64)
            .ok_or((LIMIT, "writer direct offset overflow"))?;
        Ok((offset, length))
    }

    pub fn write_direct(&mut self, index: usize, raw: bool, len: usize) -> R<Option<u64>> {
        self.write_check_with_work(len)?;
        if !self.plain_is_encoded() {
            return Ok(None);
        }
        if !raw {
            self.encoded_configuration()?;
        }
        let expected = self.plain_extent(index)?.2;
        if len != expected {
            if raw {
                return Ok(None);
            }
            return Err((INVALID, "encoded-write input does not match segment extent"));
        }
        self.ensure_direct_layout()?;
        self.writer.as_mut().unwrap().plan = None;
        self.rendered = None;
        Ok(Some(self.direct_extent(index)?.0))
    }

    pub fn write_segment(&mut self, index: usize, raw: bool, input: &[u8]) -> R<()> {
        self.write_check_with_work(input.len())?;
        if !raw {
            self.encoded_configuration()?;
        }
        if input.len() > self.limits.max_output {
            return Err((LIMIT, "writer segment byte limit"));
        }
        let expected = self.plain_extent(index)?.2;
        if !raw && input.len() != expected {
            return Err((INVALID, "encoded-write input does not match segment extent"));
        }
        let encoded = if raw {
            None
        } else {
            let (row, rows, _) = self.plain_extent(index)?;
            let mut remaining = self.work;
            charge(&mut remaining, input.len())?;
            Some(self.encode(input, row, rows, &mut remaining)?)
        };
        let direct_rows = if self.meta.tiled {
            None
        } else {
            let (_, first, rows) = self.segment_scanline_range(index)?;
            Some((first, rows))
        };
        let writer = self.writer.as_mut().unwrap();
        if let Some(direct) = writer.direct.as_mut() {
            direct.written[index] = 0;
            if let (Some(scanlines), Some((first, rows))) = (direct.scanlines.as_mut(), direct_rows)
            {
                scanlines[first..first + rows].fill(0);
            }
        }
        if let Some(bytes) = encoded {
            writer.segments[index] = Some(Segment::Encoded(bytes));
        } else {
            let mut bytes = Buf::new(input.len(), &self.source.mem)?;
            bytes.extend(input)?;
            writer.segments[index] = Some(Segment::Raw(bytes));
        }
        writer.plan = None;
        self.rendered = None;
        Ok(())
    }

    fn cached_direct_scanline(
        &mut self,
        row_index: usize,
        sample: usize,
        len: usize,
    ) -> R<Option<ScanlineResult>> {
        let Some(layout) = self.writer.as_ref().unwrap().direct_scanline else {
            return Ok(None);
        };
        if row_index >= layout.height
            || (layout.planar == 2 && sample >= layout.channels)
            || (layout.planar == 1 && sample != 0)
            || len != layout.row_bytes
        {
            return Err((INVALID, "invalid writer scanline row/plane/size"));
        }
        let index = row_index / layout.block_height
            + if layout.planar == 2 {
                sample * layout.per_plane
            } else {
                0
            };
        let writer = self.writer.as_ref().unwrap();
        if writer.segments[index].is_some() {
            return Ok(None);
        }
        if writer.direct_written(index) {
            return Err((INVALID, "cannot mix direct segment and scanline writes"));
        }
        let within = product(row_index % layout.block_height, layout.row_bytes)?;
        let row_slot = checked_add(
            product(if layout.planar == 2 { sample } else { 0 }, layout.height)?,
            row_index,
            "writer scanline index overflow",
        )?;
        let offset = self
            .direct_extent(index)?
            .0
            .checked_add(within as u64)
            .ok_or((LIMIT, "writer scanline offset overflow"))?;
        self.writer.as_mut().unwrap().plan = None;
        self.rendered = None;
        Ok(Some(ScanlineResult {
            index,
            direct: Some((offset, row_slot)),
        }))
    }

    fn write_scanline(
        &mut self,
        row_index: usize,
        sample: usize,
        input: &[u8],
    ) -> R<ScanlineResult> {
        self.write_check_with_work(input.len())?;
        if let Some(result) = self.cached_direct_scanline(row_index, sample, input.len())? {
            return Ok(result);
        }
        self.encoded_configuration()?;
        let tiled = self.meta.tiled;
        let height = self.meta.height;
        let planar = self.meta.planar;
        let channels = self.meta.ch;
        let block_height = self.meta.bh;
        let width = self.meta.width;
        if tiled
            || row_index >= height
            || (planar == 2 && sample >= channels)
            || (planar == 1 && sample != 0)
        {
            return Err((INVALID, "invalid writer scanline row/plane"));
        }
        if self.ycbcr_raw() {
            return Err((
                NOTIMPL,
                "subsampled YCbCr scanline writing is not implemented",
            ));
        }
        let row_bytes = self.native_layout(width, 1)?.0;
        if input.len() != row_bytes {
            return Err((INVALID, "writer scanline byte count"));
        }
        let per_plane = (height - 1) / block_height + 1;
        let index = row_index / block_height + if planar == 2 { sample * per_plane } else { 0 };
        let (_, _, expected) = self.plain_extent(index)?;
        let within = product(row_index % block_height, row_bytes)?;
        let plain_is_encoded = self.plain_is_encoded();
        let scanline_count = product(height, if planar == 2 { channels } else { 1 })?;
        if plain_is_encoded
            && scanline_count <= DIRECT_SCANLINE_LIMIT
            && self.writer.as_ref().unwrap().segments[index].is_none()
        {
            if self.writer.as_ref().unwrap().direct_written(index) {
                return Err((INVALID, "cannot mix direct segment and scanline writes"));
            }
            self.ensure_direct_layout()?;
            if self
                .writer
                .as_ref()
                .unwrap()
                .direct
                .as_ref()
                .unwrap()
                .scanlines
                .is_none()
            {
                let rows = Buf::zeros(scanline_count, self.limits.max_output, &self.source.mem);
                if let Ok(rows) = rows {
                    self.writer
                        .as_mut()
                        .unwrap()
                        .direct
                        .as_mut()
                        .unwrap()
                        .scanlines = Some(rows);
                }
            }
            if self
                .writer
                .as_ref()
                .unwrap()
                .direct
                .as_ref()
                .unwrap()
                .scanlines
                .is_some()
            {
                let row_slot = checked_add(
                    product(if planar == 2 { sample } else { 0 }, height)?,
                    row_index,
                    "writer scanline index overflow",
                )?;
                let offset = self
                    .direct_extent(index)?
                    .0
                    .checked_add(within as u64)
                    .ok_or((LIMIT, "writer scanline offset overflow"))?;
                self.writer.as_mut().unwrap().plan = None;
                self.writer.as_mut().unwrap().direct_scanline = Some(DirectScanline {
                    row_bytes,
                    height,
                    channels,
                    planar,
                    block_height,
                    per_plane,
                });
                self.rendered = None;
                return Ok(ScanlineResult {
                    index,
                    direct: Some((offset, row_slot)),
                });
            }
        }
        let writer = self.writer.as_mut().unwrap();
        if writer.arena.is_none() && plain_is_encoded {
            let total = *writer.offsets.last().unwrap();
            let planes = if planar == 2 { channels } else { 1 };
            let scanline_count = product(height, planes)?;
            let cumulative = checked_add(total, scanline_count, "writer scanline arena overflow")?;
            if total <= self.limits.max_output
                && scanline_count <= self.limits.max_output
                && self.source.mem.fits(total.max(scanline_count), cumulative)
            {
                let arena = Buf::filled(total, std::mem::MaybeUninit::uninit(), &self.source.mem);
                let scanlines =
                    Buf::zeros(scanline_count, self.limits.max_output, &self.source.mem);
                if let (Ok(arena), Ok(scanlines)) = (arena, scanlines) {
                    writer.arena = Some(arena);
                    writer.scanlines = Some(scanlines);
                }
            }
        }
        let writer = self.writer.as_mut().unwrap();
        if writer.direct_written(index) {
            return Err((INVALID, "cannot mix direct segment and scanline writes"));
        }
        let start = writer.offsets[index];
        let slot = &mut writer.segments[index];
        if slot.is_none() {
            *slot = Some(if writer.arena.is_some() {
                Segment::PlainArena
            } else {
                Segment::Plain(Buf::zeros(
                    expected,
                    self.limits.max_output,
                    &self.source.mem,
                )?)
            });
        }
        match slot.as_mut().unwrap() {
            Segment::Plain(bytes) => bytes[within..within + row_bytes].copy_from_slice(input),
            Segment::PlainArena => {
                let destination =
                    &mut writer.arena.as_mut().unwrap()[start + within..start + within + row_bytes];
                // The caller's source and private arena cannot overlap under
                // the C API's exclusive-handle contract. Both ranges are bounded.
                unsafe {
                    std::ptr::copy_nonoverlapping(
                        input.as_ptr(),
                        destination.as_mut_ptr().cast::<u8>(),
                        row_bytes,
                    );
                }
                let row_slot = row_index
                    + if planar == 2 {
                        product(sample, height)?
                    } else {
                        0
                    };
                writer.scanlines.as_mut().unwrap()[row_slot] = 1;
            }
            Segment::Encoded(_) | Segment::Raw(_) => {
                return Err((INVALID, "cannot mix raw segment and scanline writes"))
            }
        }
        writer.plan = None;
        self.rendered = None;
        Ok(ScanlineResult {
            index,
            direct: None,
        })
    }

    fn complete_scanline_arena(&mut self, remaining: &mut usize) -> R<()> {
        if !self
            .writer
            .as_ref()
            .is_some_and(|writer| writer.arena.is_some())
        {
            return Ok(());
        }
        let per_plane = (self.meta.height - 1) / self.meta.bh + 1;
        for index in 0..self.meta.offsets.len() {
            if !matches!(
                self.writer.as_ref().unwrap().segments[index],
                Some(Segment::PlainArena)
            ) {
                continue;
            }
            let (row, rows, expected) = self.plain_extent(index)?;
            if expected != product(row, rows)? {
                return Err((5, "writer scanline arena layout mismatch"));
            }
            let strip = index % per_plane;
            let plane = if self.meta.planar == 2 {
                index / per_plane
            } else {
                0
            };
            let first_row = product(strip, self.meta.bh)?;
            let start = self.writer.as_ref().unwrap().offsets[index];
            for local in 0..rows {
                let image_row = checked_add(first_row, local, "writer row overflow")?;
                let row_slot = checked_add(
                    product(plane, self.meta.height)?,
                    image_row,
                    "writer row overflow",
                )?;
                if self.writer.as_ref().unwrap().scanlines.as_ref().unwrap()[row_slot] != 0 {
                    continue;
                }
                charge(remaining, row)?;
                let at = checked_add(start, product(local, row)?, "writer row offset overflow")?;
                let writer = self.writer.as_mut().unwrap();
                // This row lies in the allocated MaybeUninit arena. Initializing
                // it preserves the documented zero-fill rule for omitted rows.
                unsafe {
                    std::ptr::write_bytes(
                        writer
                            .arena
                            .as_mut()
                            .unwrap()
                            .as_mut_ptr()
                            .cast::<u8>()
                            .add(at),
                        0,
                        row,
                    );
                }
                writer.scanlines.as_mut().unwrap()[row_slot] = 1;
            }
        }
        Ok(())
    }

    fn transformed(&self, input: &[u8], row: usize, rows: usize) -> R<Buf<u8>> {
        if product(row, rows)? != input.len() {
            return Err((INVALID, "writer segment layout mismatch"));
        }
        let mut output = Buf::new(input.len(), &self.source.mem)?;
        output.extend(input)?;
        let bits = self.meta.bits;
        if bits % 8 == 0 {
            let width = bits / 8;
            if width == 0 || width > 8 || input.len() % width != 0 {
                return Err((NOTIMPL, "writer sample width not implemented"));
            }
            // Match libtiff's public write convention: it byte-swaps the
            // explicitly supported 16/24/32/64-bit word widths. Other
            // byte-aligned sample widths are transported as byte strings.
            if matches!(bits, 16 | 24 | 32 | 64) && self.meta.le != cfg!(target_endian = "little") {
                for word in output.chunks_exact_mut(width) {
                    word.reverse();
                }
            }
        } else if self.meta.le != cfg!(target_endian = "little") && bits > 8 {
            return Err((NOTIMPL, "packed multi-byte writer samples not implemented"));
        }
        match self.meta.predictor {
            1 => {}
            2 => {
                if !matches!(self.meta.compression, 5 | 8 | 32946)
                    || !matches!(bits, 8 | 16 | 32 | 64)
                {
                    return Err((
                        NOTIMPL,
                        "horizontal writer prediction not implemented for this layout",
                    ));
                }
                let width = bits / 8;
                let stride = if self.meta.planar == 2 {
                    1
                } else {
                    self.meta.ch
                };
                if bits == 8 {
                    for line in output.chunks_exact_mut(row) {
                        for i in (stride..line.len()).rev() {
                            line[i] = line[i].wrapping_sub(line[i - stride]);
                        }
                    }
                    return Ok(output);
                }
                let mask = if bits == 64 {
                    u64::MAX
                } else {
                    (1u64 << bits) - 1
                };
                for line in output.chunks_exact_mut(row) {
                    let values = line.len() / width;
                    for i in (stride..values).rev() {
                        let at = i * width;
                        let previous = (i - stride) * width;
                        let value = read_word(line, at, width, self.meta.le)
                            .wrapping_sub(read_word(line, previous, width, self.meta.le))
                            & mask;
                        write_word(line, at, width, self.meta.le, value);
                    }
                }
            }
            3 => {
                return Err((
                    NOTIMPL,
                    "floating-point writer prediction is not implemented",
                ))
            }
            _ => return Err((NOTIMPL, "writer predictor is not implemented")),
        }
        Ok(output)
    }

    fn encode(&self, input: &[u8], row: usize, rows: usize, remaining: &mut usize) -> R<Buf<u8>> {
        self.encoded_configuration()?;
        if product(row, rows)? != input.len() {
            return Err((INVALID, "writer segment layout mismatch"));
        }
        charge(
            remaining,
            checked_add(product(input.len(), 8)?, 1_024, "writer work overflow")?,
        )?;
        let transformed = if self.transform_is_identity() {
            None
        } else {
            Some(self.transformed(input, row, rows)?)
        };
        let source = transformed.as_deref().unwrap_or(input);
        let mut encoded = match self.meta.compression {
            1 => match transformed {
                Some(bytes) => bytes,
                None => {
                    let mut bytes = Buf::new(input.len(), &self.source.mem)?;
                    bytes.extend(input)?;
                    bytes
                }
            },
            32773 => packbits(source, row, rows, &self.source.mem)?,
            5 => lzw_literals(source, &self.source.mem)?,
            8 | 32946 => deflate_stored(source, &self.source.mem)?,
            _ => {
                return Err((
                    NOTIMPL,
                    "encoded writer codec is not implemented; use the raw API",
                ))
            }
        };
        if self.meta.fill == 2 {
            for byte in encoded.iter_mut() {
                *byte = byte.reverse_bits();
            }
        }
        Ok(encoded)
    }

    fn prepare(&self, remaining: &mut usize) -> R<Prepared> {
        let count = self.meta.offsets.len();
        let mut encoded = Buf::new(count, &self.source.mem)?;
        let writer = self.writer.as_ref().unwrap();
        for index in 0..count {
            let start = writer.offsets[index];
            let end = writer.offsets[index + 1];
            if self.direct_segment(index)? {
                charge(remaining, self.direct_extent(index)?.1)?;
                encoded.push(None)?;
                continue;
            }
            let value = match writer.segments[index].as_ref() {
                Some(Segment::Plain(_) | Segment::PlainArena) => {
                    let bytes = match writer.segments[index].as_ref().unwrap() {
                        Segment::Plain(bytes) => &bytes[..],
                        Segment::PlainArena => unsafe {
                            std::slice::from_raw_parts(
                                writer
                                    .arena
                                    .as_ref()
                                    .unwrap()
                                    .as_ptr()
                                    .cast::<u8>()
                                    .add(start),
                                end - start,
                            )
                        },
                        _ => unreachable!(),
                    };
                    if self.plain_is_encoded() {
                        charge(
                            remaining,
                            checked_add(product(bytes.len(), 8)?, 1_024, "writer work overflow")?,
                        )?;
                        None
                    } else {
                        let (row, rows, _) = self.plain_extent(index)?;
                        Some(self.encode(bytes, row, rows, remaining)?)
                    }
                }
                Some(Segment::Raw(bytes)) => {
                    charge(remaining, bytes.len())?;
                    None
                }
                Some(Segment::Encoded(bytes)) => {
                    charge(remaining, bytes.len())?;
                    None
                }
                None => None,
            };
            encoded.push(value)?;
        }
        Ok(Prepared { encoded })
    }

    fn prepared_segment<'a>(&'a self, prepared: &'a Prepared, index: usize) -> R<&'a [u8]> {
        if let Some(bytes) = prepared.encoded[index].as_ref() {
            return Ok(bytes);
        }
        let writer = self.writer.as_ref().unwrap();
        if self.direct_segment(index)? {
            return Ok(&[]);
        }
        let start = writer.offsets[index];
        let end = writer.offsets[index + 1];
        match writer.segments[index].as_ref() {
            Some(Segment::Raw(bytes)) => Ok(bytes),
            Some(Segment::Encoded(bytes)) => Ok(bytes),
            Some(Segment::Plain(bytes)) if self.plain_is_encoded() => Ok(bytes),
            Some(Segment::PlainArena) if self.plain_is_encoded() => {
                // directory_plan initializes every row of each touched arena
                // segment before prepared_segment can expose it as bytes.
                Ok(unsafe {
                    std::slice::from_raw_parts(
                        writer
                            .arena
                            .as_ref()
                            .unwrap()
                            .as_ptr()
                            .cast::<u8>()
                            .add(start),
                        end - start,
                    )
                })
            }
            Some(Segment::Plain(_) | Segment::PlainArena) => {
                Err((5, "missing prepared writer segment"))
            }
            None => Ok(&[]),
        }
    }

    fn append_tag_payload(
        &self,
        output: &mut Buf<u8>,
        tag: Tag,
        offsets: &[u64],
        lengths: &[usize],
    ) -> R<()> {
        let offset_tag = if self.meta.tiled { 324 } else { 273 };
        let count_tag = if self.meta.tiled { 325 } else { 279 };
        if tag.key == offset_tag || tag.key == count_tag {
            if tag.count != offsets.len() || tag.count != lengths.len() {
                return Err((INVALID, "writer strile array count mismatch"));
            }
            for i in 0..tag.count {
                let value = if tag.key == offset_tag {
                    offsets[i]
                } else {
                    lengths[i] as u64
                };
                append_kind(output, value, tag.kind, self.meta.le)?;
            }
            return Ok(());
        }
        if tag.remote.is_some() {
            return Err((INVALID, "writer metadata unexpectedly file-backed"));
        }
        let bytes = product(tag.count, container::field_size(tag.kind))?;
        let end = tag
            .at
            .checked_add(bytes)
            .ok_or((LIMIT, "writer metadata range overflow"))?;
        if end > self.data.len() {
            return Err((INVALID, "writer metadata range"));
        }
        output.extend(&self.data[tag.at..end])
    }

    fn missing_direct_scanline_pieces(&self, remaining: &mut usize) -> R<(Buf<ZeroPiece>, usize)> {
        const CHUNK: usize = 65_536;
        let writer = self.writer.as_ref().unwrap();
        let Some(direct) = writer.direct.as_ref() else {
            return Ok((Buf::new(0, &self.source.mem)?, 0));
        };
        let Some(scanlines) = direct.scanlines.as_ref() else {
            return Ok((Buf::new(0, &self.source.mem)?, 0));
        };
        charge(remaining, product(scanlines.len(), 2)?)?;
        let mut count = 0usize;
        let mut maximum = 0usize;
        for index in 0..self.meta.offsets.len() {
            if direct.written[index] != 0 {
                continue;
            }
            let (row, first, rows) = self.segment_scanline_range(index)?;
            let present = &scanlines[first..first + rows];
            if !present.iter().any(|value| *value != 0) {
                continue;
            }
            let mut local = 0usize;
            while local < rows {
                if present[local] != 0 {
                    local += 1;
                    continue;
                }
                let begin = local;
                while local < rows && present[local] == 0 {
                    local += 1;
                }
                let bytes = product(local - begin, row)?;
                count = checked_add(
                    count,
                    checked_add(bytes, CHUNK - 1, "writer zero-piece overflow")? / CHUNK,
                    "writer zero-piece overflow",
                )?;
                maximum = maximum.max(bytes.min(CHUNK));
            }
        }
        charge(remaining, product(count, std::mem::size_of::<ZeroPiece>())?)?;
        let mut zeroes = Buf::new(count, &self.source.mem)?;
        for index in 0..self.meta.offsets.len() {
            if direct.written[index] != 0 {
                continue;
            }
            let (row, first, rows) = self.segment_scanline_range(index)?;
            let present = &scanlines[first..first + rows];
            if !present.iter().any(|value| *value != 0) {
                continue;
            }
            let mut local = 0usize;
            while local < rows {
                if present[local] != 0 {
                    local += 1;
                    continue;
                }
                let begin = local;
                while local < rows && present[local] == 0 {
                    local += 1;
                }
                let mut bytes = product(local - begin, row)?;
                let mut offset = self
                    .direct_extent(index)?
                    .0
                    .checked_add(product(begin, row)? as u64)
                    .ok_or((LIMIT, "writer zero-piece offset overflow"))?;
                while bytes != 0 {
                    let len = bytes.min(CHUNK);
                    zeroes.push(ZeroPiece { offset, len })?;
                    offset = offset
                        .checked_add(len as u64)
                        .ok_or((LIMIT, "writer zero-piece offset overflow"))?;
                    bytes -= len;
                }
            }
        }
        if zeroes.len() != count {
            return Err((5, "writer zero-piece count mismatch"));
        }
        Ok((zeroes, maximum))
    }

    fn padding_pieces(
        &self,
        offsets: &[u64],
        lengths: &[usize],
        start: usize,
        total: usize,
        remaining: &mut usize,
    ) -> R<(Buf<ZeroPiece>, usize)> {
        const CHUNK: usize = 65_536;
        if offsets.len() != lengths.len() || start > total {
            return Err((5, "writer padding layout mismatch"));
        }
        charge(remaining, offsets.len())?;
        let mut contiguous = true;
        let mut contiguous_end = start;
        for index in 0..offsets.len() {
            if lengths[index] == 0 {
                continue;
            }
            let offset = usize::try_from(offsets[index])
                .map_err(|_| (LIMIT, "writer padding offset overflow"))?;
            let end = checked_add(offset, lengths[index], "writer padding range overflow")?;
            if offset < start || end > total {
                return Err((5, "writer padding range outside output"));
            }
            if offset != contiguous_end {
                contiguous = false;
            }
            contiguous_end = end;
        }
        if contiguous && contiguous_end == total {
            return Ok((Buf::new(0, &self.source.mem)?, 0));
        }
        let sort_passes = (usize::BITS - offsets.len().leading_zeros()) as usize;
        charge(
            remaining,
            product(
                offsets.len(),
                checked_add(sort_passes, 2, "writer padding work overflow")?,
            )?,
        )?;
        let mut ranges = Buf::new(offsets.len(), &self.source.mem)?;
        for index in 0..offsets.len() {
            if lengths[index] == 0 {
                continue;
            }
            let offset = usize::try_from(offsets[index])
                .map_err(|_| (LIMIT, "writer padding offset overflow"))?;
            let end = checked_add(offset, lengths[index], "writer padding range overflow")?;
            if offset < start || end > total {
                return Err((5, "writer padding range outside output"));
            }
            ranges.push((offset, end))?;
        }
        ranges.sort_unstable_by_key(|range| range.0);
        let mut cursor = start;
        let mut count = 0usize;
        let mut maximum = 0usize;
        for &(offset, end) in ranges.iter() {
            if offset < cursor {
                return Err((5, "overlapping writer payload ranges"));
            }
            if offset != cursor {
                maximum = maximum.max((offset - cursor).min(CHUNK));
                count = checked_add(
                    count,
                    checked_add(offset - cursor, CHUNK - 1, "writer padding overflow")? / CHUNK,
                    "writer padding overflow",
                )?;
            }
            cursor = end;
        }
        if cursor < total {
            maximum = maximum.max((total - cursor).min(CHUNK));
            count = checked_add(
                count,
                checked_add(total - cursor, CHUNK - 1, "writer padding overflow")? / CHUNK,
                "writer padding overflow",
            )?;
        }
        charge(remaining, product(count, std::mem::size_of::<ZeroPiece>())?)?;
        let mut pieces = Buf::new(count, &self.source.mem)?;
        let mut cursor = start;
        for &(offset, end) in ranges.iter() {
            while cursor < offset {
                let len = (offset - cursor).min(CHUNK);
                pieces.push(ZeroPiece {
                    offset: cursor as u64,
                    len,
                })?;
                cursor += len;
            }
            cursor = end;
        }
        while cursor < total {
            let len = (total - cursor).min(CHUNK);
            pieces.push(ZeroPiece {
                offset: cursor as u64,
                len,
            })?;
            cursor += len;
        }
        if pieces.len() != count {
            return Err((5, "writer padding piece count mismatch"));
        }
        Ok((pieces, maximum))
    }

    fn make_plan(&self, prepared: Prepared, remaining: &mut usize) -> R<Plan> {
        let big = self.header.big;
        let le = self.header.little_endian;
        let header = if big { 16usize } else { 8usize };
        let count_width = if big { 8usize } else { 2usize };
        let entry_width = if big { 20usize } else { 12usize };
        let slot = if big { 8usize } else { 4usize };
        let table = checked_add(
            checked_add(header, count_width, "writer directory overflow")?,
            checked_add(
                product(self.meta.tags.len(), entry_width)?,
                slot,
                "writer directory overflow",
            )?,
            "writer directory overflow",
        )?;
        let mut metadata_end = table;
        for tag in self.meta.tags.iter() {
            let bytes = product(tag.count, container::field_size(tag.kind))?;
            if bytes > slot {
                metadata_end = checked_add(
                    align8(metadata_end)?,
                    bytes,
                    "writer metadata size overflow",
                )?;
            }
        }
        let writer = self.writer.as_ref().unwrap();
        let mut cursor = metadata_end;
        if writer.direct.is_some() {
            for index in 0..self.meta.offsets.len() {
                if self.direct_segment(index)? {
                    let (offset, length) = self.direct_extent(index)?;
                    let offset = usize::try_from(offset)
                        .map_err(|_| (LIMIT, "writer direct offset overflow"))?;
                    cursor = cursor.max(checked_add(offset, length, "writer file size overflow")?);
                }
            }
        }
        let mut offsets = Buf::new(self.meta.offsets.len(), &self.source.mem)?;
        let mut lengths = Buf::new(self.meta.offsets.len(), &self.source.mem)?;
        for index in 0..self.meta.offsets.len() {
            if self.direct_segment(index)? {
                let (offset, length) = self.direct_extent(index)?;
                offsets.push(offset)?;
                lengths.push(length)?;
                continue;
            }
            let bytes = self.prepared_segment(&prepared, index)?;
            lengths.push(bytes.len())?;
            if bytes.is_empty() {
                offsets.push(0)?;
            } else {
                offsets.push(cursor as u64)?;
                cursor = checked_add(cursor, bytes.len(), "writer file size overflow")?;
            }
        }
        if !big && cursor > u32::MAX as usize {
            return Err((LIMIT, "Classic TIFF file exceeds 32-bit offsets"));
        }
        if cursor > self.limits.max_output {
            return Err((LIMIT, "writer output byte limit"));
        }
        charge(remaining, cursor)?;
        let (zeroes, missing_maximum) = self.missing_direct_scanline_pieces(remaining)?;
        let (padding, padding_maximum) =
            self.padding_pieces(&offsets, &lengths, metadata_end, cursor, remaining)?;
        let zero = Buf::zeros(
            missing_maximum.max(padding_maximum),
            self.limits.max_output,
            &self.source.mem,
        )?;
        let mut prefix = Buf::new(metadata_end, &self.source.mem)?;
        prefix.extend(if le { b"II" } else { b"MM" })?;
        append_number(&mut prefix, if big { 43 } else { 42 }, 2, le)?;
        if big {
            append_number(&mut prefix, 8, 2, le)?;
            append_number(&mut prefix, 0, 2, le)?;
        }
        append_number(&mut prefix, header as u64, slot, le)?;
        append_number(&mut prefix, self.meta.tags.len() as u64, count_width, le)?;
        let mut payload_cursor = table;
        for tag in self.meta.tags.iter() {
            let bytes = product(tag.count, container::field_size(tag.kind))?;
            append_number(&mut prefix, tag.key as u64, 2, le)?;
            append_number(&mut prefix, tag.kind as u64, 2, le)?;
            append_number(&mut prefix, tag.count as u64, slot, le)?;
            if bytes <= slot {
                let before = prefix.len();
                self.append_tag_payload(&mut prefix, *tag, &offsets, &lengths)?;
                while prefix.len() - before < slot {
                    prefix.push(0)?;
                }
            } else {
                payload_cursor = align8(payload_cursor)?;
                append_number(&mut prefix, payload_cursor as u64, slot, le)?;
                payload_cursor =
                    checked_add(payload_cursor, bytes, "writer metadata size overflow")?;
            }
        }
        append_number(&mut prefix, 0, slot, le)?;
        for tag in self.meta.tags.iter() {
            let bytes = product(tag.count, container::field_size(tag.kind))?;
            if bytes > slot {
                while prefix.len() % 8 != 0 {
                    prefix.push(0)?;
                }
                self.append_tag_payload(&mut prefix, *tag, &offsets, &lengths)?;
            }
        }
        if prefix.len() != metadata_end || payload_cursor != metadata_end {
            return Err((5, "writer metadata assembly mismatch"));
        }
        Ok(Plan {
            prepared,
            prefix,
            offsets,
            lengths,
            padding,
            zeroes,
            zero,
            total: cursor,
        })
    }

    fn directory_plan(&mut self) -> R<()> {
        if self
            .writer
            .as_ref()
            .is_some_and(|writer| writer.plan.is_some())
        {
            return Ok(());
        }
        self.write_check()?;
        let mut remaining = self.work;
        self.complete_scanline_arena(&mut remaining)?;
        let prepared = self.prepare(&mut remaining)?;
        let plan = self.make_plan(prepared, &mut remaining)?;
        self.writer.as_mut().unwrap().plan = Some(plan);
        Ok(())
    }

    fn plan_piece(&self, index: usize) -> R<(u64, Option<&[u8]>, usize)> {
        let writer = self.writer.as_ref().ok_or((5, "missing writer"))?;
        let plan = writer.plan.as_ref().ok_or((5, "missing writer plan"))?;
        if index == 0 {
            return Ok((0, Some(&plan.prefix), plan.prefix.len()));
        }
        let segment = index - 1;
        if segment >= plan.offsets.len() {
            let zero = segment - plan.offsets.len();
            let piece = if zero < plan.padding.len() {
                &plan.padding[zero]
            } else {
                plan.zeroes
                    .get(zero - plan.padding.len())
                    .ok_or((INVALID, "writer piece index"))?
            };
            return Ok((piece.offset, Some(&plan.zero[..piece.len]), piece.len));
        }
        let bytes = self.prepared_segment(&plan.prepared, segment)?;
        let external = self.direct_segment(segment)?;
        Ok((
            plan.offsets[segment],
            if external || bytes.is_empty() {
                None
            } else {
                Some(bytes)
            },
            plan.lengths[segment],
        ))
    }
}

#[no_mangle]
pub unsafe extern "C" fn vt_write_check(p: *mut c_void) -> i32 {
    guard(0, || {
        handle(p)?.write_check()?;
        Ok(1)
    })
}
#[no_mangle]
pub unsafe extern "C" fn vt_write_segment(
    p: *mut c_void,
    index: u32,
    raw: i32,
    input: *const u8,
    len: usize,
) -> i64 {
    guard(-1, || {
        if len > isize::MAX as usize || (len != 0 && input.is_null()) {
            return Err((INVALID, "invalid writer segment input"));
        }
        let bytes = if len == 0 {
            &[]
        } else {
            std::slice::from_raw_parts(input, len)
        };
        handle(p)?.write_segment(index as usize, raw != 0, bytes)?;
        Ok(len as i64)
    })
}

#[no_mangle]
pub unsafe extern "C" fn vt_write_direct(
    p: *mut c_void,
    index: u32,
    raw: i32,
    len: usize,
    layout: *mut WriterDirect,
) -> i32 {
    guard(-1, || {
        if layout.is_null() || len > isize::MAX as usize {
            return Err((INVALID, "invalid direct writer input"));
        }
        let handle = handle(p)?;
        match handle.write_direct(index as usize, raw != 0, len)? {
            Some(_) => {
                let writer = handle.writer.as_mut().unwrap();
                let offsets = writer.offsets.as_ptr();
                let count = writer.offsets.len() - 1;
                let direct = writer.direct.as_mut().unwrap();
                ptr::write(
                    layout,
                    WriterDirect {
                        base: direct.base,
                        offsets,
                        written: direct.written.as_mut_ptr(),
                        count,
                    },
                );
                Ok(1)
            }
            None => Ok(0),
        }
    })
}

#[repr(C)]
pub struct WriterDirect {
    base: u64,
    offsets: *const usize,
    written: *mut u8,
    count: usize,
}

#[repr(C)]
pub struct WriterScanline {
    offset: u64,
    written: *mut u8,
    slot: usize,
    count: usize,
}

#[no_mangle]
pub unsafe extern "C" fn vt_write_scanline(
    p: *mut c_void,
    row: u32,
    sample: u16,
    input: *const u8,
    len: usize,
    segment: *mut u32,
    direct_output: *mut WriterScanline,
) -> i32 {
    guard(0, || {
        if segment.is_null()
            || direct_output.is_null()
            || len > isize::MAX as usize
            || (len != 0 && input.is_null())
        {
            return Err((INVALID, "invalid writer scanline input"));
        }
        let bytes = if len == 0 {
            &[]
        } else {
            std::slice::from_raw_parts(input, len)
        };
        let handle = handle(p)?;
        let result = handle.write_scanline(row as usize, sample as usize, bytes)?;
        *segment =
            u32::try_from(result.index).map_err(|_| (LIMIT, "writer segment index overflow"))?;
        if let Some((offset, slot)) = result.direct {
            let scanlines = handle
                .writer
                .as_mut()
                .unwrap()
                .direct
                .as_mut()
                .unwrap()
                .scanlines
                .as_mut()
                .unwrap();
            ptr::write(
                direct_output,
                WriterScanline {
                    offset,
                    written: scanlines.as_mut_ptr(),
                    slot,
                    count: scanlines.len(),
                },
            );
            Ok(2)
        } else {
            Ok(1)
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn vt_directory_plan(
    p: *mut c_void,
    total: *mut usize,
    pieces: *mut usize,
) -> i32 {
    guard(0, || {
        if total.is_null() || pieces.is_null() {
            return Err((INVALID, "null writer plan output"));
        }
        let handle = handle(p)?;
        handle.directory_plan()?;
        let plan = handle.writer.as_ref().unwrap().plan.as_ref().unwrap();
        *total = plan.total;
        *pieces = checked_add(
            checked_add(
                checked_add(plan.offsets.len(), 1, "writer piece count overflow")?,
                plan.padding.len(),
                "writer piece count overflow",
            )?,
            plan.zeroes.len(),
            "writer piece count overflow",
        )?;
        Ok(1)
    })
}

#[no_mangle]
pub unsafe extern "C" fn vt_directory_piece(
    p: *mut c_void,
    index: usize,
    offset: *mut u64,
    data: *mut *const u8,
    len: *mut usize,
) -> i32 {
    guard(0, || {
        if offset.is_null() || data.is_null() || len.is_null() {
            return Err((INVALID, "null writer piece output"));
        }
        let handle = handle(p)?;
        let (at, bytes, count) = handle.plan_piece(index)?;
        *offset = at;
        *data = bytes.map_or(ptr::null(), <[u8]>::as_ptr);
        *len = count;
        Ok(1)
    })
}
