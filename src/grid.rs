//! Liu et al., arXiv:2610.29387v2, §§II, IV-C and Appendix A.
//! The grid uses a single complex H1 gain. Never use decoder decisions as IQ.
use crate::{
    Frame,
    ofdm::{Physical, STRIDE},
};
use anyhow::{Result, ensure};
use leosop::{code5::viterbi, receiver::frontend::H1Result};
use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_1_SQRT_2, LN_2};
pub const SIZE: usize = 300 * STRIDE;
pub const SCALES: [f64; 3] = [0.01, 0.02, 0.04];
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Coord {
    pub s: usize,
    pub q: usize,
    pub k: i32,
}
pub fn coord(r: usize) -> Coord {
    assert!(r < SIZE);
    let q = r % STRIDE;
    let k = q as i32 - 512
        + match q {
            0..16 => 0,
            16..502 => 8,
            502..988 => 12,
            _ => 20,
        };
    Coord {
        s: 2 + r / STRIDE,
        q,
        k,
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    Pilot,
    Null,
    Data(usize),
}
pub fn cell(s: usize, k: i32) -> Cell {
    assert!((2..=301).contains(&s) && (-512..512).contains(&k));
    let removed = match k {
        -496..=-489 | 488..=495 => return Cell::Pilot,
        -2..=1 => return Cell::Null,
        ..=-497 => 0,
        -488..=-3 => 8,
        2..=487 => 12,
        _ => 20,
    };
    Cell::Data((s - 2) * STRIDE + (k + 512 - removed) as usize)
}
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    H1,
    Control,
    H2,
    Allocation(usize),
    Suffix,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Region {
    pub kind: Kind,
    pub start: usize,
    pub stop: usize,
    pub first: Coord,
    pub last: Coord,
    pub observed: usize,
    pub reference_rms: Option<f64>,
    pub mean_iq: Option<[f64; 2]>,
}
impl Region {
    pub fn samples<'a>(&self, iq: &'a [[f32; 2]]) -> impl Iterator<Item = &'a [f32; 2]> {
        let n = self.observed.min(4000);
        (0..n).map(move |i| &iq[self.start + i * (self.observed - 1) / (n - 1).max(1)])
    }
    pub fn label(&self, p: &Physical) -> String {
        match self.kind {
            Kind::H1 => "H1".into(),
            Kind::H2 => "H2".into(),
            Kind::Control => "M5".into(),
            Kind::Allocation(i) => format!("M{}", p.allocations[i].mcs),
            Kind::Suffix => "REF?".into(),
        }
    }
    pub fn width(&self, p: &Physical) -> Option<usize> {
        match self.kind {
            Kind::H1 | Kind::H2 => Some(114),
            Kind::Control => Some(2048),
            Kind::Allocation(i) => Some(p.allocations[i].resources_per_word),
            Kind::Suffix => None,
        }
    }
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Grid {
    pub observed: usize,
    pub regions: Vec<Region>,
    pub descriptor_end: usize,
    pub periodic: Option<Periodic>,
    pub signal_ends: Option<[usize; 3]>,
    #[serde(skip)]
    pub iq: Vec<[f32; 2]>,
}
impl Grid {
    pub fn region(&self, r: usize) -> usize {
        self.regions.partition_point(|v| v.stop <= r)
    }
    pub fn build(h: &H1Result, p: &Physical, ut: bool) -> Result<Self> {
        let mut signs = vec![];
        for word in h.words {
            let bits = (0..32)
                .rev()
                .map(|j| ((word >> j) & 1) as u8)
                .collect::<Vec<_>>();
            signs.extend(
                viterbi::encode(&bits)
                    .into_iter()
                    .map(|b| 1. - 2. * b as f64),
            );
        }
        ensure!(
            signs.len() == 228 && h.normalized.len() >= p.h2_end,
            "incomplete headers"
        );
        let gain = h.normalized[..228]
            .iter()
            .zip(signs)
            .map(|(z, b)| z * b)
            .sum::<rustfft::num_complex::Complex64>()
            / 228.;
        ensure!(gain.norm() > 0.1, "weak H1 gain");
        let iq = h
            .normalized
            .iter()
            .map(|v| {
                let z = *v / gain;
                [z.re as f32, z.im as f32]
            })
            .collect::<Vec<_>>();
        ensure!(iq.iter().flatten().all(|v| v.is_finite()), "nonfinite grid");
        let observed = iq.len();
        let signal_ends =
            (!ut && observed == SIZE).then(|| endpoints(&iq[p.h2_end..]).map(|i| i + p.h2_end));
        let periodic = if ut && observed == SIZE {
            periodic_tail(&iq, p.h2_end)
        } else {
            None
        };
        let descriptor_end = SIZE - p.unassigned;
        let mut regions = vec![];
        let mut start = 0;
        let mut add = |kind, stop: usize| {
            let n = stop.min(observed).saturating_sub(start);
            let mut sum = [0.; 2];
            let mut err = 0.;
            for (i, &[x, y]) in iq.iter().skip(start).take(n).enumerate() {
                sum[0] += x as f64;
                sum[1] += y as f64;
                let (u, v) = if ut {
                    (template(i + start, descriptor_end), 0.)
                } else {
                    (FRAC_1_SQRT_2, FRAC_1_SQRT_2)
                };
                err += (x as f64 - u).powi(2) + (y as f64 - v).powi(2);
            }
            regions.push(Region {
                kind,
                start,
                stop,
                first: coord(start),
                last: coord(stop - 1),
                observed: n,
                mean_iq: (n > 0).then(|| sum.map(|v| v / n as f64)),
                reference_rms: (n > 0 && kind == Kind::Suffix).then(|| (err / n as f64).sqrt()),
            });
            start = stop;
        };
        add(Kind::H1, 228);
        add(Kind::Control, p.h2_start);
        add(Kind::H2, p.h2_end);
        for (i, a) in p.allocations.iter().enumerate() {
            add(Kind::Allocation(i), a.stop);
        }
        if descriptor_end < SIZE {
            add(Kind::Suffix, SIZE);
        }
        Ok(Self {
            observed,
            regions,
            descriptor_end,
            signal_ends,
            periodic,
            iq,
        })
    }
}
pub fn pack<'a>(frames: impl Iterator<Item = &'a Frame>) -> Vec<u8> {
    frames
        .flat_map(|f| f.grid.iq.iter().flatten())
        .flat_map(|x| x.to_le_bytes())
        .collect()
}
pub fn unpack<'a>(frames: impl Iterator<Item = &'a mut Frame>, mut bytes: &[u8]) -> Result<()> {
    for frame in frames {
        let n = frame.grid.observed * 8;
        ensure!(bytes.len() >= n, "short grid index");
        frame.grid.iq = bytes[..n]
            .as_chunks::<8>()
            .0
            .iter()
            .map(|v| {
                [
                    f32::from_le_bytes(v[..4].try_into().unwrap()),
                    f32::from_le_bytes(v[4..].try_into().unwrap()),
                ]
            })
            .collect();
        bytes = &bytes[n..];
    }
    ensure!(bytes.is_empty(), "trailing grid samples");
    Ok(())
}

