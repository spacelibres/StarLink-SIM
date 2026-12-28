//! Read-only import of the known Ku experiment, never a directory-wide IQ scan.
use crate::{C, Profile};
use anyhow::{Result, ensure};
use sha2::{Digest, Sha256};
use std::{io::BufRead, path::Path};

pub const CSV: &str = "Starlink_Downlink_IQ.csv";
pub const CSV_SHA256: &str = "797e13e5788f1a54269cc77a8232e259b61933e4bef4d89cd08854c80649f115";
pub const COUNT: usize = 11_520_180;

/// Reparse decimal I/Q at the precision of the complex64 replay. The NPY
/// comparison is exact, including component order, sign and signed zero.
fn compare_rows(mut input: impl BufRead, iq: &mut [C]) -> Result<()> {
    let mut line = String::new();
    input.read_line(&mut line)?;
    ensure!(
        line.trim_end() == "I_data,Q_data",
        "unexpected Ku CSV header"
    );
    for (i, v) in iq.iter_mut().enumerate() {
        line.clear();
        ensure!(
            input.read_line(&mut line)? > 0,
            "truncated Ku CSV at pair {i}"
        );
        let Some((a, b)) = line.trim_end().split_once(',') else {
            anyhow::bail!("bad Ku CSV pair {i}")
        };
        let sample = C::new(a.parse::<f32>()? as f64, b.parse::<f32>()? as f64);
        ensure!(
            sample.re.to_bits() == v.re.to_bits() && sample.im.to_bits() == v.im.to_bits(),
            "CSV and NPY differ at pair {i}"
        );
        *v = sample;
    }
    ensure!(input.fill_buf()?.is_empty(), "extra Ku CSV samples");
    Ok(())
}
pub(crate) fn checked_csv(folder: &Path, iq: &mut [C]) -> Result<()> {
    let csv = std::fs::read(folder.join(CSV))?;
    ensure!(
        format!("{:x}", Sha256::digest(&csv)) == CSV_SHA256,
        "unexpected Ku CSV hash"
    );
    ensure!(iq.len() == COUNT, "Ku sample count");
    compare_rows(csv.as_slice(), iq)
}
pub fn load(models: &Path, project: &Path) -> Result<crate::Capture> {
    let downlink = project.join("data/downlink_analysis");
    crate::load_source(models, Profile::Legacy, false, Some(&downlink))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn samples_must_match_the_same_complex_pair() {
        let mut iq = [C::new(0.5, -0.25)];
        compare_rows(&b"I_data,Q_data\r\n0.5,-0.25\r\n"[..], &mut iq).unwrap();
        for bad in ["", "0.5,0.25", "-0.25,0.5", "0.5,-0.25\n0,0", "0.5,-0.25,0"] {
            let text = format!("I_data,Q_data\n{bad}");
            assert!(compare_rows(text.as_bytes(), &mut iq).is_err());
        }
    }
}
