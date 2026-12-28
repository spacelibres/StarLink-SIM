//! First-order, same-epoch ECEF geometry, stationary broadcast reference.
//! No inversion of receiver CFO or inference of a user terminal.
use crate::{Capture, Frame, Profile};
use h3o::{LatLng, Resolution};
use leosop::core::coordinates::{elevation_azimuth, enu_rotation, geodetic_to_ecef};
use serde::Serialize;
const C: f64 = 299_792_458.;

#[derive(Debug, Serialize)]
pub struct Prediction {
    pub reference_deg: [f64; 2],
    pub compatible_h3_centers: Vec<(u8, String)>,
    pub range_m: f64,
    pub elevation_deg: f64,
    pub range_rate_mps: f64,
    pub hz_per_ghz: f64,
    pub assumed_rf_hz: Option<f64>,
    pub geometric_hz: Option<f64>,
    pub receiver_cfo_hz: Option<f64>,
    pub m28_words: usize,
}

fn rate(s: [f64; 3], v: [f32; 3], r: [f64; 3]) -> Option<(f64, f64)> {
    let d = [s[0] - r[0], s[1] - r[1], s[2] - r[2]];
    let range = d[0].hypot(d[1]).hypot(d[2]);
    let vel = d.iter().zip(v).map(|(x, y)| x * f64::from(y)).sum::<f64>() / range;
    (range.is_finite() && vel.is_finite()).then_some((range, vel))
}
fn centers(lat: f64, lon: f64) -> Option<Vec<(u8, String)>> {
    let p = LatLng::new(lat, lon).ok()?;
    let origin = geodetic_to_ecef(lat, lon, 0.);
    let mut matches = vec![];
    for level in Resolution::range(Resolution::Zero, Resolution::Fifteen) {
        let index = p.to_cell(level);
        let q = LatLng::from(index);
        if (geodetic_to_ecef(q.lat(), q.lng(), 0.) - origin).norm() < 0.001 {
            matches.push((u8::from(level), index.to_string()))
        }
    }
    Some(matches)
}
pub fn predict(f: &Frame, rf: Option<f64>) -> Option<Prediction> {
    let [lat, lon] = f.ground?;
    let x = geodetic_to_ecef(lat, lon, 0.);
    let (range_m, range_rate_mps) = rate(f.xyz, f.velocity, x.into())?;
    let (elevation_deg, _) = elevation_azimuth(&x, &f.xyz.into(), lat, lon);
    let hz_per_ghz = -1e9 * range_rate_mps / C;
    let assumed_rf_hz = rf.filter(|v| v.is_finite() && *v > 0.);
    Some(Prediction {
        reference_deg: [lat, lon],
        compatible_h3_centers: centers(lat, lon)?,
        range_m,
        elevation_deg,
        range_rate_mps,
        hz_per_ghz,
        assumed_rf_hz,
        geometric_hz: assumed_rf_hz.map(|v| v * hz_per_ghz / 1e9),
        receiver_cfo_hz: (f.grid.observed == crate::grid::SIZE).then_some(f.cfo_hz),
        m28_words: f
            .ofdm
            .allocations
            .iter()
            .filter(|a| a.mcs == 28)
            .map(|a| a.words)
            .sum(),
    })
}

#[derive(Serialize)]
pub struct ArcCheck {
    pub frames: usize,
    pub span_ms: f64,
    pub cfo_detrended_rms_hz: f64,
    pub east_km_before_after_detrending_hz_per_ghz: [f64; 2],
    pub north_km_before_after_detrending_hz_per_ghz: [f64; 2],
}
fn rms(x: &[f64]) -> f64 {
    (x.iter().map(|a| a * a).sum::<f64>() / x.len() as f64).sqrt()
}
fn after(t: &[f64], x: &[f64]) -> f64 {
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let (mt, mx) = (mean(t), mean(x));
    let slope = t
        .iter()
        .zip(x)
        .map(|(a, b)| (a - mt) * (b - mx))
        .sum::<f64>()
        / t.iter().map(|v| (v - mt).powi(2)).sum::<f64>();
    rms(&t
        .iter()
        .zip(x)
        .map(|(a, b)| b - mx - slope * (a - mt))
        .collect::<Vec<_>>())
}
// Sensitivity test only. Remove an independent intercept and slope from
// each series. Avoid counting an inherited boundary-frame estimate twice.
pub fn arc_check(c: &Capture, m28_only: bool) -> Option<ArcCheck> {
    let frames: Vec<_> = c
        .atlas()
        .filter(|f| {
            f.grid.observed == crate::grid::SIZE
                && (!m28_only || f.ofdm.allocations.iter().any(|a| a.mcs == 28))
        })
        .collect();
    let first = frames.first()?;
    let [lat, lon] = first.ground?;
    if frames.len() < 3
        || frames
            .iter()
            .any(|f| f.id != first.id || f.ground != first.ground)
    {
        return None;
    }
    let time = frames.iter().map(|f| f.time_ms).collect::<Vec<_>>();
    let span_ms = time.last()? - time.first()?;
    if span_ms <= 0. {
        return None;
    }
    let base = geodetic_to_ecef(lat, lon, 0.);
    let basis = enu_rotation(lat, lon).transpose();
    let displacement = |axis: usize| -> Option<[f64; 2]> {
        let alt = base + basis.column(axis) * 1000.;
        let diff = frames
            .iter()
            .map(|f| {
                let a = rate(f.xyz, f.velocity, base.into())?.1;
                let b = rate(f.xyz, f.velocity, alt.into())?.1;
                Some((a - b) * 1e9 / C)
            })
            .collect::<Option<Vec<_>>>()?;
        Some([rms(&diff), after(&time, &diff)])
    };
    Some(ArcCheck {
        frames: frames.len(),
        span_ms,
        cfo_detrended_rms_hz: after(&time, &frames.iter().map(|f| f.cfo_hz).collect::<Vec<_>>()),
        east_km_before_after_detrending_hz_per_ghz: displacement(0)?,
        north_km_before_after_detrending_hz_per_ghz: displacement(1)?,
    })
}
impl Capture {
    pub fn rf(&self, setting: Option<(Profile, f64)>) -> Option<f64> {
        setting
            .filter(|(source, _)| *source == self.profile)
            .map(|(_, hz)| hz)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn radial_and_transverse() {
        let origin = [0.; 3];
        assert_eq!(rate([3., 4., 0.], [3., 4., 0.], origin), Some((5., 5.)));
        assert_eq!(rate([3., 4., 0.], [-4., 3., 0.], origin), Some((5., 0.)));
        assert!(rate(origin, [1.; 3], origin).is_none());
        assert!(after(&[0., 1., 2., 4.], &[1., 3., 5., 9.]) < 1e-12);
    }
}
