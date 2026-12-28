//! Scott Tilley's October 2025 power spectra. UTC offsets in integer microseconds.
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

pub const N: usize = 5208;
pub const REC: usize = 256 + 4 * N;
pub const FILES: usize = 18405;
pub const COUNT: usize = (FILES - 1) * 60 + 46;
pub const STEP: f64 = 520834. / N as f64;
pub const SECOND: i64 = 1_000_000;
pub const DAY: i64 = 86400 * SECOND;
pub const SPAN: i64 = 720 * SECOND;

pub fn filename(i: usize) -> String {
    format!("2025-10-01T07_55_49_{i:06}.bin")
}
pub fn freq(k: usize) -> f64 {
    2067.6 + ((k as f64 + 0.5) - N as f64 / 2.) * STEP / 1e6
}
pub fn timestamp(s: &str) -> Option<i64> {
    if s.len() != 23 || !s.starts_with("2025-10-") || !s.is_ascii() {
        return None;
    }
    let mut t = 0;
    for (i, n, limit, sep) in [
        (8, 2, 32, "T"),
        (11, 2, 24, ":"),
        (14, 2, 60, ":"),
        (17, 2, 60, "."),
        (20, 3, 1000, ""),
    ] {
        let field = &s[i..i + n];
        if !field.bytes().all(|c| c.is_ascii_digit()) || !s[i + n..].starts_with(sep) {
            return None;
        }
        let v = field.parse::<i64>().ok()?;
        if v >= limit || (i == 8 && v == 0) {
            return None;
        }
        t = t * limit + v - i64::from(i == 8);
    }
    Some(t * 1000)
}
fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid S-band record")
}
pub fn metadata(row: &[u8]) -> io::Result<(i64, f64)> {
    let mut h = std::str::from_utf8(row.get(..256).ok_or_else(invalid)?)
        .map_err(|_| invalid())?
        .split_ascii_whitespace();
    fn check(h: &mut std::str::SplitAsciiWhitespace<'_>, keys: &[&str]) -> io::Result<()> {
        if keys.iter().all(|&k| h.next() == Some(k)) {
            Ok(())
        } else {
            Err(invalid())
        }
    }
    check(&mut h, &["HEADER", "UTC_START"])?;
    let t = h.next().and_then(timestamp).ok_or_else(invalid)?;
    check(
        &mut h,
        &[
            "FREQ",
            "2067600000.000000",
            "Hz",
            "BW",
            "520834.000000",
            "Hz",
            "LENGTH",
        ],
    )?;
    let sec = h
        .next()
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|x| *x > 0. && x.is_finite())
        .ok_or_else(invalid)?;
    check(&mut h, &["s", "NCHAN", "5208", "NSUB", "60", "END"])?;
    Ok((t / 1000, sec))
}
pub fn powers(row: &[u8], v: &mut [f32]) -> io::Result<()> {
    if row.len() != REC || v.len() != N {
        return Err(invalid());
    }
    for (p, b) in v.iter_mut().zip(row[256..].as_chunks::<4>().0) {
        *p = f32::from_le_bytes(*b);
        if !p.is_finite() || *p < 0. {
            return Err(invalid());
        }
    }
    Ok(())
}
pub fn med(p: &[f32], buf: &mut [f32]) -> (f32, f32) {
    buf.copy_from_slice(p);
    let (a, b, _) = buf.select_nth_unstable_by(N / 2, f32::total_cmp);
    let low = a.iter().copied().fold(0., f32::max);
    ((low + *b) * 0.5, (low * *b).sqrt())
}
pub fn db(x: f32) -> f32 {
    10. * x.log10()
}
pub fn argmax(x: &[f32]) -> usize {
    let mut best = 0;
    for (k, &v) in x.iter().enumerate() {
        if v > x[best] {
            best = k
        }
    }
    best
}
pub fn read_file(root: &Path, i: usize) -> io::Result<Vec<u8>> {
    let file = fs::File::open(root.join(filename(i)))?;
    let size = if i + 1 == FILES {
        46 * REC + 17088
    } else {
        60 * REC
    };
    let mut data = Vec::with_capacity(size);
    file.take(size as u64 + 1).read_to_end(&mut data)?;
    if data.len() != size {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("unexpected size for {}", filename(i)),
        ));
    }
    Ok(data)
}

