pub mod beacon;
pub mod broadcast;
pub mod doppler;
pub mod grid;
pub mod m28;
pub mod ofdm;
pub mod period;
pub mod records;
pub mod sband;
use anyhow::{Context, Result, ensure};
use leosop::{
    core::coordinates::ecef_to_geodetic,
    receiver::{self, frontend, legacy, pss},
};
use rustfft::{FftPlanner, num_complex::Complex64 as C};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};
pub const N: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Ut,
    Legacy,
}

impl Profile {
    pub fn spec(self) -> (&'static str, &'static str, usize, f64) {
        match self {
            Self::Ut => (
                "Starlink_Downlink_IQ_250MSps.bin",
                "c69e82022d45173cdcaf1a5fdc8a2b864e2d61e85ae819af54b16002044adae3",
                50000000,
                250.,
            ),
            Self::Legacy => (
                "Starlink_Downlink_IQ.npy",
                "a218fc9d307b7c0f3acb8263529ab5a690618119604adbcc4847ea87e6272abf",
                92161568,
                480.,
            ),
        }
    }
}
#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Frame {
    pub time_ms: f64,
    pub id: u16,
    pub gps: String,
    pub xyz: [f64; 3],
    pub velocity: [f32; 3],
    pub geo: [f64; 3],
    pub ground: Option<[f64; 2]>,
    pub cw: u32,
    pub points: Vec<[f32; 2]>,
    pub cfo_hz: f64,
    pub sampling_scale: f64,
    pub ofdm: ofdm::Physical,
    pub broadcast: Option<broadcast::Broadcast>,
    pub control: records::Layout,
    pub grid: grid::Grid,
}
/// Rows are ordered by nominal delay, not by fit. Matching is retrospective.
#[derive(Debug, serde::Serialize, PartialEq, Eq, Copy, Clone)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceCheck {
    Same,
    Changed,
    Outside,
    Unmatched,
}
#[derive(Debug, serde::Serialize)]
pub struct BeamCandidate {
    pub counter: u64,
    pub delta: usize,
    pub delay_ms: f64,
    pub observed_byte: Option<u8>,
    pub observed_reference_deg: Option<[f64; 2]>,
    pub check: ReferenceCheck,
}
impl Capture {
    pub fn beam_candidates(&self, f: &Frame) -> Vec<BeamCandidate> {
        let t = &f.ofdm.clock;
        let Some(a) = &t.after_ground else {
            return vec![];
        };
        let last = self
            .atlas()
            .map(|g| g.time_ms)
            .reduce(f64::max)
            .unwrap_or(f.time_ms);
        (4..56)
            .filter(|&i| a.candidate(i) == Some(true))
            .map(|delta| {
                let counter = t.counter + delta as u64;
                let delay_ms = delta as f64 * 1000. / 750.;
                let mut matches = self
                    .atlas()
                    .filter(|g| g.ofdm.clock.counter == counter && f.slot_match(g) == Some(true));
                let one = matches.next().filter(|_| matches.next().is_none());
                let observed_byte = one
                    .and_then(|g| g.ofdm.clock.after_ground.as_ref())
                    .map(|v| v.adjacent_byte);
                let observed_reference_deg = one.and_then(|g| g.ground);
                let check = match f.ground.zip(observed_reference_deg) {
                    Some((p, q)) if p == q => ReferenceCheck::Same,
                    Some(_) => ReferenceCheck::Changed,
                    None if f.time_ms + delay_ms > last + 0.05 / 0.75 => ReferenceCheck::Outside,
                    None => ReferenceCheck::Unmatched,
                };
                BeamCandidate {
                    counter,
                    delta,
                    delay_ms,
                    observed_byte,
                    observed_reference_deg,
                    check,
                }
            })
            .collect()
    }
}

