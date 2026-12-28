//! Offline diagnostic only. All trials stay separate from the replay timeline.
use anyhow::{Context, Result};
use leosop::receiver::{self, pss};
use serde_json::json;
use starlink_sim::{Profile, load};
use std::{fs::File, path::Path};

fn main() -> Result<()> {
    let dest = std::env::args_os()
        .nth(1)
        .context("provide a new JSON output path")?;
    let path = Path::new("data");
    let c = load(path, Profile::Ut, false)?;
    let (name, hash, size, _) = Profile::Ut.spec();
    let iq = pss::read_ci16(&path.join(name), size / 4)?;
    let mut rows = vec![];
    for slot in 0..=37 {
        let nominal = 240000. + slot as f64 * 640001.6;
        let previous = c
            .atlas()
            .min_by(|a, b| {
                (a.time_ms * 480000. - nominal)
                    .abs()
                    .total_cmp(&(b.time_ms * 480000. - nominal).abs())
            })
            .unwrap();
        let cfo = previous.cfo_hz;
        let (coarse, _) = pss::acquire_pss_250(&iq, nominal - 400., nominal + 400., 1., cfo)
            .context("no window")?;
        let (peak, score) = pss::acquire_pss_250(&iq, coarse - 1., coarse + 1., 0.0625, cfo)
            .context("no refined peak")?;
        let projected = previous.time_ms * 480000.
            + ((nominal - previous.time_ms * 480000.) / 640001.6).round() * 640001.6;
        let parameter_trial =
            |t| receiver::receive_iq(&iq, t, previous.sampling_scale, cfo).is_ok();
        let reason = c.rejected.iter().find(|r| r.0 == slot).map(|r| &r.1);
        let peak_ok = parameter_trial(peak);
        let projected_ok = parameter_trial(projected);
        let refit_ok = if slot < 37 {
            Some(receiver::receive_iq_autonomous(&iq, peak, cfo).is_ok())
        } else {
            None
        };
        rows.push(json!({"window":slot,"rejection":reason,"nearest_frame_gps":previous.gps,"peak_score":score,"peak_offset_480":peak-nominal,"projected_offset_480":projected-nominal,"peak_ok":peak_ok,"projected_ok":projected_ok,"refit_ok":refit_ok}));
    }
    serde_json::to_writer_pretty(
        File::create_new(dest)?,
        &json!({"source_sha256":hash,"version":env!("CARGO_PKG_VERSION"),"windows":rows}),
    )?;
    Ok(())
}