pub struct Spectrum {
    pub index: usize,
    pub start: i64,
    pub end: i64,
    pub power: Vec<f32>,
    pub strongest: usize,
    pub peaks: Vec<usize>,
}
impl Spectrum {
    fn decode(index: usize, row: &[u8], scratch: &mut [f32]) -> Result<Self> {
        let (ms, seconds) = metadata(row)?;
        let start = ms * 1000;
        let us = (seconds * 1e6).round() as i64;
        ensure!((1..=DAY).contains(&us), "bad integration");
        let mut power = vec![0.; N];
        powers(row, &mut power)?;
        let (floor, g) = med(&power, scratch);
        ensure!(g > 0. && floor.is_finite(), "missing median power");
        let strongest = argmax(&power);
        let cut = g * 10f32.powf(1.4);
        let mut peaks: Vec<_> = (1..N - 1)
            .filter(|&k| power[k] > cut && power[k] > power[k - 1] && power[k] > power[k + 1])
            .collect();
        peaks.sort_by(|&a, &b| power[b].total_cmp(&power[a]));
        for p in &mut power {
            *p = db(*p / floor)
        }
        Ok(Self {
            index,
            start,
            end: start + us,
            power,
            strongest,
            peaks,
        })
    }
}
fn read(root: &Path, i: usize) -> Result<Vec<Spectrum>> {
    let data = read_file(root, i)?;
    let mut scratch = vec![0.; N];
    let rows = data
        .as_chunks::<REC>()
        .0
        .iter()
        .enumerate()
        .map(|(j, b)| Spectrum::decode(i * 60 + j, b, &mut scratch))
        .collect::<Result<Vec<_>>>()?;
    ensure!(
        rows.windows(2).all(|r| r[0].start < r[1].start),
        "bad UTC order"
    );
    Ok(rows)
}