// Equations 16–17. Isotropic noise allows comparing in PN-removed axes.
// Cartesian products factor into 1-D sums. The bank is declared explicitly.
fn axis(x: f64, levels: &[f64], nu: f64) -> f64 {
    let d = |a: f64| -(x - a).powi(2) / nu;
    let max = levels
        .iter()
        .map(|&a| d(a))
        .fold(f64::NEG_INFINITY, f64::max);
    let sum = levels.iter().map(|&a| (d(a) - max).exp()).sum::<f64>();
    max + sum.ln() - if levels.len() == 2 { LN_2 } else { 2. * LN_2 }
}
fn endpoints(iq: &[[f32; 2]]) -> [usize; 3] {
    let mut peak = [0.; 3];
    let mut running = [0.; 3];
    let mut at = [0; 3];
    let q = [-FRAC_1_SQRT_2, FRAC_1_SQRT_2];
    let a = 1. / 10f64.sqrt();
    let square = [-3. * a, -a, a, 3. * a];
    for (i, &[x, y]) in iq.iter().enumerate() {
        let (x, y) = (x as f64, y as f64);
        let fixed = (x - FRAC_1_SQRT_2).powi(2) + (y - FRAC_1_SQRT_2).powi(2);
        for (j, nu) in SCALES.into_iter().enumerate() {
            let mut best = f64::NEG_INFINITY;
            for (u, v) in [(x, y), ((x + y) * FRAC_1_SQRT_2, (y - x) * FRAC_1_SQRT_2)] {
                for levels in [&q[..], &square[..]] {
                    best = best.max(axis(u, levels, nu) + axis(v, levels, nu));
                }
            }
            running[j] += best + fixed / nu;
            if running[j] > peak[j] {
                peak[j] = running[j];
                at[j] = i + 1;
            }
        }
    }
    at
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bijection() {
        let mut r = 0;
        for s in 2..=301 {
            for k in -512..512 {
                if let Cell::Data(i) = cell(s, k) {
                    assert_eq!(i, r);
                    let c = coord(r);
                    assert_eq!((c.s, c.q, c.k), (s, r % 1004, k));
                    r += 1;
                }
            }
        }
        assert_eq!(r, SIZE);
        assert_eq!(
            coord(10924),
            Coord {
                s: 12,
                q: 884,
                k: 384
            }
        );
        assert_eq!(
            coord(296995),
            Coord {
                s: 297,
                q: 815,
                k: 315
            }
        );
    }
    #[test]
    fn blind_transition() {
        let mut x = vec![[-1., 0.]; 110];
        x[5] = [1., 0.];
        x.extend([[0.70710677, 0.70710677]; 100]);
        assert_eq!(endpoints(&x), [110; 3]);
        assert_eq!(endpoints(&x[110..]), [0; 3]);
    }
}

