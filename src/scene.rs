//! Reconstructed time axis. No wall-clock synchronization between captures.
use starlink_sim::{Capture, Frame, Profile};

pub const LENGTH: f64 = 31.868333;
pub const WINDOWS: [(f64, f64); 8] = [
    (11.25, 26.5),
    (-21.8, -6.65),
    (11.25, 26.5),
    (-21.8, -6.65),
    (-5.4, 9.7),
    (11.25, 26.5),
    (-21.8, -6.65),
    (-5.4, 9.7),
];
pub fn live(k: usize, t: f64) -> bool {
    let (a, b) = WINDOWS[k];
    (a..b).contains(&t)
}
pub fn active(t: f64) -> Vec<usize> {
    (0..8).filter(|&k| live(k, t)).collect()
}
pub fn selected(t: f64) -> usize {
    match t {
        t if t < 9.7 => [7, 4][(t / 1.5) as usize % 2],
        t if t < 11. => 6,
        t if t < 11.25 => 7,
        t if t < 12. => 5,
        t if t < 26.5 => [0, 2, 5][((t - 12.) / 1.5) as usize % 3],
        t if t < 28.5 => 3,
        t if t < 30. => 4,
        _ => 5,
    }
}

// These display counters are interpolated screen observations only.
// They are never returned by the IQ processing pipeline.
pub fn counters(t: f64) -> [u32; 3] {
    let keys = [
        (0., [1423, 1259, 42908]),
        (1.5, [1428, 1328, 45082]),
        (5.5, [1443, 1523, 51084]),
        (9.7, [1459, 1726, 57226]),
        (11.25, [1464, 1726, 57226]),
        (12.5, [1468, 1805, 60026]),
        (15.5, [1478, 1997, 66875]),
        (21.5, [1498, 2352, 80377]),
        (25.5, [1511, 2597, 89379]),
        (26.5, [1514, 2666, 91569]),
        (LENGTH, [1530, 2666, 91569]),
    ];
    for pair in keys.windows(2) {
        let [(a, l), (b, r)] = [pair[0], pair[1]];
        if t <= b {
            return std::array::from_fn(|i| {
                (l[i] as f64 + (r[i] - l[i]) as f64 * (t - a) / (b - a)).round() as u32
            });
        }
    }
    keys.last().unwrap().1
}
pub fn level(k: usize, t: f64) -> f32 {
    if live(k, t) {
        [-39., -40., -41., -42., -39., -43., -39., -39.][k]
    } else {
        -77.
    }
}
pub fn age(k: usize, t: f64) -> Option<f64> {
    let (a, b) = WINDOWS[k];
    (t >= a).then_some((t - b).max(0.))
}
pub fn sample(captures: &[Capture], k: usize, t: f64) -> Option<&Frame> {
    age(k, t)?;
    let c = captures.iter().find(|c| {
        c.profile
            == if (k == 2 && t < 26.5) || k == 4 || (k == 5 && t >= 24.) {
                Profile::Ut
            } else {
                Profile::Legacy
            }
    })?;
    // Phase offsets align representative source frames to the filmed GPS readouts.
    // These are virtual channels. Their sample times are independent.
    let phase = [6, 1, 0, 3, 4, 1, 6, 7][k];
    let idx = if live(k, t) {
        (((t - WINDOWS[k].0) * 7.5) as usize + phase) % c.frames.len()
    } else {
        [11, 1, 2, 0, 5, 0, 6, 8][k].min(c.frames.len() - 1)
    };
    Some(&c.frames[idx])
}
// The 2 GHz overview is a display model in the video IF coordinates.
// A reproducible jitter field approximates screen texture, not RF noise.
pub fn noise(x: u32) -> f32 {
    let n = x.wrapping_mul(2654435769);
    let n = (n ^ (n >> 16)).wrapping_mul(2246822519);
    (n >> 8) as f32 / 16777216. - 0.5
}
pub fn overview(t: f64) -> (Vec<f32>, Vec<f32>) {
    let mut now = Vec::new();
    let mut high = Vec::new();
    let tick = (t * 8.) as u32;
    for i in 0..1667 {
        let k = (i * 8 / 1667) as usize;

        let mut peak = f32::NEG_INFINITY;
        for j in 0..=6 {
            let a = t - j as f64 * 0.125;
            let n = tick.wrapping_sub(j).wrapping_mul(1801).wrapping_add(i);
            let y = level(k, a) - 19. + (noise(n) + noise(n.wrapping_add(3))) * 9.;
            if j == 0 {
                now.push(y);
            }
            peak = peak.max(y);
        }
        high.push(peak);
    }
    (now, high)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shots() {
        assert_eq!(active(1.6), [4, 7]);
        assert_eq!(active(15.4), [0, 2, 5]);
        assert_eq!(selected(15.4), 5);
        assert_eq!(active(28.).len(), 0);
        assert_eq!(selected(0.), 7);
        assert_eq!(selected(24.8), 5);
        assert_eq!(selected(28.1), 3);
        assert_eq!(active(10.13).len(), 0);
        assert_eq!(counters(27.)[2], 91569);
        assert!(age(0, 1.).is_none());
        for t in [0., 9.9, 13., 26.3, 31.86] {
            let (s, h) = overview(t);
            assert!(s.iter().zip(h).all(|(v, w)| *v <= w));
        }
    }
}