/// Read just the first headers for binary search. Only the visible window
/// and neighboring files keep full-resolution spectra in memory.
pub struct Archive {
    root: PathBuf,
    starts: BTreeMap<usize, i64>,
    cache: BTreeMap<usize, Vec<Spectrum>>,
    pub first: i64,
    pub end: i64,
    pub left: i64,
}
impl Archive {
    pub fn open(root: PathBuf) -> Result<Self> {
        let first = read(&root, 0)?[0].start;
        let end = read(&root, FILES - 1)?.last().unwrap().end;
        ensure!(end - first > SPAN && end <= 14 * DAY, "invalid coverage");
        Ok(Self {
            root,
            first,
            end,
            starts: BTreeMap::new(),
            cache: BTreeMap::new(),
            left: -1,
        })
    }
    fn start(&mut self, i: usize) -> Result<i64> {
        if let Some(&t) = self.starts.get(&i) {
            return Ok(t);
        }
        let mut buf = [0; 256];
        fs::File::open(self.root.join(filename(i)))?.read_exact(&mut buf)?;
        let t = metadata(&buf)?.0 * 1000;
        self.starts.insert(i, t);
        Ok(t)
    }
    fn locate(&mut self, t: i64) -> Result<usize> {
        let (mut lo, mut hi) = (0, FILES);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if self.start(mid)? <= t {
                lo = mid
            } else {
                hi = mid
            }
        }
        Ok(lo)
    }
    pub fn load(&mut self, t: i64) -> Result<bool> {
        let half = SPAN / 2;
        let left = (t.div_euclid(half) * half - half / 2).clamp(self.first, self.end - SPAN);
        if self.left == left {
            return Ok(false);
        }
        let lo = self.locate(left)?.saturating_sub(1);
        let hi = (self.locate(left + SPAN)? + 1).min(FILES - 1);
        ensure!(lo <= hi && hi - lo < 32, "invalid file times");
        self.left = -1;
        self.cache.retain(|&i, _| (lo..=hi).contains(&i));
        for i in lo..=hi {
            if let std::collections::btree_map::Entry::Vacant(e) = self.cache.entry(i) {
                e.insert(read(&self.root, i).with_context(|| filename(i))?);
            }
        }
        let mut previous = None;
        for f in self.cache.values() {
            ensure!(
                previous.is_none_or(|p| p < f[0].start),
                "non-monotonic archive"
            );
            previous = Some(f.last().unwrap().start);
        }
        self.left = left;
        Ok(true)
    }
    fn before(&self, t: i64) -> Option<&Spectrum> {
        let file = self.cache.values().rev().find(|v| v[0].start <= t)?;
        Some(&file[file.partition_point(|r| r.start <= t) - 1])
    }
    pub fn at(&self, t: i64) -> Option<&Spectrum> {
        self.before(t).filter(|r| t < r.end)
    }
    pub fn step(&self, t: i64, next: bool) -> i64 {
        if next {
            self.cache
                .values()
                .flatten()
                .find(|r| r.start > t)
                .map_or_else(
                    || self.before(t).map_or(self.first, |r| r.start),
                    |r| r.start,
                )
        } else {
            let boundary = self.at(t).map_or(t, |r| r.start);
            self.before(boundary - 1).map_or(self.first, |r| r.start)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn time_and_channel_limits() {
        assert_eq!(timestamp("2025-10-01T00:00:00.000"), Some(0));
        assert_eq!(timestamp("2025-10-14T23:59:59.999"), Some(14 * DAY - 1000));
        assert_eq!(timestamp("2025-10-02T24:00:00.000"), None);
        assert_eq!(timestamp("2025-10-00T00:00:00.000"), None);
        assert!((freq(0) + freq(N - 1) - 4135.2).abs() < 1e-10);
        assert!(metadata(&[0; 255]).is_err());
        let mut record = vec![0; REC];
        record[256..260].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(powers(&record, &mut vec![0.; N]).is_err());
    }
    #[test]
    fn seek_across_gap_and_overlap() {
        let r = |index, start, end| Spectrum {
            index,
            start,
            end,
            power: vec![],
            strongest: 0,
            peaks: vec![],
        };
        let a = Archive {
            root: PathBuf::new(),
            first: 100,
            end: 410,
            left: 100,
            starts: BTreeMap::new(),
            cache: BTreeMap::from([
                (0, vec![r(0, 100, 210)]),
                (1, vec![r(1, 200, 300), r(2, 350, 410)]),
            ]),
        };
        assert_eq!(a.at(199).unwrap().index, 0);
        assert_eq!(a.at(200).unwrap().index, 1);
        assert!(a.at(300).is_none());
        assert!(a.at(410).is_none());
        assert_eq!(a.step(260, false), 100);
        assert_eq!(a.step(320, false), 200);
        assert_eq!(a.step(320, true), 350);
        assert_eq!(a.step(100, false), 100);
        assert_eq!(a.step(350, true), 350);
    }

    // Optional end-to-end test. Compare every original integration to a
    // previous offline scan without including either archive in the repo.
    #[test]
    #[ignore = "set SBAND_ROOT and SBAND_SCAN to the local archive and spectra.txt"]
    fn all_recordings() -> Result<()> {
        use io::BufRead;
        let mut lines = io::BufReader::new(fs::File::open(std::env::var("SBAND_SCAN")?)?).lines();
        let mut data = Archive::open(std::env::var("SBAND_ROOT")?.into())?;
        let mut n = 0;
        let mut t = data.first;
        while t < data.end {
            data.load(t)?;
            for row in data
                .cache
                .values()
                .flatten()
                .skip_while(|r| r.index < n)
                .take_while(|r| r.start < data.left + SPAN)
                .collect::<Vec<_>>()
            {
                let line = lines.next().unwrap()?;
                let mut fields = line.split_ascii_whitespace();
                assert_eq!(row.index, n);
                assert_eq!(row.start, fields.next().unwrap().parse::<i64>()? * 1000);
                assert_eq!(
                    row.end - row.start,
                    (fields.next().unwrap().parse::<f64>()? * 1e6).round() as i64
                );
                fields.next();
                assert_eq!(row.strongest, fields.next().unwrap().parse::<usize>()?);
                assert!(
                    (row.power[row.strongest] - fields.next().unwrap().parse::<f32>()?).abs()
                        < 0.00001
                );
                assert_eq!(row.peaks.len() * 3, fields.count());
                assert_eq!(data.at(row.start).unwrap().index, n);
                n += 1;
            }
            t = data.left + SPAN;
        }
        assert_eq!(n, COUNT);
        assert!(lines.next().is_none());
        assert!(data.at(data.end).is_none());
        Ok(())
    }
}