impl Frame {
    /// Compare observations from the same capture, without filling any gaps.
    pub fn slot_match(&self, next: &Frame) -> Option<bool> {
        let t = &self.ofdm.clock;
        let u = &next.ofdm.clock;
        let delta = usize::try_from(u.counter.checked_sub(t.counter)?).ok()?;
        let error = (next.time_ms - self.time_ms) * 0.75 - delta as f64;
        if self.id != next.id
            || t.anchor_gps_s != u.anchor_gps_s
            || !error.is_finite()
            || error.abs() > 0.05
        {
            return None;
        }
        t.after_ground.as_ref()?.candidate(delta)
    }
}
pub struct Capture {
    pub profile: Profile,
    pub frames: Vec<Frame>,
    pub edge: Frame,
    pub spectra: Vec<Vec<f32>>,
    pub power: Vec<f32>,
    pub duration_ms: f64,
    pub rejected: Vec<(usize, String)>,
}
pub fn db(power: f64) -> f32 {
    (10. * power.max(1e-20).log10()) as f32
}

// Rectangular, two-sided complex FFT. Parseval: sum of bin powers = mean |x|².
pub fn analyze(iq: &[C], full_scale: f64) -> (Vec<Vec<f32>>, Vec<f32>) {
    let fft = FftPlanner::new().plan_fft_forward(N);
    let mut spectra = vec![];
    let mut power = vec![];
    for block in iq.as_chunks::<N>().0 {
        let mut samples = block.to_vec();
        fft.process(&mut samples);
        samples.rotate_left(N / 2);
        let norm = (N as f64 * full_scale).powi(2);
        let mut total = 0.;
        let bins = samples
            .iter()
            .map(|s| {
                let p = s.norm_sqr() / norm;
                total += p;
                db(p)
            })
            .collect();
        power.push(db(total));
        spectra.push(bins);
    }
    (spectra, power)
}
// Different message lengths place the ground vector at different offsets.
// Only report a unique candidate on the WGS84 surface.
struct Calibration {
    ground: Option<[f64; 2]>,
    broadcast: Option<broadcast::Broadcast>,
    layout: records::Layout,
    gain: Vec<C>,
    clock: ofdm::Clock,
}
fn calibrate(h: &frontend::H1Result, q: u32, dir: usize) -> Result<Calibration> {
    use leosop::code5::{parse_message, pn15::descramble_frozen_word};
    let mut bytes = Vec::new();
    let mut gain = vec![C::default(); ofdm::STRIDE];
    let mut visits = vec![0.; ofdm::STRIDE];
    for i in 0..q as usize {
        let word = frontend::decode_mcs5_word(&h.normalized, 228 + 2048 * i)?;
        bytes.extend(descramble_frozen_word(&word[..1024]));
        for (j, &b) in word.iter().enumerate() {
            let r = 228 + 2048 * i + j;
            gain[r % ofdm::STRIDE] += h.normalized[r] * (1. - 2. * b as f64);
            visits[r % ofdm::STRIDE] += 1.;
        }
    }
    let mut candidates = vec![];
    for len in [135, 156, 163] {
        let Some(msg) = bytes.get(dir..dir + len) else {
            continue;
        };
        let Some([x, y, z]) = parse_message(msg)?.ground_ecef_m else {
            continue;
        };
        if !(6350000.0..6390000.0).contains(&x.hypot(y).hypot(z)) {
            continue;
        }
        let (lat, lon, height) = ecef_to_geodetic(x, y, z);
        if height.abs() < 100.0 {
            candidates.push(([lat, lon], len))
        }
    }
    let unique = if candidates.len() == 1 {
        candidates.pop()
    } else {
        None
    };
    for (g, n) in gain.iter_mut().zip(visits) {
        ensure!(n > 0., "missing calibration");
        *g /= n;
        ensure!(g.norm() > 0.1, "weak calibration");
    }
    let layout = records::control(&bytes);
    ensure!(
        layout.directory.as_ref().is_some_and(|d| d.length == dir),
        "control directory"
    );
    let clock = ofdm::clock(&bytes[dir..], unique.map(|v| v.1))?;
    let broadcast = layout
        .control_span
        .as_ref()
        .and_then(|s| broadcast::decode(&bytes, s, clock.counter));
    Ok(Calibration {
        broadcast,
        layout,
        ground: unique.map(|v| v.0),
        gain,
        clock,
    })
}

