//! Bounded TIFF writer for the C compatibility API.
//!
//! Pixel input remains inside the memory-accounted Rust adapter until a complete
//! header, directory, strile table, and payload image has been assembled. The C
//! shim then publishes that private image through the configured seek/write
//! callbacks. Codec encoding is deliberately limited to the lossless formats
//! implemented here; raw strip/tile APIs can carry any caller-encoded codec.
use super::*;

enum Segment {
    Plain(Buf<u8>),
    Raw(Buf<u8>),
}

pub struct Writer {
    segments: Buf<Option<Segment>>,
}

impl Writer {
    pub fn has_data(&self) -> bool {
        self.segments.iter().any(Option::is_some)
    }
}

struct Prepared {
    encoded: Buf<Option<Buf<u8>>>,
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
        while at + run < input.len() && input[at + run] == input[at] && run < 128 {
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
        self.writer = Some(Writer { segments });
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
        let mut bytes = Buf::new(input.len(), &self.source.mem)?;
        bytes.extend(input)?;
        let segment = if raw {
            Segment::Raw(bytes)
        } else {
            Segment::Plain(bytes)
        };
        self.writer.as_mut().unwrap().segments[index] = Some(segment);
        self.rendered = None;
        Ok(())
    }

    pub fn write_scanline(&mut self, row_index: usize, sample: usize, input: &[u8]) -> R<usize> {
        self.write_check_with_work(input.len())?;
        self.encoded_configuration()?;
        let meta = &self.meta;
        if meta.tiled
            || row_index >= meta.height
            || (meta.planar == 2 && sample >= meta.ch)
            || (meta.planar == 1 && sample != 0)
        {
            return Err((INVALID, "invalid writer scanline row/plane"));
        }
        if self.ycbcr_raw() {
            return Err((
                NOTIMPL,
                "subsampled YCbCr scanline writing is not implemented",
            ));
        }
        let row_bytes = self.native_layout(meta.width, 1)?.0;
        if input.len() != row_bytes {
            return Err((INVALID, "writer scanline byte count"));
        }
        let per_plane = (meta.height - 1) / meta.bh + 1;
        let index = row_index / meta.bh
            + if meta.planar == 2 {
                sample * per_plane
            } else {
                0
            };
        let (_, _, expected) = self.plain_extent(index)?;
        let within = product(row_index % meta.bh, row_bytes)?;
        let slot = &mut self.writer.as_mut().unwrap().segments[index];
        if slot.is_none() {
            *slot = Some(Segment::Plain(Buf::zeros(
                expected,
                self.limits.max_output,
                &self.source.mem,
            )?));
        }
        match slot.as_mut().unwrap() {
            Segment::Plain(bytes) => bytes[within..within + row_bytes].copy_from_slice(input),
            Segment::Raw(_) => return Err((INVALID, "cannot mix raw segment and scanline writes")),
        }
        self.rendered = None;
        Ok(index)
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
        charge(
            remaining,
            checked_add(product(input.len(), 8)?, 1_024, "writer work overflow")?,
        )?;
        let transformed = self.transformed(input, row, rows)?;
        let mut encoded = match self.meta.compression {
            1 => transformed,
            32773 => packbits(&transformed, row, rows, &self.source.mem)?,
            5 => lzw_literals(&transformed, &self.source.mem)?,
            8 | 32946 => deflate_stored(&transformed, &self.source.mem)?,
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
        for index in 0..count {
            let value = match self
                .writer
                .as_ref()
                .and_then(|w| w.segments[index].as_ref())
            {
                Some(Segment::Plain(bytes)) => {
                    let (row, rows, _) = self.plain_extent(index)?;
                    Some(self.encode(bytes, row, rows, remaining)?)
                }
                Some(Segment::Raw(bytes)) => {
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
        match self
            .writer
            .as_ref()
            .and_then(|w| w.segments[index].as_ref())
        {
            Some(Segment::Raw(bytes)) => Ok(bytes),
            Some(Segment::Plain(_)) => Err((5, "missing prepared writer segment")),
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

    fn serialize(&self, prepared: &Prepared, remaining: &mut usize) -> R<Buf<u8>> {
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
        let mut cursor = table;
        for tag in self.meta.tags.iter() {
            let bytes = product(tag.count, container::field_size(tag.kind))?;
            if bytes > slot {
                cursor = checked_add(align8(cursor)?, bytes, "writer metadata size overflow")?;
            }
        }
        let mut offsets = Buf::new(self.meta.offsets.len(), &self.source.mem)?;
        let mut lengths = Buf::new(self.meta.offsets.len(), &self.source.mem)?;
        for index in 0..self.meta.offsets.len() {
            let bytes = self.prepared_segment(prepared, index)?;
            lengths.push(bytes.len())?;
            if bytes.is_empty() {
                offsets.push(0)?;
            } else {
                cursor = align8(cursor)?;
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
        let mut output = Buf::new(cursor, &self.source.mem)?;
        output.extend(if le { b"II" } else { b"MM" })?;
        append_number(&mut output, if big { 43 } else { 42 }, 2, le)?;
        if big {
            append_number(&mut output, 8, 2, le)?;
            append_number(&mut output, 0, 2, le)?;
        }
        append_number(&mut output, header as u64, slot, le)?;
        append_number(&mut output, self.meta.tags.len() as u64, count_width, le)?;
        let mut payload_cursor = table;
        for tag in self.meta.tags.iter() {
            let bytes = product(tag.count, container::field_size(tag.kind))?;
            append_number(&mut output, tag.key as u64, 2, le)?;
            append_number(&mut output, tag.kind as u64, 2, le)?;
            append_number(&mut output, tag.count as u64, slot, le)?;
            if bytes <= slot {
                let before = output.len();
                self.append_tag_payload(&mut output, *tag, &offsets, &lengths)?;
                while output.len() - before < slot {
                    output.push(0)?;
                }
            } else {
                payload_cursor = align8(payload_cursor)?;
                append_number(&mut output, payload_cursor as u64, slot, le)?;
                payload_cursor =
                    checked_add(payload_cursor, bytes, "writer metadata size overflow")?;
            }
        }
        append_number(&mut output, 0, slot, le)?;
        for tag in self.meta.tags.iter() {
            let bytes = product(tag.count, container::field_size(tag.kind))?;
            if bytes > slot {
                while output.len() % 8 != 0 {
                    output.push(0)?;
                }
                self.append_tag_payload(&mut output, *tag, &offsets, &lengths)?;
            }
        }
        for index in 0..self.meta.offsets.len() {
            let bytes = self.prepared_segment(prepared, index)?;
            if !bytes.is_empty() {
                while output.len() % 8 != 0 {
                    output.push(0)?;
                }
                if output.len() as u64 != offsets[index] {
                    return Err((5, "writer offset assembly mismatch"));
                }
                output.extend(bytes)?;
            }
        }
        if output.len() != cursor {
            return Err((5, "writer size assembly mismatch"));
        }
        Ok(output)
    }

    fn directory_bytes(&mut self) -> R<()> {
        if self.rendered.is_some() {
            return Ok(());
        }
        self.write_check()?;
        let mut remaining = self.work;
        let prepared = self.prepare(&mut remaining)?;
        let output = self.serialize(&prepared, &mut remaining)?;
        self.rendered = Some(output);
        Ok(())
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
pub unsafe extern "C" fn vt_write_scanline(
    p: *mut c_void,
    row: u32,
    sample: u16,
    input: *const u8,
    len: usize,
    segment: *mut u32,
) -> i32 {
    guard(0, || {
        if segment.is_null() || len > isize::MAX as usize || (len != 0 && input.is_null()) {
            return Err((INVALID, "invalid writer scanline input"));
        }
        let bytes = if len == 0 {
            &[]
        } else {
            std::slice::from_raw_parts(input, len)
        };
        let index = handle(p)?.write_scanline(row as usize, sample as usize, bytes)?;
        *segment = u32::try_from(index).map_err(|_| (LIMIT, "writer segment index overflow"))?;
        Ok(1)
    })
}

#[no_mangle]
pub unsafe extern "C" fn vt_directory_bytes(p: *mut c_void, n: *mut usize) -> *const u8 {
    guard(ptr::null(), || {
        if n.is_null() {
            return Err((INVALID, "null directory output"));
        }
        let handle = handle(p)?;
        handle.directory_bytes()?;
        let bytes = handle.rendered.as_ref().unwrap();
        *n = bytes.len();
        Ok(bytes.as_ptr())
    })
}
