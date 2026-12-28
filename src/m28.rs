//! MCS 28 on the two pinned public recordings.
//! E349 / E380 / E407 / E408 structural checks only. Do not serialize field values or payloads.
use crate::{Frame, records::Record};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Evidence {
    pub budget: Budget,
    pub shared13: Option<BroadcastCheck>,
    pub blocks: Vec<Block>,
    pub links: Vec<Link>,
    pub split_trials: Vec<SplitTrial>,
    pub terminal_id: Option<String>,
    pub terminal_count: Option<usize>,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct BroadcastCheck {
    pub copies: usize,
    pub changed_from_previous_frame: Option<bool>,
}
/// Mutually exclusive areas. Fragments include any partial headers.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Budget {
    pub directory: usize,
    pub record_headers: usize,
    pub whole_headers: usize,
    pub whole_remainder: usize,
    pub fragments: usize,
    pub unclassified: usize,
    pub padding: usize,
}
impl Budget {
    pub fn total(&self) -> usize {
        self.directory
            + self.record_headers
            + self.whole_headers
            + self.whole_remainder
            + self.fragments
            + self.unclassified
            + self.padding
    }
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Segment {
    pub start: usize,
    pub length: usize,
    pub descriptor: Option<u16>,
    pub next_header_gap: Option<usize>,
    pub partial_start: bool,
    pub partial_end: bool,
    pub class: Option<usize>,
    pub label: Option<usize>,
    pub step: Option<bool>,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Block {
    pub aligned: Option<Aligned>,
    pub parts: Vec<Segment>,
    pub scanned_starts: Vec<usize>,
    pub shifted_hits: usize,
    pub local_label: Option<usize>,
    pub distinct_labels: usize,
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
    pub bilateral_header_match: Option<bool>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Header {
    raw: [u8; 20],
    pattern: [u8; 5],
    seq: u16,
}
impl Header {
    fn read(b: &[u8]) -> Option<Self> {
        if b.len() < 20 || b[0] != 16 || b[12] != 0 || b[18..20] != [255, 208] {
            return None;
        }
        Some(Self {
            raw: b[..20].try_into().ok()?,
            pattern: [b[10], b[11], b[14], b[15], b[16]],
            seq: u16::from_be_bytes([b[6], b[7]]),
        })
    }
    fn label(self) -> [u8; 2] {
        [self.raw[4], self.raw[5]]
    }
    fn predicts(self, target: Self, delta: i16) -> bool {
        let mut predicted = self.raw;
        predicted[6..8].copy_from_slice(&self.seq.wrapping_add_signed(delta).to_be_bytes());
        predicted == target.raw
    }
    fn follows(self, prior: Self) -> bool {
        self.pattern == prior.pattern && self.seq == prior.seq.wrapping_add(1)
    }
}
// Capture-local comparison data. Removed before returning a capture.
pub(crate) struct Probe {
    offset: usize,
    outer: u8,
    whole: Vec<Option<Header>>,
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

/// Search only inside the outer record. No child metadata, class, flag,
/// expected width, sequence filter or search stride enters this pass.
pub fn scan_headers(record: &[u8]) -> Vec<usize> {
    record
        .windows(20)
        .enumerate()
        .filter_map(|(i, w)| Header::read(w).map(|_| i))
        .collect()
}
/// LSB-first bit walk, separate from the two-octet reader in records.rs.
fn descriptor(record: &[u8], index: usize) -> Option<u16> {
    let start = 20 + 12 * index;
    let mut result = 0;
    for k in 0..12 {
        let pos = start + k;
        result |= u16::from((record.get(pos / 8)? >> (pos % 8)) & 1) << k;
    }
    Some(result)
}
impl Block {
    pub fn whole(&self) -> impl Iterator<Item = &Segment> {
        self.parts
            .iter()
            .filter(|s| !s.partial_start && !s.partial_end)
    }
    pub fn exact_gaps(&self) -> usize {
        self.whole()
            .filter(|s| s.next_header_gap == Some(s.length))
            .count()
    }
    pub fn measured_gaps(&self) -> usize {
        self.whole().filter(|s| s.next_header_gap.is_some()).count()
    }
    pub fn verified_descriptors(&self) -> usize {
        self.parts
            .iter()
            .enumerate()
            .filter(|(i, s)| {
                s.descriptor.is_some_and(|d| {
                    usize::from(d >> 1) == s.length && (d & 1 == 1) == (*i + 1 == self.parts.len())
                })
            })
            .count()
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SplitTrial {
    pub from_counter: u64,
    pub from_offset: usize,
    pub to_offset: usize,
    pub tail: usize,
    pub head: usize,
    pub next_whole: usize,
    pub sequence_and_key: bool,
    pub outer_increment: bool,
    pub bilateral: Option<bool>,
    pub length_free_match: bool,
    pub sum_matches_next: bool,
}
fn trial(a: &Probe, b: &Probe, prior: u64) -> Option<SplitTrial> {
    let (tail, left) = a.tail?;
    let (head, next_whole, right) = b.head?;
    let sequence_and_key = right.follows(left);
    let outer_increment = b.outer == a.outer.wrapping_add(1);
    let bilateral = a
        .last
        .map(|prev| prev.predicts(left, 1) && right.predicts(left, -1));
    let length_free_match = sequence_and_key && outer_increment && bilateral == Some(true);
    Some(SplitTrial {
        from_counter: prior,
        from_offset: a.offset,
        to_offset: b.offset,
        tail,
        head,
        next_whole,
        sequence_and_key,
        outer_increment,
        bilateral,
        length_free_match,
        sum_matches_next: tail + head == next_whole,
    })
}
/// Per-record structural comparison, not a decoder for the data after the
/// observed header. No bytes, fingerprints or segment identifiers exported.
#[derive(Debug, Serialize, Deserialize)]
pub struct Aligned {
    pub whole: usize,
    pub width: usize,
    pub changing_header_columns: Vec<usize>,
    pub first_change_excluding_counter: Option<usize>,
    pub constant_after_header: usize,
    pub common_zero_suffix: usize,
    pub transport_sync_runs: usize,
}
fn aligned(rows: &[&[u8]]) -> Option<Aligned> {
    let reference = *rows.first()?;
    let width = reference.len();
    if rows.len() < 2 || width <= 20 || rows.iter().any(|r| r.len() != width) {
        return None;
    }
    let equal = |i: usize| rows[1..].iter().all(|r| r[i] == reference[i]);
    let changing_header_columns = (0..20).filter(|&i| !equal(i)).collect();
    let first_change_excluding_counter = (0..width).find(|&i| !matches!(i, 6 | 7) && !equal(i));
    let constant_after_header = (20..width).filter(|&i| equal(i)).count();
    let common_zero_suffix = (20..width)
        .rev()
        .take_while(|&i| reference[i] == 0 && equal(i))
        .count();
    // Six 0x47 sync bytes at stride 188 anywhere within a whole segment.
    let transport_sync_runs = rows
        .iter()
        .filter(|row| {
            row.windows(5 * 188 + 1)
                .any(|w| (0..6).all(|i| w[i * 188] == 0x47))
        })
        .count();
    Some(Aligned {
        whole: rows.len(),
        width,
        changing_header_columns,
        first_change_excluding_counter,
        constant_after_header,
        common_zero_suffix,
        transport_sync_runs,
    })
}
pub(crate) fn inspect(
    records: &[Record],
    bytes: &[u8],
    directory: usize,
    padding: usize,
) -> (Evidence, Vec<Probe>) {
    let mut budget = Budget {
        directory,
        padding,
        ..Default::default()
    };
    let mut blocks = vec![];
    let mut probes = vec![];
    for r in records {
        if r.type_hex != "b8" || r.header_padding.unwrap_or(0) != 0 {
            budget.unclassified += r.stop - r.start;
            continue;
        }
        let record = &bytes[r.start..r.stop];
        let scanned_starts: Vec<_> = scan_headers(record)
            .into_iter()
            .map(|v| v + r.start)
            .collect();
        let shifted_hits = r
            .child_starts
            .iter()
            .filter(|&&pos| {
                scanned_starts
                    .iter()
                    .any(|&p| matches!(pos.abs_diff(p), 1 | 2))
            })
            .count();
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
        budget.record_headers += r.header_bytes;
        let distinct_labels = whole
            .iter()
            .flatten()
            .map(|h| h.label())
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        let parts = r
            .child_starts
            .iter()
            .zip(&r.child_lengths)
            .enumerate()
            .map(|(i, (&start, &length))| {
                let left = i == 0 && partial_start;
                let right = i + 1 == n && partial_end;
                if left || right {
                    budget.fragments += length
                } else if headers[i].is_some() {
                    budget.whole_headers += 20;
                    budget.whole_remainder += length - 20
                } else {
                    budget.unclassified += length
                }
                let step = if i > lo && i < hi {
                    headers[i - 1].zip(headers[i]).map(|(a, b)| b.follows(a))
                } else {
                    None
                };
                let next_header_gap = scanned_starts
                    .binary_search(&start)
                    .ok()
                    .and_then(|pos| scanned_starts.get(pos + 1))
                    .map(|next| next - start);
                Segment {
                    descriptor: descriptor(record, i),
                    next_header_gap,
                    start,
                    length,
                    partial_start: left,
                    partial_end: right,
                    class: None,
                    label: None,
                    step,
                }
            })
            .collect();
        let aligned =
            if patterns.len() == 1 && distinct_labels == 1 && whole.iter().all(Option::is_some) {
                let rows: Vec<_> = (lo..hi)
                    .map(|i| {
                        let off = r.child_starts[i];
                        &bytes[off..off + r.child_lengths[i]]
                    })
                    .collect();
                aligned(&rows)
            } else {
                None
            };
        blocks.push(Block {
            aligned,
            scanned_starts,
            shifted_hits,
            parts,
            local_label: None,
            distinct_labels,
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
            whole: whole.to_vec(),
            first: whole.first().copied().flatten(),
            last: whole.last().copied().flatten(),
            head,
            tail,
        });
    }
    (
        Evidence {
            budget,
            shared13: None,
            blocks,
            links: vec![],
            split_trials: vec![],
            terminal_id: None,
            terminal_count: None,
        },
        probes,
    )
}
fn compare(a: &Probe, b: &Probe, prior: u64) -> Vec<Link> {
    let mut links = vec![];
    let mut add = |split_lengths, bilateral_header_match| {
        links.push(Link {
            bilateral_header_match,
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
        let check = a
            .last
            .map(|prev| prev.predicts(left, 1) && right.predicts(left, -1));
        add(Some([tail, head]), check)
    }
    if let (Some(left), Some(right)) = (a.last, b.first)
        && right.follows(left)
    {
        add(None, None)
    }
    links
}
pub(crate) fn finish<'a>(frames: impl Iterator<Item = &'a mut Frame>) {
    let mut previous: Vec<(u64, u64, u16, Probe)> = vec![];
    let mut classes = std::collections::BTreeMap::new();
    let mut labels = std::collections::BTreeMap::new();
    let mut previous_shared = None;
    for frame in frames {
        let t = &frame.ofdm.clock;
        let shared = frame
            .control
            .control_span
            .as_ref()
            .and_then(|s| s.optional)
            .and_then(|entries| {
                let value = entries[0].1 >> 3;
                entries.iter().all(|e| e.1 >> 3 == value).then_some(value)
            });
        let change = previous_shared.and_then(|(epoch, n, sat, value)| {
            (epoch == t.anchor_gps_s && t.counter.checked_sub(n) == Some(1) && sat == frame.id)
                .then(|| shared.map(|v| v != value))
                .flatten()
        });
        previous_shared = shared.map(|v| (t.anchor_gps_s, t.counter, frame.id, v));
        for a in &mut frame.ofdm.allocations {
            let probes = std::mem::take(&mut a.layout.comparisons);
            let Some(report) = &mut a.layout.m28 else {
                continue;
            };
            report.shared13 = shared.map(|_| BroadcastCheck {
                copies: 4,
                changed_from_previous_frame: change,
            });
            for (block, b) in report.blocks.iter_mut().zip(probes) {
                for (part, h) in block
                    .parts
                    .iter_mut()
                    .filter(|p| !p.partial_start && !p.partial_end)
                    .zip(&b.whole)
                {
                    if let Some(h) = h {
                        let id = classes.len() + 1;
                        part.class = Some(*classes.entry(h.pattern).or_insert(id));
                        let tag = labels.len() + 1;
                        part.label = Some(*labels.entry(h.label()).or_insert(tag));
                        if block.matching_headers == b.whole.len() {
                            if block.distinct_patterns == 1 {
                                block.local_class = part.class
                            }
                            if block.distinct_labels == 1 {
                                block.local_label = part.label
                            }
                        }
                    }
                }
                for (epoch, n, sat, p) in &previous {
                    if t.anchor_gps_s == *epoch
                        && frame.id == *sat
                        && *n < t.counter
                        && let Some(test) = trial(p, &b, *n)
                    {
                        report.split_trials.push(test);
                    }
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

/// Read-only projection produced by examples/m28_archive.rs.
#[derive(Serialize, Deserialize)]
pub struct History {
    pub legacy: Legacy,
    pub qin: Qin,
    pub sha256: [String; 8],
}
#[derive(Serialize, Deserialize)]
pub struct Legacy {
    pub allocations: usize,
    pub bilateral: usize,
    pub changes: usize,
    pub shared13_distinct: usize,
    pub whole: usize,
    /// C group, T group, byte length, number of whole segments.
    pub histogram: Vec<[usize; 4]>,
    /// [lag, equal, pairs] and [L from, L to, equal].
    pub lag_equal: Vec<[usize; 3]>,
    pub m28_equal: Vec<[usize; 3]>,
}
#[derive(Serialize, Deserialize)]
pub struct Qin {
    pub rows: Vec<AllocationRow>,
    pub full: usize,
    pub eligible: usize,
    pub gap_histogram: Vec<[usize; 2]>,
    pub gap_exceptions: Vec<[usize; 3]>,
    pub headers: usize,
    pub steps: usize,
    /// [source archive frame, target archive frame, broadcast counter delta].
    pub links: Vec<[usize; 3]>,
}
#[derive(Serialize, Deserialize)]
pub struct AllocationRow {
    pub frame: usize,
    pub start: usize,
    pub stop: usize,
    pub words: usize,
    pub directory: usize,
    pub records: usize,
    pub padding: usize,
    pub interior: Option<usize>,
}
impl Qin {
    pub fn words(&self) -> usize {
        self.rows.iter().map(|r| r.words).sum()
    }
    pub fn lag4(&self) -> usize {
        self.links.iter().filter(|p| p[2] == 4).count()
    }
}
pub fn history() -> &'static History {
    static DATA: std::sync::OnceLock<History> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/m28-history.json"))
            .expect("versioned E350 projection")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aligned_control_separates_fixed_bytes_from_counter_and_tail() {
        let mut a = [0; 1316];
        for i in 0..6 {
            a[9 + 188 * i] = 0x47;
        }
        let mut b = a;
        b[7] = 1;
        b[22] = 2;
        b[1311] = 7;
        b[9 + 188 * 3] = 5;
        let stats = aligned(&[&a, &b]).unwrap();
        assert_eq!(stats.changing_header_columns, [7]);
        assert_eq!(stats.first_change_excluding_counter, Some(22));
        assert_eq!(stats.constant_after_header, 1293);
        assert_eq!(stats.common_zero_suffix, 4);
        assert_eq!(stats.transport_sync_runs, 1);
        assert!(aligned(&[&a]).is_none());
        assert!(aligned(&[&a, &b[..40]]).is_none());
    }
    #[test]
    fn scan_is_not_locked_to_one_width_or_stride() {
        let mut data = vec![0u8; 391];
        for x in [7, 87, 195, 371] {
            data[x] = 16;
            data[x + 18..x + 20].copy_from_slice(&[255, 208]);
        }
        assert_eq!(scan_headers(&data), [7, 87, 195, 371]);
        // Damage a marker: keep the observed longer gap, never insert a missing header.
        data[87] = 0;
        assert_eq!(scan_headers(&data), [7, 195, 371]);
        assert_eq!(scan_headers(&data[..390]), [7, 195]);
    }
    #[test]
    fn match_before_consulting_lengths() {
        let header = |seq: u16| {
            let mut raw = [0; 20];
            raw[0] = 16;
            raw[6..8].copy_from_slice(&seq.to_be_bytes());
            raw[18..].copy_from_slice(&[255, 208]);
            Header::read(&raw).unwrap()
        };
        let a = Probe {
            offset: 0,
            outer: 255,
            whole: vec![],
            first: None,
            last: Some(header(65534)),
            head: None,
            tail: Some((37, header(65535))),
        };
        let mut b = Probe {
            offset: 0,
            outer: 0,
            whole: vec![],
            first: None,
            last: None,
            head: Some((88, 204, header(0))),
            tail: None,
        };
        let t = trial(&a, &b, 7).unwrap();
        assert!(t.length_free_match && !t.sum_matches_next);
        assert!(compare(&a, &b, 7).is_empty());
        b.head = Some((167, 204, header(1)));
        let t = trial(&a, &b, 7).unwrap();
        assert!(!t.length_free_match && t.sum_matches_next);
    }
    #[test]
    fn controls_require_length_pattern_and_order() {
        let h = Header {
            raw: [0; 20],
            pattern: [1; 5],
            seq: 65535,
        };
        let next = Header { seq: 0, ..h };
        let prev = Probe {
            offset: 0,
            whole: vec![],
            outer: 255,
            first: None,
            last: None,
            head: None,
            tail: Some((500, h)),
        };
        let mut cur = Probe {
            offset: 0,
            whole: vec![],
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
    fn changing_a_label_does_not_force_a_new_class_or_a_sequence_gap() {
        let mut data = [0; 40];
        for (i, head) in data.chunks_mut(20).enumerate() {
            head[0] = 16;
            head[4] = i as u8;
            head[6..8].copy_from_slice(&[u16::MAX, 0][i].to_be_bytes());
            head[18..].copy_from_slice(&[255, 208]);
        }
        let a = Header::read(&data[..20]).unwrap();
        let b = Header::read(&data[20..]).unwrap();
        assert_ne!(a.label(), b.label());
        assert!(b.follows(a));
        assert!(!a.predicts(b, 1));
        data[24] = 0;
        let b = Header::read(&data[20..]).unwrap();
        assert!(a.predicts(b, 1) && b.predicts(a, -1));
        let r = Record {
            start: 0,
            stop: 40,
            type_hex: "b8".into(),
            header_bytes: 0,
            first_length_low_nibble: 0,
            child_lengths: vec![20, 20],
            child_starts: vec![0, 20],
            header_padding: None,
        };
        data[24] = 1;
        let (report, _) = inspect(&[r], &data, 0, 0);
        assert_eq!(report.blocks[0].distinct_labels, 2);
        assert_eq!(report.blocks[0].distinct_patterns, 1);
        assert_eq!(report.blocks[0].adjacent_steps, 1);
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
