//! Broadcast-only structures from E100/E101/E141/E157/E158/E160.
//! Offsets in the allocation are bytes. Unit and unassigned ranges are bits
//! relative to the containing record. All intervals are half-open.
use crate::records::ControlSpan;
use leosop::code5::bits_u64;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Serialize, Deserialize)]
pub struct Broadcast {
    pub records: Vec<Message>,
    pub padding_start: usize,
    pub padding_bytes: usize,
    pub unmapped_bits: usize,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Message {
    pub start: usize,
    pub stop: usize,
    pub tag: u8,
    pub detail: Detail,
    pub unmapped: Vec<(usize, usize)>,
    // Independent candidate test, not a terminal count or assignment.
    pub distinct_sid_candidates: Option<usize>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Detail {
    State,
    Entries {
        count: usize,
        common_word: u32,
        sha256: String,
    },
    Difference {
        delta: i64,
    },
    Units {
        counter: u16,
        delta: i64,
        width: usize,
        groups: usize,
        units: Vec<Unit>,
        footer: Vec<u8>,
    },
    Unknown,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Unit {
    pub bit: usize,
    pub group: usize,
    pub sequence: u8,
    pub shared: u16,
    pub fine_candidate: u8,
}

fn u16le(data: &[u8]) -> Option<usize> {
    Some(u16::from_le_bytes(data.get(..2)?.try_into().ok()?) as usize)
}
fn u32le(data: &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(..4)?.try_into().ok()?))
}

// The directory must close exactly at the end of the independently decoded H1 allocation.
fn directory(data: &[u8]) -> Option<(Vec<usize>, usize)> {
    let n = u16le(data)?;
    let h = data.get(..n)?;
    if !(18..=128).contains(&n) || !leosop::code5::directory_crc_ok(h) {
        return None;
    }
    let mut fields = &h[2..n - 3];
    let mut lengths = vec![];
    loop {
        let odd = lengths.len().is_multiple_of(2);
        let tag: &[u8] = if odd {
            &[1, 0xf0, 15]
        } else {
            &[16, 0, 255, 96]
        };
        let Some(after) = fields.strip_prefix(tag) else {
            break;
        };
        let raw = u16le(after)?;
        if odd && raw & 15 != 6 {
            return None;
        }
        let len = if odd { raw >> 4 } else { raw };
        if len == 0 {
            return None;
        }
        lengths.push(len);
        fields = &after[2..];
    }
    if lengths.len() < 2 {
        return None;
    }
    let (padding, filler) = if lengths.len().is_multiple_of(2) {
        let raw = u16le(fields)?;
        if raw & 15 != 8 {
            return None;
        }
        (raw >> 4, &fields[2..])
    } else {
        let raw = u16le(fields.strip_prefix(&[128])?)?;
        if raw >> 12 != 15 {
            return None;
        }
        (raw & 4095, &fields[3..])
    };
    if filler.iter().any(|&v| v != 255)
        || n + lengths.iter().sum::<usize>() + padding != data.len()
        || data[data.len() - padding..].iter().any(|&v| v != 0)
    {
        return None;
    }
    Some((lengths, padding))
}

fn gaps(end: usize, fields: &[(usize, usize)]) -> Option<Vec<(usize, usize)>> {
    let mut unknown = vec![];
    let mut last = 0;
    for &(a, b) in fields {
        if a < last || b < a || b > end {
            return None;
        }
        if last < a {
            unknown.push((last, a))
        }
        last = b
    }
    if last < end {
        unknown.push((last, end))
    }
    Some(unknown)
}

fn unit_record(b: &[u8], frame: u64, fields: &mut Vec<(usize, usize)>) -> Option<Detail> {
    let read = |i, n| bits_u64(b, i, n).map(|v| v as usize);
    let counter = u16::try_from(u32le(b.get(1..)?)? >> 11).ok()?;
    if counter >= 11250 {
        return None;
    }
    fields.push((19, 33));
    let modern = b.get(17..19)? == [16, 224];
    let (start, width, n, tail) = if modern {
        let n = read(153, 7)?;
        let p = 161 + 60 * n;
        if n == 0 || read(p, 16)? != 0x100 {
            return None;
        }
        let q = read(p + 16, 8)?;
        let end = p + 24 + 8 * q;
        if end.div_ceil(8) != b.len() || read(end, b.len() * 8 - end)? != 0 {
            return None;
        }
        fields.extend([(136, 152), (153, 160)]);
        (161, 60, n, Some((p, q)))
    } else {
        if b[14] & 15 != 5 || b[17..19] != [96, 0] || b[0] != 1 {
            return None;
        }
        let n = (b[14] >> 4) as usize;
        if n == 0 || 16 + 7 * n != b.len() {
            return None;
        }
        fields.extend([(112, 120), (136, 152)]);
        (128, 56, n, None)
    };
    let mut units = vec![];
    let mut keys: Vec<u16> = vec![];
    let mut group_start = 0;
    for j in 0..n {
        let bit = start + width * j;
        let seq = bit + if modern { 14 } else { 13 };
        let key = bit + if modern { 16 } else { 17 };
        let fine = bit + if modern { 30 } else { 33 };
        let sequence = read(seq, 2)? as u8;
        let shared = read(key, 14)? as u16;
        let fine_candidate = read(fine, 4)? as u8;
        let new_group = if modern {
            sequence == 0
        } else {
            keys.last().is_none_or(|&v| v & 127 != shared & 127)
        };
        if new_group {
            keys.push(shared);
            group_start = j
        }
        if keys.last() != Some(&shared)
            || (modern && j - group_start != sequence as usize)
            || (!modern && j > 0 && (j - 1) % 4 != sequence as usize)
        {
            return None;
        }
        // j=0 legacy sequence overlaps the fixed format marker.
        if modern || j > 0 {
            fields.push((seq, seq + 2))
        }
        fields.push((key.max(152), key + 14));
        fields.push((fine, fine + 4));
        units.push(Unit {
            bit,
            group: keys.len() - 1,
            sequence,
            shared,
            fine_candidate,
        });
    }
    let mut footer = vec![];
    if let Some((p, q)) = tail {
        if q != keys.len() {
            return None;
        }
        for (i, &k) in keys.iter().enumerate() {
            let v = read(p + 24 + 8 * i, 8)? as u8;
            if v & 127 != (k & 127) as u8 {
                return None;
            }
            footer.push(v)
        }
        fields.push((p, b.len() * 8))
    }
    Some(Detail::Units {
        counter,
        delta: i64::from(counter) - frame as i64,
        width,
        groups: keys.len(),
        units,
        footer,
    })
}

fn entries(b: &[u8], fields: &mut Vec<(usize, usize)>) -> Option<Detail> {
    if b.get(..2)? != [8, 93] || b.last() != Some(&0) {
        return None;
    }
    let inner = u16le(&b[2..])?;
    if inner == 0 || !inner.is_multiple_of(8) || inner + 5 != b.len() {
        return None;
    }
    let common_word = u32le(&b[4..])?;
    fields.push((8, 32));
    for i in (4..4 + inner).step_by(8) {
        if u32le(&b[i..])? != common_word {
            return None;
        }
        fields.push((8 * i, 8 * i + 32))
    }
    fields.push(((b.len() - 1) * 8, b.len() * 8));
    Some(Detail::Entries {
        count: inner / 8,
        common_word,
        sha256: format!("{:x}", Sha256::digest(b)),
    })
}

// Liu et al., arXiv:2611.38860, tables IV-V. No layout transfer to 56-bit units.
fn sid_summary(b: &[u8], detail: &Detail) -> Option<usize> {
    let Detail::Units {
        width: 60,
        units,
        footer,
        ..
    } = detail
    else {
        return None;
    };
    if bits_u64(b, 149, 4)? != 7 || bits_u64(b, 153, 8)? as usize != units.len() {
        return None;
    }
    let mut labels = std::collections::BTreeSet::new();
    let mut last_end = 0;
    let mut next_start = None;
    for u in units {
        if bits_u64(b, u.bit + 12, 2)? != 0
            || bits_u64(b, u.bit + 51, 1)? != 1
            || bits_u64(b, u.bit + 59, 1)? != 0
        {
            return None;
        }
        let start = u.shared & 127;
        let width = u.shared >> 7;
        if u.sequence == 0 {
            if next_start.is_some_and(|v| v != start || last_end != 16) {
                return None;
            }
            next_start = Some(start + width + 1 + u16::from(footer.get(u.group)? >> 7));
            last_end = 0;
        }
        if u.fine_candidate != last_end || width == 0 {
            return None;
        }
        last_end += bits_u64(b, u.bit + 34, 4)? as u8 + 1;
        labels.insert(bits_u64(b, u.bit, 12)?);
    }
    (last_end == 16).then_some(labels.len())
}
pub(crate) fn decode(data: &[u8], span: &ControlSpan, frame: u64) -> Option<Broadcast> {
    let (lengths, padding_bytes) = directory(data)?;
    let mut start = u16le(data)?;
    let mut records = vec![];
    let mut origin = None;
    let mut unmapped_bits = 0;
    for (i, len) in lengths.into_iter().enumerate() {
        let stop = start + len;
        let b = data.get(start..stop)?;
        let tag = *b.first()?;
        let mut fields = vec![(0, 8)];
        let detail = match (i, tag) {
            (0, 0) if len == span.first_bytes && stop == span.next_marker => {
                // LeoSOP state fields and the separate timing/optional-unit decoders.
                if len == 163 {
                    fields.extend([(11, 26), (60, 412), (421, 435), (453, 476), (485, 528)]);
                    if span.optional.is_some() {
                        fields.push((528, 752))
                    }
                    fields.extend([(824, 1016), (1025, 1031), (1033, 1036)])
                }
                Detail::State
            }
            (0, _) => return None,
            (1, _) => {
                let parsed = entries(b, &mut fields)?;
                if let Detail::Entries { common_word, .. } = parsed {
                    origin = Some(common_word)
                }
                parsed
            }
            (_, 1 | 3) => {
                let mut extra = vec![];
                if let Some(detail) = unit_record(b, frame, &mut extra) {
                    fields.extend(extra);
                    detail
                } else {
                    Detail::Unknown
                }
            }
            (_, 2) if len >= 5 => {
                fields.push((8, 40));
                Detail::Difference {
                    delta: i64::from(u32le(&b[1..])?) - i64::from(origin?),
                }
            }
            _ => Detail::Unknown,
        };
        let unmapped = gaps(8 * len, &fields)?;
        unmapped_bits += unmapped.iter().map(|(a, b)| b - a).sum::<usize>();
        records.push(Message {
            distinct_sid_candidates: sid_summary(b, &detail),
            start,
            stop,
            tag,
            detail,
            unmapped,
        });
        start = stop;
    }
    Some(Broadcast {
        records,
        padding_start: start,
        padding_bytes,
        unmapped_bits,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn recalc(h: &mut [u8]) {
        let n = h.len() - 3;
        let crc = leosop::code5::crc24(&h[..n]);
        for (i, shift) in [16, 8, 0].into_iter().enumerate() {
            h[n + i] = ((crc >> shift) as u8).reverse_bits()
        }
    }
    #[test]
    fn bad_directory_and_observed_tail() {
        let mut d = vec![
            20, 0, 1, 240, 15, 22, 0, 16, 0, 255, 96, 2, 0, 152, 6, 255, 255, 0, 0, 0,
        ];
        recalc(&mut d);
        d.resize(128, 0);
        assert_eq!(directory(&d), Some((vec![1, 2], 105)));
        for i in 0..128 {
            assert!(directory(&d[..i]).is_none())
        }
        for i in [5, 11, 13, 14, 15, 16, 17, 127] {
            let mut v = d.clone();
            v[i] ^= 1;
            if i < 17 {
                recalc(&mut v[..20])
            }
            assert!(directory(&v).is_none(), "offset {i}")
        }
    }
    #[test]
    fn unit_shape_rejects_shifted_or_damaged_fields() {
        let mut b = [0u8; 32];
        b[0] = 1;
        b[17] = 16;
        b[18] = 224;
        let set = |b: &mut [u8], i: usize| b[i / 8] ^= 1 << (i % 8);
        // one unit, one group and one tail byte, with zero key
        for i in [153, 229, 237] {
            set(&mut b, i)
        }
        assert!(unit_record(&b, 0, &mut vec![]).is_some());
        for i in [153, 175, 177, 229, 237, 245, 255] {
            let mut v = b;
            set(&mut v, i);
            assert!(unit_record(&v, 0, &mut vec![]).is_none(), "bit {i}")
        }
        for end in 0..32 {
            assert!(unit_record(&b[..end], 0, &mut vec![]).is_none())
        }
    }
    #[test]
    fn nested_entries_require_consistent_words_and_zero_end() {
        let mut b = [0u8; 21];
        b[..4].copy_from_slice(&[8, 93, 16, 0]);
        assert!(entries(&b, &mut vec![]).is_some());
        for i in [1, 2, 4, 12, 20] {
            let mut v = b;
            v[i] ^= 1;
            assert!(entries(&v, &mut vec![]).is_none())
        }
        assert!(gaps(128, &[(2, 5), (4, 10)]).is_none());
    }
}
