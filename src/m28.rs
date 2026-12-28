//! MCS 28 on the two pinned public recordings.
//! E380 structural checks only. Do not serialize field values or payloads.
use crate::{Frame, records::Record};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Evidence {
    pub blocks: Vec<Block>,
    pub links: Vec<Link>,
    pub terminal_id: Option<String>,
    pub terminal_count: Option<usize>,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Block {
    pub offset: usize,
    pub segments: usize,
    pub partial_start: bool,
    pub partial_end: bool,
    pub matching_headers: usize,
    pub distinct_patterns: usize,
    pub local_class: Option<usize>,
    pub adjacent_steps: usize,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Link {
    pub previous_counter: u64,
    pub previous_offset: usize,
    pub offset: usize,
    pub split_lengths: Option<[usize; 2]>,
    pub outer_increment: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Header {
    pattern: [u8; 5],
    seq: u16,
}
impl Header {
    fn read(b: &[u8]) -> Option<Self> {
        if b.len() < 20 || b[0] != 16 || b[12] != 0 || b[18..20] != [255, 208] {
            return None;
        }
        Some(Self {
            pattern: [b[10], b[11], b[14], b[15], b[16]],
            seq: u16::from_be_bytes([b[6], b[7]]),
        })
    }
    fn follows(self, prior: Self) -> bool {
        self.pattern == prior.pattern && self.seq == prior.seq.wrapping_add(1)
    }
}
// Capture-local comparison data. Removed before returning a capture.
pub(crate) struct Probe {
    offset: usize,
    outer: u8,
    first: Option<Header>,
    last: Option<Header>,
    head: Option<(usize, usize, Header)>,
    tail: Option<(usize, Header)>,
}
impl std::fmt::Debug for Probe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("M28 comparison")
    }
}

pub(crate) fn inspect(records: &[Record], bytes: &[u8]) -> (Evidence, Vec<Probe>) {
    let mut blocks = vec![];
    let mut probes = vec![];
    for r in records {
        if r.type_hex != "b8" || r.header_padding.unwrap_or(0) != 0 {
            continue;
        }
        let partial_start = r.first_length_low_nibble & 4 != 0;
        let partial_end = r.first_length_low_nibble & 8 != 0;
        let n = r.child_lengths.len();
        let headers: Vec<_> = r
            .child_starts
            .iter()
            .zip(&r.child_lengths)
            .map(|(&off, &len)| Header::read(&bytes[off..off + len]))
            .collect();
        let lo = usize::from(partial_start);
        let hi = n.saturating_sub(usize::from(partial_end));
        let whole = headers.get(lo..hi).unwrap_or_default();
        let patterns: std::collections::BTreeSet<_> =
            whole.iter().flatten().map(|v| v.pattern).collect();
        blocks.push(Block {
            offset: r.start,
            segments: n,
            partial_start,
            partial_end,
            matching_headers: whole.iter().flatten().count(),
            distinct_patterns: patterns.len(),
            local_class: None,
            adjacent_steps: whole
                .windows(2)
                .filter(|w| matches!(w,[Some(a),Some(b)] if b.follows(*a)))
                .count(),
        });
        let head = if partial_start && hi > 1 {
            headers[1].map(|h| (r.child_lengths[0], r.child_lengths[1], h))
        } else {
            None
        };
        // Only compare split tails containing an entire observed header.
        let tail = if partial_end && hi >= lo {
            headers[hi].map(|h| (r.child_lengths[hi], h))
        } else {
            None
        };
        probes.push(Probe {
            offset: r.start,
            outer: bytes[r.start + 1],
            first: whole.iter().flatten().next().copied(),
            last: whole.iter().flatten().next_back().copied(),
            head,
            tail,
        });
    }
    (
        Evidence {
            blocks,
            links: vec![],
            terminal_id: None,
            terminal_count: None,
        },
        probes,
    )
}
fn compare(a: &Probe, b: &Probe, prior: u64) -> Vec<Link> {
    let mut links = vec![];
    let mut add = |split_lengths| {
        links.push(Link {
            previous_counter: prior,
            previous_offset: a.offset,
            offset: b.offset,
            split_lengths,
            outer_increment: b.outer == a.outer.wrapping_add(1),
        })
    };
    if let (Some((tail, left)), Some((head, next, right))) = (a.tail, b.head)
        && tail + head == next
        && right.follows(left)
    {
        add(Some([tail, head]))
    }
    if let (Some(left), Some(right)) = (a.last, b.first)
        && right.follows(left)
    {
        add(None)
    }
    links
}
pub(crate) fn finish<'a>(frames: impl Iterator<Item = &'a mut Frame>) {
    let mut previous: Vec<(u64, u64, u16, Probe)> = vec![];
    let mut classes = std::collections::BTreeMap::new();
    for frame in frames {
        let t = &frame.ofdm.clock;
        for a in &mut frame.ofdm.allocations {
            let probes = std::mem::take(&mut a.layout.comparisons);
            let Some(report) = &mut a.layout.m28 else {
                continue;
            };
            for (block, b) in report.blocks.iter_mut().zip(probes) {
                if block.distinct_patterns == 1
                    && let Some(first) = b.first
                {
                    let id = classes.len() + 1;
                    block.local_class = Some(*classes.entry(first.pattern).or_insert(id));
                }
                for (epoch, n, sat, p) in &previous {
                    if t.anchor_gps_s == *epoch
                        && frame.id == *sat
                        && t.counter.checked_sub(*n) == Some(4)
                    {
                        report.links.extend(compare(p, &b, *n));
                    }
                }
                previous.push((t.anchor_gps_s, t.counter, frame.id, b))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn controls_require_length_pattern_and_order() {
        let h = Header {
            pattern: [1; 5],
            seq: 65535,
        };
        let next = Header { seq: 0, ..h };
        let prev = Probe {
            offset: 0,
            outer: 255,
            first: None,
            last: None,
            head: None,
            tail: Some((500, h)),
        };
        let mut cur = Probe {
            offset: 0,
            outer: 0,
            first: None,
            last: None,
            head: Some((816, 1316, next)),
            tail: None,
        };
        let hits = compare(&prev, &cur, 1);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].outer_increment);
        for bad in [
            (815, 1316, next),
            (816, 1316, Header { seq: 1, ..h }),
            (
                816,
                1316,
                Header {
                    pattern: [0; 5],
                    ..next
                },
            ),
        ] {
            cur.head = Some(bad);
            assert!(compare(&prev, &cur, 1).is_empty())
        }
    }
    #[test]
    fn incomplete_headers_never_qualify() {
        let mut header = [0; 20];
        header[0] = 16;
        header[18..].copy_from_slice(&[255, 208]);
        assert!(Header::read(&header).is_some());
        for stop in 0..20 {
            assert!(Header::read(&header[..stop]).is_none())
        }
        for i in [0, 12, 18, 19] {
            let mut bad = header;
            bad[i] ^= 1;
            assert!(Header::read(&bad).is_none())
        }
    }
}