// E025/E067 signed 60-resource template. The descriptor end is deliberately
// absent from the phase estimation and reverse change-point search.
#[derive(Debug, Serialize, Deserialize)]
pub struct Periodic {
    pub phase: usize,
    pub held_score: f64,
    pub constant_score: f64,
    pub coarse: usize,
    pub refined: usize,
}
fn template(i: usize, phase: usize) -> f64 {
    const W: [i8; 60] = [
        -1, -1, -1, -1, 1, -1, -1, -1, 1, -1, -1, -1, -1, -1, 1, -1, 1, -1, -1, -1, -1, -1, 1, -1,
        1, -1, 1, -1, -1, -1, 1, -1, -1, 1, -1, -1, 1, -1, 1, -1, -1, -1, 1, -1, -1, 1, -1, -1, 1,
        -1, -1, -1, 1, -1, -1, -1, -1, -1, -1, -1,
    ];
    W[(i + 60 - phase % 60) % 60] as f64
}
fn periodic_tail(iq: &[[f32; 2]], start: usize) -> Option<Periodic> {
    use rustfft::num_complex::Complex64 as C;
    let n = iq.len();
    let z = |i: usize| C::new(iq[i][0] as f64, iq[i][1] as f64);
    let held = n - 120..n - 60;
    let sign = |i, p| if p == 60 { 1. } else { template(i, p) };
    let gain = |j, p| (j..j + 60).map(|i| z(i) * sign(i, p)).sum::<C>() / 60.;
    let best = |j| {
        (0..60)
            .max_by(|&a, &b| gain(j, a).norm_sqr().total_cmp(&gain(j, b).norm_sqr()))
            .unwrap()
    };
    let phase = best(n - 60);
    let score = |p| {
        let g = gain(n - 60, p);
        1. - held
            .clone()
            .map(|i| (z(i) - g * sign(i, p)).norm_sqr())
            .sum::<f64>()
            / held.clone().map(|i| z(i).norm_sqr()).sum::<f64>()
    };
    let held_score = score(phase);
    let constant_score = score(60);
    if best(n - 120) != phase || held_score < 0.8 || held_score - constant_score < 0.1 {
        return None;
    }
    let g = gain(n - 60, phase);
    let (mut coarse, mut peak, mut sum, mut errors, mut misses) = (n - 120, 0., 0., 0, 0);
    for i in (start..n - 120).rev() {
        if (z(i) * g.conj()).re * template(i, phase) > 0. {
            sum += (0.97f64 / 0.5).ln()
        } else {
            sum += (0.03f64 / 0.5).ln();
            misses += 1
        }
        if sum > peak {
            peak = sum;
            coarse = i;
            errors = misses
        }
    }
    if n - 120 - coarse < 60 || 10 * errors > n - 120 - coarse {
        return None;
    }
    let refined = coarse + (phase + 90 - coarse % 60) % 60 - 30;
    Some(Periodic {
        phase,
        held_score,
        constant_score,
        coarse,
        refined,
    })
}
