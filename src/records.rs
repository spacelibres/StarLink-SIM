//! Offline framing metadata. Never persist message bodies or child contents.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Serialize, Deserialize)]
pub struct Directory {
    pub length: usize,
    // None means CRC valid, compact entry grammar not established.
    pub entries: Option<Vec<(usize, u8)>>,
}
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Record {
    pub start: usize,
    pub stop: usize,
    pub type_hex: String,
    pub first_length_low_nibble: u8,
    pub header_bytes: usize,
    pub child_lengths: Vec<usize>,
    pub child_starts: Vec<usize>,
    pub header_padding: Option<u8>,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Layout {
    #[serde(skip)]
    pub(crate) comparisons: Vec<crate::m28::Probe>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub m28: Option<crate::m28::Evidence>,
    pub verified_prefix: usize,
    pub expected: usize,
    pub directory: Option<Directory>,
    pub records: Vec<Record>,
    pub prefix_candidates: Vec<Record>,
    pub control_span: Option<ControlSpan>,
    pub zero_tail: Option<usize>,
    pub complemented: bool,
    pub system_bytes_sha256: Option<String>,
    pub negative_hits: usize,
}
fn compact(h: &[u8]) -> Option<Vec<(usize, u8)>> {
    let mut at = 5;
    let mut entries = vec![];
    let mut need_three = false;
    while at + 2 <= h.len() {
        let tag = h[at] & 15;
        if need_three && tag != 3 {
            return None;
        }
        match tag {
            15 if h[at + 2..].iter().all(|&v| v == 255) => return Some(entries),
            7 | 3 => {
                entries.push((at, tag));
                need_three = tag == 7;
                at += if need_three { 2 } else { 5 };
            }
            _ => return None,
        }
    }
    None
}
fn directory(data: &[u8]) -> Option<Directory> {
    let length = u16::from_le_bytes(data.get(..2)?.try_into().ok()?) as usize;
    if !(8..=252).contains(&length) || !length.is_multiple_of(4) {
        return None;
    }
    let header = data.get(..length)?;
    if !leosop::code5::directory_crc_ok(header) {
        return None;
    }
    Some(Directory {
        length,
        entries: compact(&header[..length - 3]),
    })
}
fn record(data: &[u8], start: usize) -> Option<Record> {
    let tag = *data.get(start)?;
    if !matches!(tag, 0x80 | 0x90 | 0xb8) {
        return None;
    }
    let mut pos = 8 * start + 20;
    let mut child_lengths = vec![];
    let mut sum = 0;
    loop {
        let pair = data.get(pos / 8..pos / 8 + 2)?;
        let d = (u16::from_le_bytes([pair[0], pair[1]]) >> (pos % 8)) & 4095;
        let len = (d >> 1) as usize;
        pos += 12;
        sum += len;
        if len == 0 || pos.div_ceil(8) + sum > data.len() {
            return None;
        }
        child_lengths.push(len);
        if d & 1 == 1 {
            break;
        }
    }
    let payload = pos.div_ceil(8);
    let mut stop = payload;
    let child_starts = child_lengths
        .iter()
        .map(|&len| {
            let first = stop;
            stop += len;
            first
        })
        .collect();
    Some(Record {
        start,
        stop,
        type_hex: format!("{tag:02x}"),
        first_length_low_nibble: data[start + 2] & 15,
        header_bytes: payload - start,
        child_lengths,
        child_starts,
        header_padding: (!pos.is_multiple_of(8)).then(|| data[pos / 8] >> 4),
    })
}
/// Parse the boundaries of an already decoded, complete historical allocation.
pub fn archive_layout(data: &[u8]) -> Layout {
    parse(data, data.len(), false)
}
fn parse(data: &[u8], expected: usize, control: bool) -> Layout {
    let directory = directory(data);
    let mut at = directory.as_ref().map_or(0, |d| d.length);
    let mut records = vec![];
    if !control
        && directory
            .as_ref()
            .is_none_or(|d| d.length == 8 || d.entries.is_some())
    {
        while let Some(r) = record(data, at) {
            at = r.stop;
            records.push(r)
        }
    }
    let zero_tail =
        (!control && at > 0 && expected == data.len() && data[at..].iter().all(|&v| v == 0))
            .then_some(data.len() - at);
    let prefix_candidates = if zero_tail.is_none() && data.len() < expected && directory.is_some() {
        std::mem::take(&mut records)
    } else {
        vec![]
    };
    if zero_tail.is_none() {
        records.clear()
    }
    Layout {
        directory,
        verified_prefix: data.len(),
        expected,
        records,
        zero_tail,
        complemented: false,
        negative_hits: 0,
        m28: None,
        comparisons: vec![],
        control_span: None,
        prefix_candidates,
        system_bytes_sha256: (!data.is_empty()).then(|| format!("{:x}", Sha256::digest(data))),
    }
}
#[derive(Debug, Serialize, Deserialize)]
pub struct ControlSpan {
    pub first_bytes: usize,
    pub next_marker: usize,
    pub optional: Option<[(u8, u16); 4]>,
}
// E151. Match the entire four-entry pattern and paired ID relation.
fn optional(msg: &[u8]) -> Option<[(u8, u16); 4]> {
    if msg.len() != 163 {
        return None;
    }
    let mut out = [(0, 0); 4];
    let blocks = msg[66..94].as_chunks::<7>().0;
    let tail = match blocks[0][5] {
        0x24 => 0x80,
        0x04 => 0x40,
        _ => return None,
    };
    let r = blocks[0][1] >> 7;
    let base = u16::from_le_bytes([blocks[0][2], blocks[0][3]]);
    for (i, &[start, tag, lo, hi, idx, t, end]) in blocks.iter().enumerate() {
        let n = i as u8;
        let id = u16::from_le_bytes([lo, hi]);
        let low = (base & 1) ^ u16::from((n >> 1) ^ (r & (n & 1)));
        if start != 0x40
            || tag != (0x3f | ((r ^ (n & 1)) << 7))
            || idx != 32 * n
            || t != blocks[0][5]
            || end != if i == 3 { tail } else { 0 }
            || id != ((base & !7) | low)
        {
            return None;
        }
        out[i] = (tag, id);
    }
    Some(out)
}
fn control_span(data: &[u8], dir: usize) -> Option<ControlSpan> {
    if !(20..=60).contains(&dir) || data.get(1..5)? != [0, 1, 0xf0, 0x0f] {
        return None;
    }
    let first_bytes = (u16::from_le_bytes([data[5], data[6]]) >> 4) as usize;
    let next_marker = dir + first_bytes;
    if first_bytes == 0 || data.get(next_marker..next_marker + 2)? != [8, 0x5d] {
        return None;
    }
    Some(ControlSpan {
        first_bytes,
        next_marker,
        optional: optional(&data[dir..next_marker]),
    })
}
pub(crate) fn control(bytes: &[u8]) -> Layout {
    let mut layout = parse(bytes, bytes.len(), true);
    if let Some(h) = &layout.directory {
        layout.control_span = control_span(bytes, h.length)
    }
    layout
}

// Extend LeoSOP's frozen octet-reversed model to K bits. Reset at every word.
fn mask(k: usize, phase: isize) -> Vec<u8> {
    let mut pn = leosop::code5::pn15::frozen_pn_mask();
    for octet in pn.as_chunks_mut::<8>().0 {
        octet.reverse()
    }
    for i in pn.len()..=k {
        pn.push(pn[i - 14] ^ pn[i - 15])
    }
    let prior = pn[14] ^ pn[0];
    (0..k)
        .map(|i| {
            let j = (i ^ 7) as isize + phase;
            if j < 0 { prior } else { pn[j as usize] }
        })
        .collect()
}
pub(crate) fn allocation(
    mcs: usize,
    words: &[Vec<u8>],
    count: usize,
    k: usize,
    can_invert: bool,
) -> Layout {
    assert!(k.is_multiple_of(8) && k > 0);
    let expected = count * (k / 8);
    let unpack = |mask: &[u8]| {
        words
            .iter()
            .take_while(|w| w.len() >= k)
            .flat_map(|w| {
                w[..k]
                    .as_chunks::<8>()
                    .0
                    .iter()
                    .zip(mask.as_chunks::<8>().0)
                    .map(|(b, m)| (0..8).fold(0, |a, i| a | ((b[i] ^ m[i]) << i)))
            })
            .collect::<Vec<u8>>()
    };
    let mut bytes = unpack(&mask(k, 0));
    let mut layout = parse(&bytes, expected, false);
    if can_invert && bytes.len() == expected {
        bytes.iter_mut().for_each(|v| *v = !*v);
        let mut other = parse(&bytes, expected, false);
        if other.zero_tail.is_some() {
            if layout.zero_tail.is_some() {
                layout.records.clear();
                layout.zero_tail = None;
                layout.directory = None
            } else {
                other.complemented = true;
                layout = other
            }
        }
    }
    if mcs == 28
        && let Some(padding) = layout.zero_tail
    {
        // An inversion trial above leaves the buffer in the alternative polarity.
        if can_invert && !layout.complemented {
            bytes.iter_mut().for_each(|v| *v = !*v)
        }
        let (audit, probes) = crate::m28::inspect(
            &layout.records,
            &bytes,
            layout.directory.as_ref().map_or(0, |d| d.length),
            padding,
        );
        layout.m28 = Some(audit);
        layout.comparisons = probes;
    }
    for m in [mask(k, -1), mask(k, 1), vec![0; k]] {
        let mut control = unpack(&m);
        for _ in 0..=usize::from(can_invert) {
            let result = parse(&control, expected, false);
            layout.negative_hits +=
                usize::from(result.zero_tail.is_some() || result.directory.is_some());
            control.iter_mut().for_each(|v| *v = !*v);
        }
    }
    layout
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_children_and_termination() {
        // Descriptor 4 => two bytes, then 7 => final three bytes.
        let mut d = [0x90, 0, 0x42, 0, 7, 0, 1, 2, 3, 4, 5, 0, 0];
        let l = parse(&d, d.len(), false);
        assert_eq!(l.zero_tail, Some(2));
        let r = &l.records[0];
        assert_eq!(r.child_lengths, [2, 3]);
        assert_eq!(r.child_starts, [6, 8]);
        assert_eq!((r.header_bytes, r.stop, r.header_padding), (6, 11, Some(0)));
        for n in 0..d.len() {
            assert!(parse(&d[..n], d.len(), false).records.is_empty())
        }
        d[12] = 1;
        assert!(parse(&d, d.len(), false).records.is_empty());
        d[4] = 1;
        assert!(record(&d, 0).is_none());
        d[4] = 6;
        assert!(record(&d, 0).is_none());
        d[4] = 255;
        assert!(record(&d, 0).is_none());
    }
    #[test]
    fn truncated_and_failed_words_never_join() {
        let mut first = mask(40, 0);
        for (i, &byte) in [0x80u8, 0, 0x30, 0, 1].iter().enumerate() {
            for j in 0..8 {
                first[i * 8 + j] ^= (byte >> j) & 1
            }
        }
        let second = mask(40, 0);
        let words = [first.clone(), second.clone()];
        let l = allocation(0, &words, 2, 40, true);
        assert_eq!(l.zero_tail, Some(5));
        assert_eq!(l.negative_hits, 0);
        let l = allocation(0, &[first, vec![], second], 3, 40, true);
        assert_eq!(l.verified_prefix, 5);
        assert!(l.records.is_empty() && l.zero_tail.is_none());
        assert_eq!(mask(1024, 0), leosop::code5::pn15::frozen_pn_mask());
    }
    #[test]
    fn optional_group_is_all_or_nothing() {
        let mut m = [0u8; 163];
        for i in 0..4 {
            m[66 + 7 * i..73 + 7 * i].copy_from_slice(&[
                64,
                if i % 2 == 0 { 63 } else { 191 },
                8 + (i / 2) as u8,
                0,
                32 * i as u8,
                4,
                if i == 3 { 64 } else { 0 },
            ]);
        }
        assert!(optional(&m).is_some());
        for bit in 66 * 8..94 * 8 {
            let mut b = m;
            b[bit / 8] ^= 1 << (bit % 8);
            assert!(optional(&b).is_none());
        }
    }
    #[test]
    fn directory_rejects_bit_errors() {
        let mut h = vec![12u8, 0, 1, 2, 3, 15, 0, 255, 255];
        let crc = leosop::code5::crc24(&h);
        for shift in [16, 8, 0] {
            h.push(((crc >> shift) as u8).reverse_bits())
        }
        assert!(directory(&h).unwrap().entries.unwrap().is_empty());
        for i in 0..96 {
            let mut x = h.clone();
            x[i / 8] ^= 1 << (i % 8);
            assert!(directory(&x).is_none())
        }
        assert!(compact(&[0, 0, 0, 0, 0, 7, 0, 15, 0]).is_none());
        assert!(compact(&[0, 0, 0, 0, 0, 7, 0, 3, 0, 0, 0, 0, 15, 0]).is_some());
    }
}
