//! Eight time-shifted views of two independent sources. No synthetic samples.
use starlink_sim::{Capture, N, db};

pub const LANES: usize = 8;
pub const BANDS: usize = N / LANES;
pub const LENGTH: f64 = 50.;
pub fn cursor(captures: &[Capture], lane: usize, ms: f64) -> (&Capture, f64) {
    let c = &captures[lane % 2];
    let t = (ms + c.duration_ms * (lane / 2) as f64 / 4.).rem_euclid(c.duration_ms);
    (c, t)
}

// A bin belongs to the half-open band containing its FFT center.
// Each source uses its own highest in-band 2048-sample window as reference.
fn aggregate(spectrum: &[f32], rate: f64) -> [f64; BANDS] {
    let mut sums = [0.; BANDS];
    for (j, &value) in spectrum.iter().enumerate() {
        let offset = (j as f64 - N as f64 / 2.) * rate / N as f64;
        if (-125. ..125.).contains(&offset) {
            let b = ((offset + 125.) * BANDS as f64 / 250.).floor() as usize;
            sums[b] += 10f64.powf(value as f64 / 10.);
        }
    }
    sums
}
pub struct Band {
    power: Vec<f32>,
    bins: Vec<[f32; BANDS]>,
}
impl Band {
    pub fn from_capture(c: &Capture) -> Self {
        let mut power = Vec::new();
        let mut bins = Vec::new();
        for spectrum in &c.spectra {
            let sums = aggregate(spectrum, c.profile.spec().3);
            power.push(db(sums.iter().sum()));
            bins.push(sums.map(db));
        }
        let reference = power.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        for p in power.iter_mut().chain(bins.iter_mut().flatten()) {
            *p -= reference
        }
        Self { power, bins }
    }
    pub fn history(&self, c: &Capture, i: usize) -> Vec<f32> {
        let n = (c.profile.spec().3 * 1000. / N as f64).round() as usize;
        self.power[(i + 1).saturating_sub(n)..=i].to_vec()
    }
}
pub struct Replay(pub Vec<Band>);
impl Replay {
    pub fn new(captures: &[Capture]) -> Self {
        Self(if captures.len() == 2 {
            captures.iter().map(Band::from_capture).collect()
        } else {
            vec![]
        })
    }
    pub fn spectrum(&self, captures: &[Capture], ms: f64) -> (Vec<f32>, Vec<f32>) {
        let mut values = vec![];
        let mut peak = vec![];
        for lane in 0..LANES {
            let (c, t) = cursor(captures, lane, ms);
            let i = c.index(t);
            let bins = &self.0[lane % 2].bins;
            values.extend(bins[i]);
            let mut top = bins[i];
            for prior in &bins[i.saturating_sub(63)..i] {
                for (v, &u) in top.iter_mut().zip(prior) {
                    *v = v.max(u)
                }
            }
            peak.extend(top);
        }
        (values, peak)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn linear_sum_and_crop() {
        let bins = [0.; N];
        assert_eq!(aggregate(&bins, 250.), [8.; BANDS]);
        assert_eq!(aggregate(&bins, 480.).iter().sum::<f64>(), 1067.);
        let mut bins = [-200.; N];
        bins[0] = 0.;
        bins[N - 1] = 0.;
        let a = aggregate(&bins, 250.);
        assert_eq!((a[0], a[255]), (1., 1.));
        assert!(aggregate(&bins, 480.).iter().sum::<f64>() < 1e-15);
    }
}
