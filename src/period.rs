//! Test a period encoded in the upper seven bits of the byte before W.
//! This is a hypothesis on the observed layouts, independent of slot bits.
use crate::ofdm::AfterGround;
use anyhow::{Result, ensure};
use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub enum State {
    Inactive,
    Reload,
    Aligned,
    OffGrid,
    Invalid,
}

#[derive(Debug, Clone, Serialize)]
pub struct Period {
    pub counter: u64,
    pub byte: u8,
    pub word: u16,
    pub period: Option<u8>,
    pub phase: Option<u64>,
    pub k: u8,
    pub state: State,
    pub boundary: Option<u64>,
    pub delay_ms: Option<f64>,
}

fn supported(b: u8) -> Option<u8> {
    matches!(b, 107 | 115 | 121).then_some(b >> 1)
}

fn classify(byte: u8, w: u16) -> (u8, State) {
    let k = ((w >> 1) & 63) as u8;
    let Some(p) = supported(byte) else {
        return (k, State::Invalid);
    };
    let state = if w == 0 {
        State::Inactive
    } else if k > p || k > 56 || w != 2 * u16::from(k) + 512 * u16::from(k.div_ceil(8)) {
        State::Invalid
    } else if k == p {
        State::Reload
    } else {
        State::OffGrid
    };
    (k, state)
}

pub(crate) fn ordinary(byte: u8, w: u16) -> Option<u8> {
    let (k, state) = classify(byte, w);
    (state == State::OffGrid).then_some(k)
}

impl Period {
    pub fn read(counter: u64, byte: u8, word: u16) -> Self {
        let period = supported(byte);
        let phase = period.map(|p| counter % u64::from(p));
        let (k, mut state) = classify(byte, word);
        let mut boundary = None;
        if state == State::OffGrid {
            if let Some(n) = counter.checked_add(u64::from(k)) {
                boundary = Some(n);
                if period.is_some_and(|p| n % u64::from(p) == 0) {
                    state = State::Aligned
                }
            } else {
                state = State::Invalid
            }
        }
        Self {
            counter,
            byte,
            word,
            period,
            phase,
            k,
            state,
            boundary,
            delay_ms: boundary.map(|_| f64::from(k) * 1000. / 750.),
        }
    }
}

impl AfterGround {
    pub fn period(&self, counter: u64) -> Period {
        Period::read(counter, self.adjacent_byte, self.timing_word)
    }
}

/// Fixed rows for every trial divisor, including any off-grid observations.
pub fn fits(rows: &[Period], trial: u8) -> usize {
    rows.iter()
        .filter(|r| r.k < trial && r.boundary.is_some_and(|b| b % u64::from(trial) == 0))
        .count()
}

/// A separate pinned regression sample. Never add these rows to IQ playback.
pub type Archive = std::collections::BTreeMap<(u16, u64, u8), Vec<Period>>;
pub fn archive() -> Result<Archive> {
    use leosop::code5::{hex, load_real_frames, parse_frame};
    let mut groups = std::collections::BTreeMap::new();
    for f in load_real_frames()?.frames {
        let (_, parsed) = parse_frame(&f)?;
        let m = hex::decode(&f.message_hex)?;
        let n = m.len();
        ensure!(
            parsed.satellite_id == f.sat_id
                && m[0] == 0
                && matches!(n, 135 | 156 | 163)
                && n == f.sdu_first_len as usize,
            "invalid archive record"
        );
        // Only the three timing bytes are tested for the 156-byte layout.
        // The 156-byte layout has different anchor bits. Group by the
        // 15-second interval of the message timestamp, not by those bits.
        let epoch = u64::from(parsed.gps_second) / 15 * 15;
        let counter =
            leosop::code5::bits_u64(&m, 421, 14).ok_or_else(|| anyhow::anyhow!("short record"))?;
        ensure!(
            counter < 11250 && counter / 750 == u64::from(parsed.gps_second) - epoch,
            "inconsistent frame timestamp"
        );
        let r = Period::read(
            counter,
            m[n - 36],
            u16::from_le_bytes([m[n - 35], m[n - 34]]),
        );
        groups
            .entry((f.sat_id, epoch, r.byte))
            .or_insert_with(Vec::new)
            .push(r);
    }
    Ok(groups)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn observed_periods() {
        let g = archive().unwrap();
        for ((id, _, b), rows) in &g {
            let p = b >> 1;
            let boundaries = rows
                .iter()
                .filter_map(|r| r.boundary)
                .collect::<std::collections::BTreeSet<_>>();
            let trials = (2..=63)
                .filter(|&q| fits(rows, q) == rows.iter().filter(|r| r.boundary.is_some()).count())
                .collect::<Vec<_>>();
            match (*id, *b, rows.len()) {
                (5890, 115, 17) => {
                    assert_eq!(boundaries, [8436].into());
                    assert_eq!(trials, [37, 38, 57]);
                }
                (32108, 107, 14) => {
                    assert_eq!(boundaries, [9858, 9911, 9964, 10070].into());
                    assert_eq!(trials, [53]);
                }
                _ => panic!("unexpected archive group"),
            }
            assert_eq!(fits(rows, p), if *id == 5890 { 14 } else { 11 });
            assert_eq!(
                rows.iter()
                    .filter(|r| r.state == State::Invalid || r.state == State::OffGrid)
                    .count(),
                0
            );
        }
        assert_eq!(g.len(), 2);
    }
    #[test]
    fn exclusions() {
        for (b, w, state) in [
            (107, 0, State::Inactive),
            (107, 0xe6a, State::Reload),
            (107, 0xe6c, State::Invalid),
            (106, 0x202, State::Invalid),
            (107, 0x203, State::Invalid),
            (115, 0x1072, State::Invalid),
            (255, 0x202, State::Invalid),
        ] {
            let r = Period::read(6947, b, w);
            assert_eq!(r.state, state);
            assert_eq!(r.boundary, None);
        }
        let r = Period::read(6952, 107, 0xc5a);
        assert_eq!(r.state, State::OffGrid);
        assert_eq!(fits(&[r], 53), 0);
    }
}
