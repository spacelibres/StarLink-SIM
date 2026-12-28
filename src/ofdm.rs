//! Physical-layer diagnostics for the two pinned recordings. No application data.
use anyhow::{Context, Result, ensure};
use leosop::{
    code5::{bits_u64, header::parse_header},
    receiver::frontend,
};
use rustfft::num_complex::Complex64 as C;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, fs, path::Path};
pub const STRIDE: usize = 1004;
pub const TABLE_SHA: &str = "e6b4b10c106c00cabf9d246286eb2f38fb1d58a01c7b47bb61470697162939fe";
pub const GRAPH_SHA: &str = "e874fd3dc2e29aace8a01dac2394ffeb1cc7b6bf890f9dbfdf174cc66c006e09";
#[derive(Deserialize)]
struct Table {
    formats: Vec<Format>,
}
#[derive(Deserialize)]
struct Format {
    mcs: usize,
    resources_per_unit: usize,
    #[serde(rename = "N")]
    n: usize,
    #[serde(rename = "K")]
    k: usize,
    #[serde(rename = "H_sha256")]
    hash: String,
}
#[derive(Deserialize)]
struct Graph {
    #[serde(rename = "N")]
    n: usize,
    #[serde(rename = "K")]
    k: usize,
    #[serde(rename = "H_support_0based")]
    rows: Vec<Vec<usize>>,
}
pub struct Models {
    table: Table,
    graphs: HashMap<String, Graph>,
}
impl Models {
    pub fn load(root: &Path) -> Result<Self> {
        let checked = |file: &str, sha: &str| -> Result<Vec<u8>> {
            let data = fs::read(root.join(file)).with_context(|| format!("missing {file}"))?;
            ensure!(
                format!("{:x}", Sha256::digest(&data)) == sha,
                "wrong SHA-256 for {file}"
            );
            Ok(data)
        };
        let table: Table = serde_json::from_slice(&checked("ar4ja_observed_mcs.json", TABLE_SHA)?)?;
        let graphs: HashMap<String, Graph> =
            serde_json::from_slice(&checked("ar4ja_effective_rows.json", GRAPH_SHA)?)?;
        for f in &table.formats {
            let g = graphs.get(&f.hash).context("no parity graph")?;
            ensure!(
                g.n == f.n
                    && g.k == f.k
                    && g.rows.len() == f.n - f.k
                    && g.rows
                        .iter()
                        .all(|row| row.len() > 1 && row.iter().all(|&j| j < f.n)),
                "model shape"
            );
        }
        Ok(Self { table, graphs })
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Clock {
    pub counter: u64,
    pub correction_ticks_540mhz: u64,
    pub anchor_gps_s: u64,
    pub residual_27ths_ns: i64,
    pub length_selector: u8,
    pub record_bytes: Option<usize>,
    pub countdown: Option<u8>,
    pub groups: Option<u8>,
    pub after_ground: Option<AfterGround>,
}

/// Candidate fields in the 69-byte common suffix of the observed 00 layouts.
/// Do not infer beam, cell or user identifiers from any of these values.
#[derive(Debug, Serialize, Deserialize)]
pub struct AfterGround {
    pub adjacent_byte: u8,
    pub timing_word: u16,
    pub slot_nibbles: [u8; 14],
}
impl AfterGround {
    pub fn read(record: &[u8]) -> Option<Self> {
        if !matches!(record.len(), 135 | 163) || record[0] != 0 {
            return None;
        }
        let tail = &record[record.len() - 36..];
        Some(Self {
            adjacent_byte: tail[0],
            timing_word: u16::from_le_bytes([tail[1], tail[2]]),
            slot_nibbles: std::array::from_fn(|i| (tail[3 + i / 2] >> (4 * (i % 2))) & 15),
        })
    }
    pub fn digits(&self) -> String {
        self.slot_nibbles
            .iter()
            .map(|&x| char::from(b"0123456789ABCDEF"[(x & 15) as usize]))
            .collect()
    }
    /// E138/E139 test only whole future groups before the countdown boundary.
    /// Skip reloads, inactive words, malformed groups and unsupported periods.
    pub fn candidate(&self, delta: usize) -> Option<bool> {
        let k = usize::from((self.timing_word >> 1) & 63);
        if !(1..53).contains(&k)
            || usize::from(self.timing_word) != 2 * k + 512 * k.div_ceil(8)
            || !(4..56).contains(&delta)
            || (delta | 3) >= k
        {
            return None;
        }
        let nibble = self.slot_nibbles[delta / 4];
        (nibble <= 15 && nibble.count_ones() <= 1).then_some(nibble & (1 << (delta % 4)) != 0)
    }
}
pub fn clock(msg: &[u8], len: Option<usize>) -> Result<Clock> {
    let get = |i, n| bits_u64(msg, i, n).context("short timing record");
    let counter = get(421, 14)?;
    let correction_ticks_540mhz = get(453, 23)?;
    let anchor = get(485, 35)?;
    let anchor_gps_s = anchor / 2;
    ensure!(
        counter < 11250 && anchor % 2 == 1 && anchor_gps_s % 15 == 0,
        "invalid 15s clock fields"
    );
    let nanos = get(380, 30)?;
    ensure!(nanos < 1_000_000_000, "invalid fractional second");
    let delta = (get(348, 32)? as i128 - anchor_gps_s as i128) * 1_000_000_000 + nanos as i128;
    let ticks = counter as i64 * 720000 + 4719600 - correction_ticks_540mhz as i64;
    let residual_27ths_ns =
        i64::try_from(delta * 27 - i128::from(ticks) * 50).context("clock overflow")?;
    ensure!(
        len.is_none_or(|n| (35..=msg.len()).contains(&n)),
        "invalid record length"
    );
    let timing = len.map(|n| 8 * (n - 35));
    Ok(Clock {
        counter,
        correction_ticks_540mhz,
        anchor_gps_s,
        residual_27ths_ns,
        length_selector: get(520, 8)? as u8,
        record_bytes: len,
        countdown: timing.map(|i| get(i + 1, 6)).transpose()?.map(|x| x as u8),
        groups: timing.map(|i| get(i + 9, 3)).transpose()?.map(|x| x as u8),
        after_ground: len.and_then(|n| AfterGround::read(&msg[..n])),
    })
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Allocation {
    pub mcs: usize,
    pub modulation: String,
    pub words: usize,
    pub start: usize,
    pub stop: usize,
    pub resources_per_word: usize,
    pub coded_bits: usize,
    pub systematic_bits: usize,
    pub layout: crate::records::Layout,
    pub checks: Vec<Check>,
    pub points: Vec<[f32; 2]>,
    pub nearest_rms: Option<f64>,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Check {
    pub hard_failed: usize,
    pub first_attempt: Option<Box<Check>>,
    pub final_failed: usize,
    pub iterations: usize,
    pub corrected_bits: usize,
    pub shifted_failed: usize,
    pub codeword_sha256: Option<String>,
}
impl Allocation {
    pub fn passed(&self) -> usize {
        self.checks
            .iter()
            .filter(|c| c.codeword_sha256.is_some())
            .count()
    }
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Physical {
    pub h1: Vec<String>,
    pub h2: Vec<String>,
    pub h2_start: usize,
    pub h2_end: usize,
    pub crc8_both: bool,
    pub resources: usize,
    pub unassigned: usize,
    pub tail_db_re_h1: Option<f64>,
    pub clock: Clock,
    pub allocations: Vec<Allocation>,
}
fn words_hex(words: &[u32]) -> Vec<String> {
    words.iter().map(|v| format!("0x{v:08X}")).collect()
}
fn descriptors(words: &[u32]) -> Result<Vec<(usize, usize)>> {
    let hex = words_hex(words).join(" ").replace("0x", "");
    let h = parse_header(&hex)?;
    ensure!(
        h.crc_ok
            && h.blocks as usize == words.len()
            && h.second_header_role == 1
            && words[0] >> 24 == 0x34,
        "H2 CRC8 or role"
    );
    ensure!(
        h.entry_count > 0 && 16 + 20 * h.entry_count as usize + 8 <= 32 * words.len(),
        "H2 descriptor bounds"
    );
    let field = |i: usize, n: usize| {
        (0..n).fold(0usize, |v, k| {
            v | ((((words[(i + k) / 32] >> (31 - (i + k) % 32)) & 1) as usize) << k)
        })
    };
    (0..h.entry_count as usize)
        .map(|i| {
            let j = 16 + i * 20;
            let (m, q) = (field(j, 8), field(j + 8, 12));
            ensure!(q > 0, "zero-length allocation");
            Ok((m, q))
        })
        .collect()
}

// Labels follow the recorded E016/E017/E018/E030 conventions, MSB per symbol.
fn alphabet(mcs: usize, b: usize) -> (String, Vec<C>) {
    let mut a = vec![C::default(); 1 << b];
    match b {
        1 => {
            a[0].re = 1.;
            a[1].re = -1.;
        }
        2 => {
            for i in 0..4 {
                let label = [3, 1, 0, 2][i] ^ if mcs == 21 { 3 } else { 0 };
                a[label] = C::from_polar(1., std::f64::consts::FRAC_PI_4 * (1 + 2 * i) as f64);
            }
        }
        3 => {
            for (i, k) in [0, 2, 5, 7, 8, 10, 13, 15].into_iter().enumerate() {
                let label = [1, 5, 4, 7, 0, 6, 2, 3][i] ^ if mcs == 27 { 0 } else { 7 };
                a[label] =
                    C::new((3 - 2 * (k / 4)) as f64, (3 - 2 * (k % 4)) as f64) / 10f64.sqrt();
            }
        }
        4 => {
            for i in 0..4 {
                for q in 0..4 {
                    let (p, r) = ([0, 1, 3, 2][i], [0, 1, 3, 2][q]);
                    let label = (p >> 1) * 8 + (r >> 1) * 4 + (p & 1) * 2 + (r & 1);
                    a[label] = C::new(3. - 2. * i as f64, 3. - 2. * q as f64) / 10f64.sqrt();
                }
            }
        }
        5 => {
            let labels = [
                24, 26, 10, 8, 25, 29, 28, 12, 13, 9, 27, 31, 30, 14, 15, 11, 19, 23, 22, 6, 7, 3,
                17, 21, 20, 4, 5, 1, 16, 18, 2, 0,
            ];
            let mut it = labels.into_iter();
            for q in [-5i32, -3, -1, 1, 3, 5] {
                for i in [-5i32, -3, -1, 1, 3, 5] {
                    if q.abs() != 5 || i.abs() != 5 {
                        a[it.next().unwrap()] = C::new(i as f64, q as f64) / 20f64.sqrt();
                    }
                }
            }
        }
        _ => unreachable!(),
    }
    (
        ["", "BPSK", "QPSK", "8-point", "16QAM", "Cross32"][b].into(),
        a,
    )
}
fn nearest(y: C, points: &[C]) -> C {
    let mut min = f64::INFINITY;
    let mut best = points[0];
    for &z in points {
        let d = (z - y).norm_sqr();
        if d < min {
            min = d;
            best = z;
        }
    }
    best
}

// Estimate gain only on the opposite parity of the other coordinate.
fn crossfit(x: &mut [C], start: usize, a: &[C], freq: bool) {
    let key = |j: usize| {
        let k = j + start;
        let (s, f) = (k / STRIDE, k % STRIDE);
        if freq { 2 * f + s % 2 } else { 2 * s + f % 2 }
    };
    let mut sums = vec![(C::default(), 0., 0usize); 2 * STRIDE];
    for (j, &y) in x.iter().enumerate() {
        let z = nearest(y, a);
        let entry = &mut sums[key(j)];
        entry.0 += y * z.conj();
        entry.1 += z.norm_sqr();
        entry.2 += 1;
    }
    for (j, y) in x.iter_mut().enumerate() {
        let (v, p, n) = sums[key(j) ^ 1];
        if n >= 10 && v.norm() > p * 0.35 {
            *y *= p / v;
        }
    }
}
fn metrics(x: &[C], a: &[C], b: usize, n: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(x.len() * b);
    for &y in x {
        let mut d = [f32::INFINITY; 32];
        for (i, &p) in a.iter().enumerate() {
            d[i] = (p - y).norm_sqr() as f32;
        }
        for lane in (0..b).rev() {
            let mut best = [f32::INFINITY; 2];
            for (i, &v) in d[..a.len()].iter().enumerate() {
                let k = (i >> lane) & 1;
                best[k] = best[k].min(v);
            }
            out.push(((best[1] - best[0]) / 0.03).clamp(-50., 50.))
        }
    }
    out.truncate(n);
    out
}
impl Graph {
    fn syndrome(&self, bits: &[u8]) -> usize {
        self.rows
            .iter()
            .filter(|row| row.iter().fold(0u8, |v, &j| v ^ bits[j]) != 0)
            .count()
    }
    // Flooding normalized min-sum on the fixed transmitted-bit graph.
    fn check(&self, llr: Vec<f32>) -> (Check, Vec<u8>) {
        let mut bits: Vec<u8> = llr.iter().map(|&x| u8::from(x < 0.)).collect();
        let original = bits.clone();
        let hard_failed = self.syndrome(&bits);
        let mut failed = hard_failed;
        let mut iterations = 0;
        if failed > 0 {
            let mut messages = vec![0f32; self.rows.iter().map(Vec::len).sum()];
            let mut post = llr.clone();
            let mut next = llr.clone();
            while failed > 0 && iterations < 30 {
                iterations += 1;
                next.copy_from_slice(&llr);
                let mut offset = 0;
                for row in &self.rows {
                    let mut min = f32::INFINITY;
                    let mut second = min;
                    let mut sign = 1.;
                    let msg = &mut messages[offset..offset + row.len()];
                    for (&j, m) in row.iter().zip(msg.iter_mut()) {
                        let v = post[j] - *m;
                        *m = v;
                        if v < 0. {
                            sign = -sign;
                        }
                        let s = v.abs();
                        if s < min {
                            second = min;
                            min = s;
                        } else {
                            second = second.min(s)
                        }
                    }
                    for (&j, m) in row.iter().zip(msg.iter_mut()) {
                        let mag = if m.abs() == min { second } else { min };
                        *m = if *m < 0. { -sign } else { sign } * 0.8 * mag.min(50.);
                        next[j] += *m;
                    }
                    offset += row.len();
                }
                std::mem::swap(&mut post, &mut next);
                for (v, &p) in bits.iter_mut().zip(&post) {
                    *v = u8::from(p < 0.)
                }
                failed = self.syndrome(&bits);
            }
        }
        let corrected_bits = bits.iter().zip(original).filter(|(a, b)| **a != *b).count();
        let hash = if failed == 0 {
            let bytes: Vec<u8> = bits
                .as_chunks::<8>()
                .0
                .iter()
                .map(|chunk| chunk.iter().fold(0u8, |acc, &b| (acc >> 1) | (b << 7)))
                .collect();
            Some(format!("{:x}", Sha256::digest(bytes)))
        } else {
            None
        };
        bits.rotate_left(1);
        let shifted_failed = self.syndrome(&bits);
        bits.rotate_right(1);
        (
            Check {
                first_attempt: None,
                hard_failed,
                final_failed: failed,
                iterations,
                corrected_bits,
                shifted_failed,
                codeword_sha256: hash,
            },
            if failed == 0 { bits } else { vec![] },
        )
    }
}
pub fn decode(
    model: &Models,
    h: &frontend::H1Result,
    words: &[u32],
    gain: &[C],
    clock: Clock,
) -> Result<Physical> {
    ensure!(
        h.header.crc_ok
            && h.header.mcs == 5
            && h.header.second_header_role == 0
            && h.header.blocks == 2
            && h.header.entry_count == 1,
        "invalid H1"
    );
    let h2_start = 228 + h.header.quantity as usize * 2048;
    let h2_end = h2_start + 114 * words.len();
    let resources = 300 * STRIDE;
    let observed = h.normalized.len();
    ensure!(
        observed <= resources && observed >= h2_end && gain.len() == STRIDE,
        "unexpected OFDM grid"
    );
    let mut start = h2_end;
    let mut allocations = vec![];
    for (mcs, count) in descriptors(words)? {
        let f = model
            .table
            .formats
            .iter()
            .find(|f| f.mcs == mcs)
            .context("unknown MCS")?;
        let width = f.resources_per_unit;
        let stop = start + width * count;
        ensure!(stop <= resources, "H2 outside OFDM grid");
        let b = f.n.div_ceil(width);
        let (modulation, a) = alphabet(mcs, b);
        let mut x = (start..stop.min(observed))
            .map(|k| h.normalized[k] / gain[k % STRIDE])
            .collect::<Vec<_>>();
        ensure!(x.iter().all(|v| v.is_finite()), "nonfinite resource");
        if b >= 3 {
            crossfit(&mut x, start, &a, true);
            crossfit(&mut x, start, &a, false);
        }
        let g = &model.graphs[&f.hash];
        let (mut checks, mut decisions): (Vec<_>, Vec<_>) = x
            .chunks_exact(width)
            .map(|chunk| g.check(metrics(chunk, &a, b, f.n)))
            .unzip();
        // If a word fails, estimate the residual per-carrier response from
        // other parity-verified words only. Ignore partial symbols at the tail.
        if b >= 3 && checks.iter().any(|c| c.final_failed > 0) {
            let mut training = vec![(C::default(), 0., 0usize); STRIDE];
            for (i, check) in decisions.iter().enumerate() {
                for (j, bits) in check.chunks_exact(b).enumerate() {
                    let r = i * width + j;
                    let z = a[bits.iter().fold(0usize, |k, &v| 2 * k + v as usize)];
                    let entry = &mut training[(start + r) % STRIDE];
                    entry.0 += x[r] * z.conj();
                    entry.1 += z.norm_sqr();
                    entry.2 += 1;
                }
            }
            for (i, check) in checks.iter_mut().enumerate() {
                if check.final_failed == 0 {
                    continue;
                }
                let mut trial = x[i * width..(i + 1) * width].to_vec();
                for (j, y) in trial.iter_mut().enumerate() {
                    let (v, p, n) = training[(start + i * width + j) % STRIDE];
                    if n >= 10 && v.norm() > 0.35 * p {
                        *y *= p / v;
                    }
                }
                let (retry, corrected) = g.check(metrics(&trial, &a, b, f.n));
                x[i * width..(i + 1) * width].copy_from_slice(&trial);
                decisions[i] = corrected;
                let first = std::mem::replace(check, retry);
                check.first_attempt = Some(Box::new(first));
            }
        }
        let nearest_rms = (!x.is_empty()).then(|| {
            (x.iter()
                .map(|&y| (y - nearest(y, &a)).norm_sqr())
                .sum::<f64>()
                / x.len() as f64)
                .sqrt()
        });
        let points = (0..x.len().min(256))
            .map(|i| {
                let z = x[i * x.len() / 256];
                [z.re as f32, z.im as f32]
            })
            .collect();

        allocations.push(Allocation {
            layout: crate::records::allocation(
                mcs,
                &decisions,
                count,
                f.k,
                g.rows.iter().all(|row| row.len() % 2 == 0),
            ),
            mcs,
            modulation,
            words: count,
            start,
            stop,
            resources_per_word: width,
            coded_bits: f.n,
            systematic_bits: f.k,
            checks,
            points,
            nearest_rms,
        });
        start = stop;
    }
    // Apply the same H1 reference gain on both intervals. No hypothesis
    // about whether the remaining resources carry information.
    let mean = |lo: usize, hi: usize| {
        (lo..hi)
            .map(|j| (h.normalized[j] / gain[j % STRIDE]).norm_sqr())
            .sum::<f64>()
            / (hi - lo) as f64
    };
    let tail_db_re_h1 = if start < resources && observed == resources {
        let ratio = mean(start, resources) / mean(228, h2_start);
        ensure!(ratio.is_finite() && ratio > 0., "invalid residual power");
        Some(10. * ratio.log10())
    } else {
        None
    };
    Ok(Physical {
        tail_db_re_h1,
        h1: words_hex(&h.words),
        h2: words_hex(words),
        h2_start,
        h2_end,
        crc8_both: true,
        resources,
        unassigned: resources - start,
        clock,
        allocations,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cross_word_fields() {
        let words = [0x342A9C80, 0x042E4062, 0x900E2800, 0xAAD8000D];
        assert_eq!(
            descriptors(&words).unwrap(),
            [(57, 1), (66, 39), (70, 9), (71, 1), (85, 27)]
        );
        for bit in 0..128 {
            let mut wrong = words;
            wrong[bit / 32] ^= 1 << (bit % 32);
            assert!(descriptors(&wrong).is_err());
        }
    }
    #[test]
    fn short_clock_records_are_rejected() {
        for n in 0..66 {
            assert!(clock(&vec![0; n], Some(n)).is_err());
        }
    }
    #[test]
    fn all_labels() {
        for b in 1..=5 {
            let (_, a) = alphabet(21, b);
            let m = metrics(&a, &a, b, a.len() * b);
            for (j, chunk) in m.chunks_exact(b).enumerate() {
                assert_eq!(
                    j,
                    chunk
                        .iter()
                        .fold(0usize, |z, &v| z * 2 + usize::from(v < 0.))
                );
            }
        }
    }
}