fn frame(
    iq: &[C],
    ut: bool,
    epoch: f64,
    scale: f64,
    cfo: f64,
    state: receiver::ReceivedIq,
    models: &ofdm::Models,
) -> Result<Frame> {
    let m = state.message;
    ensure!(
        (20..=301).contains(&state.slots) && m.gps_nano < 1_000_000_000 && state.q > 0,
        "incomplete frame"
    );
    let h =
        frontend::decode_h1_with_ratio(iq, epoch, scale, cfo, if ut { 250. / 480. } else { 1. })?;
    ensure!(h.words == state.h1_words, "header mismatch");
    let points = h.normalized[228..484]
        .iter()
        .map(|z| [z.re as f32, z.im as f32])
        .collect::<Vec<_>>();
    ensure!(
        points.iter().flatten().all(|v| v.is_finite()),
        "invalid I/Q"
    );
    let second = frontend::decode_pdu(&h.normalized, 228 + 2048 * state.q as usize, "h2")?;
    ensure!(second.words == state.h2_words, "second header mismatch");
    let reference = calibrate(&h, state.q, state.directory_len)?;
    let ofdm = ofdm::decode(
        models,
        &h,
        &state.h2_words,
        &reference.gain,
        reference.clock,
    )?;
    Ok(Frame {
        broadcast: reference.broadcast,
        control: reference.layout,
        grid: grid::Grid::build(&h, &ofdm, ut)?,
        ofdm,
        time_ms: epoch / 480000.,
        id: m.satellite_id,
        gps: format!("{}.{:09}", m.gps_second, m.gps_nano),
        xyz: m.ecef_m,
        velocity: m.velocity_mps,
        geo: [state.lat_deg, state.lon_deg, state.alt_m / 1000.],
        ground: reference.ground,
        cw: state.q,
        points,
        cfo_hz: cfo,
        sampling_scale: scale,
    })
}

fn ut_frame(
    iq: &[C],
    slot: usize,
    models: &ofdm::Models,
    previous: Option<&Frame>,
) -> Result<Frame> {
    let center = 240000. + slot as f64 * 640001.6;
    let coarse = -171096.296875;
    let (peak, score) =
        pss::acquire_pss_250(iq, center - 100., center + 100., 1., coarse).context("no PSS")?;
    ensure!(score >= 0.34, "weak PSS");
    let (epoch, score) =
        pss::acquire_pss_250(iq, peak - 1., peak + 1., 0.0625, coarse).context("no fine PSS")?;
    ensure!(score >= 0.55, "weak refined PSS");
    let (scale, cfo) = if slot == 37 {
        let last = previous.context("missing UT anchor")?;
        (last.sampling_scale, last.cfo_hz)
    } else {
        let (s, c, _) = frontend::refine_anchors(iq, epoch, 1., coarse)?;
        (s, c)
    };
    ensure!(
        (0.999..1.001).contains(&scale) && cfo.is_finite(),
        "pilot fit"
    );
    let state = receiver::receive_iq(iq, epoch, scale, cfo)?;
    frame(iq, true, epoch, scale, cfo, state, models)
}
pub fn load(root: &Path, profile: Profile, rebuild: bool) -> Result<Capture> {
    load_source(root, profile, rebuild, None)
}
fn load_source(
    root: &Path,
    profile: Profile,
    rebuild: bool,
    external: Option<&Path>,
) -> Result<Capture> {
    let (name, hash, size, rate) = profile.spec();
    let path = external.unwrap_or(root).join(name);
    ensure!(
        path.metadata()?.len() == size as u64,
        "invalid length {name}"
    );
    let mut digest = Sha256::new();
    std::io::copy(&mut fs::File::open(&path)?, &mut digest)?;
    ensure!(
        format!("{:x}", digest.finalize()) == hash,
        "SHA-256 mismatch {name}"
    );
    let cache = root.join(format!("{name}.v10.json"));
    let side = root.join(format!("{name}.v10.bin"));
    let mut edge = None;
    let mut frames = vec![];
    let mut rejected = vec![];
    let expected = match profile {
        Profile::Ut => "7af9781a4d309cd2e915ba3401f2bca92965f55ca409dce82ae40f1d1e51675d",
        Profile::Legacy => "6130f1ae8f1eebb09e7e68ef07bb0b0abec6fdcddbb2ea502ebf83e9d05b421b",
    };
    let saved = if external.is_none() && !rebuild {
        fs::read(&cache).unwrap_or_default()
    } else {
        vec![]
    };
    let mut fresh = true;
    if !saved.is_empty() && format!("{:x}", Sha256::digest(&saved)) == expected {
        let (source, mut states, failures, mut extra, grid_sha): (
            String,
            Vec<Frame>,
            Vec<(usize, String)>,
            Frame,
            String,
        ) = serde_json::from_slice(&saved)?;
        ensure!(source == hash, "stale frame index");
        let bytes = fs::read(&side).unwrap_or_default();
        if format!("{:x}", Sha256::digest(&bytes)) == grid_sha {
            grid::unpack(states.iter_mut().chain([&mut extra]), &bytes)?;
            frames = states;
            rejected = failures;
            edge = Some(extra);
            fresh = false;
        }
    }
    let (iq, reference) = match profile {
        Profile::Ut => {
            let iq = pss::read_ci16(&path, size / 4)?;
            if fresh {
                let models = ofdm::Models::load(root)?;
                for i in 0..=37 {
                    match ut_frame(&iq, i, &models, frames.last()) {
                        Ok(f) if f.grid.observed < grid::SIZE => {
                            ensure!(i == 37, "unexpected incomplete body");
                            edge = Some(f)
                        }
                        Ok(f) => frames.push(f),
                        Err(e) if i == 37 => return Err(e.context("UT edge")),
                        Err(e) => rejected.push((i, e.to_string())),
                    }
                }
            }
            (iq, 32768.)
        }
        Profile::Legacy => {
            let mut iq = legacy::read_npy_complex64(&path, size / 8)?;
            if let Some(folder) = external {
                beacon::checked_csv(folder, &mut iq)?;
            }
            if fresh {
                let models = ofdm::Models::load(root)?;
                let report = legacy::track_legacy_adaptive(&iq, 639992., 45170.388, 17)?;
                ensure!(report.frames.len() == 17, "partial legacy tracking");
                let initial =
                    (report.frames[16].epoch_480 - report.frames[0].epoch_480) / (16. * 640000.);
                // PSS of the preceding frame starts before the file. Its SSS and
                // all body slots are present. Project the epoch only one period.
                let epoch = report.frames[0].epoch_480 - initial * 640000.;
                ensure!(epoch < 0. && epoch + 2112. > 0., "unexpected leading epoch");
                let mut cfo = report.frames[0].cfo_hz;
                let mut scale = initial;
                for _ in 0..2 {
                    let g = frontend::capture_grid_with_ratio(&iq, epoch, scale, cfo, 1.)?;
                    let r = frontend::pilot_residual(&g)?;
                    cfo += r.frequency_hz;
                    scale *= 1. + r.clock_fraction;
                }
                let state = receiver::receive_iq_480(&iq, epoch, scale, cfo)?;
                edge = Some(frame(&iq, false, epoch, scale, cfo, state, &models)?);
                for f in report.frames {
                    let mut scale = initial;
                    let mut cfo = f.cfo_hz;
                    for _ in 0..2 {
                        let grid =
                            frontend::capture_grid_with_ratio(&iq, f.epoch_480, scale, cfo, 1.)?;
                        let residual = frontend::pilot_residual(&grid)?;
                        scale *= 1. + residual.clock_fraction;
                        cfo += residual.frequency_hz;
                    }
                    frames.push(frame(
                        &iq,
                        false,
                        f.epoch_480,
                        scale,
                        cfo,
                        f.state,
                        &models,
                    )?);
                }
                for reason in report.failures {
                    rejected.push((frames.len(), reason))
                }
                // No ADC calibration. Reference is one unit of complex amplitude.
            }
            (iq, 1.)
        }
    };
    ensure!(
        frames.len() == if profile == Profile::Ut { 9 } else { 17 },
        "partial verified state index"
    );
    ensure!(
        frames.iter().all(|f| f.points.len() == 256
            && f.time_ms >= 0.
            && f.time_ms < iq.len() as f64 / (rate * 1000.)
            && f.id == if profile == Profile::Ut { 31848 } else { 2472 })
            && frames.windows(2).all(|w| w[0].time_ms < w[1].time_ms),
        "invalid frame index"
    );
    let mut edge = edge.context("edge frame missing")?;
    if fresh {
        if profile == Profile::Legacy {
            m28::finish(std::iter::once(&mut edge).chain(frames.iter_mut()))
        } else {
            m28::finish(frames.iter_mut().chain([&mut edge]))
        }
    }
    ensure!(
        frames.iter().all(|f| f.grid.observed == grid::SIZE)
            && match profile {
                Profile::Ut =>
                    edge.grid.observed < grid::SIZE && edge.time_ms > frames.last().unwrap().time_ms,
                Profile::Legacy => edge.grid.observed == grid::SIZE && edge.time_ms < 0.,
            },
        "edge coverage"
    );
    if rebuild && external.is_none() {
        let bytes = grid::pack(frames.iter().chain([&edge]));
        let grid_sha = format!("{:x}", Sha256::digest(&bytes));
        fs::write(side, bytes)?;
        fs::write(
            cache,
            serde_json::to_vec(&(hash, &frames, &rejected, &edge, grid_sha))?,
        )?;
    }
    let (spectra, power) = analyze(&iq, reference);
    let duration_ms = iq.len() as f64 / (rate * 1000.);
    Ok(Capture {
        edge,
        profile,
        frames,
        spectra,
        power,
        duration_ms,
        rejected,
    })
}
impl Capture {
    pub fn atlas(&self) -> impl Iterator<Item = &Frame> {
        let first = self.profile == Profile::Legacy;
        first
            .then_some(&self.edge)
            .into_iter()
            .chain(&self.frames)
            .chain((!first).then_some(&self.edge))
    }
    pub fn index(&self, ms: f64) -> usize {
        ((ms * self.profile.spec().3 * 1000. / N as f64) as usize).min(self.power.len() - 1)
    }
    pub fn at(&self, ms: f64) -> usize {
        self.frames.partition_point(|f| f.time_ms <= ms)
    }
    pub fn peak(&self, i: usize, windows: usize) -> Vec<f32> {
        let mut peak = self.spectra[i].clone();
        for s in &self.spectra[(i + 1).saturating_sub(windows.max(1))..i] {
            for (a, b) in peak.iter_mut().zip(s) {
                *a = a.max(*b)
            }
        }
        peak
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complex_tone() {
        let buf = (0..N)
            .map(|n| C::from_polar(16384., -std::f64::consts::TAU * 17. * n as f64 / N as f64))
            .collect::<Vec<_>>();
        let (bins, p) = analyze(&buf, 32768.);
        assert!((p[0] + 6.0206).abs() < 1e-5);
        assert_eq!(p[0], bins[0][N / 2 - 17]);
    }
    #[test]
    fn parseval() {
        let buf = (0..N)
            .map(|n| C::new((n as f64).sin(), (n as f64 * 0.7).cos()))
            .collect::<Vec<_>>();
        let mean = buf.iter().map(|x| x.norm_sqr()).sum::<f64>() / N as f64;
        let (bins, p) = analyze(&buf, 1.);
        let sum = bins[0]
            .iter()
            .map(|d| 10f64.powf(*d as f64 / 10.))
            .sum::<f64>();
        assert!((sum - mean).abs() < 1e-6 && (db(mean) - p[0]).abs() < 1e-6);
    }
    #[test]
    #[ignore = "requires both SHA-pinned captures"]
    fn captures() {
        for (kind, n, t, lat, lon) in [
            (
                Profile::Ut,
                9,
                "1421546979.258466222",
                30.281491,
                -97.623993,
            ),
            (
                Profile::Legacy,
                17,
                "1347023225.778764909",
                50.292173,
                35.857573,
            ),
        ] {
            let c = load(Path::new("data"), kind, false).unwrap();
            assert_eq!(c.frames.len(), n);
            assert_eq!(c.frames[0].gps, t);
            assert_eq!(c.at(0.), 0);
            assert_eq!(c.at(c.duration_ms), n);
            assert!(c.frames.iter().all(|f| {
                f.ground
                    .is_some_and(|[x, y]| (x - lat).abs() < 1e-5 && (y - lon).abs() < 1e-5)
            }));
            assert!(c.peak(5, 3).iter().zip(&c.spectra[5]).all(|(p, v)| p >= v));
        }
    }
    #[test]
    fn archive() {
        let frames = receiver::receive_all_real_frames().unwrap();
        assert_eq!(frames.len(), 31);
        assert_eq!(frames.iter().map(|f| f.q).sum::<u32>(), 110);
    }
}
