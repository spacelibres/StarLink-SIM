//! Offline analysis for Scott Tilley's October 2025 S-band power spectra.
//! No IQ, orbit propagation or source identification.
use std::{
    fs,
    io::{self, BufWriter, Write},
    path::Path,
};
const N: usize = 5208;
const REC: usize = 256 + 4 * N;
const FILES: usize = 18405;
const STEP: f64 = 520834. / N as f64;
fn filename(i: usize) -> String {
    format!("2025-10-01T07_55_49_{i:06}.bin")
}
fn utc_ms(s: &str) -> i64 {
    assert!(s.starts_with("2025-10-") && s.len() == 23);
    let day = s[8..10].parse::<i64>().unwrap() - 1;
    let h = s[11..13].parse::<i64>().unwrap();
    let m = s[14..16].parse::<i64>().unwrap();
    let sec = s[17..19].parse::<i64>().unwrap();
    let ms = s[20..].parse::<i64>().unwrap();
    (((day * 24 + h) * 60 + m) * 60 + sec) * 1000 + ms
}
fn metadata(row: &[u8]) -> (i64, f64) {
    let s = std::str::from_utf8(&row[..256]).unwrap();
    let mut h = s.split_ascii_whitespace();
    assert_eq!(h.next(), Some("HEADER"));
    assert_eq!(h.next(), Some("UTC_START"));
    let t = utc_ms(h.next().unwrap());
    for key in [
        "FREQ",
        "2067600000.000000",
        "Hz",
        "BW",
        "520834.000000",
        "Hz",
        "LENGTH",
    ] {
        assert_eq!(h.next(), Some(key))
    }
    let sec = h.next().unwrap().parse::<f64>().unwrap();
    assert!(sec.is_finite() && sec > 0.);
    for key in ["s", "NCHAN", "5208", "NSUB", "60", "END"] {
        assert_eq!(h.next(), Some(key))
    }
    (t, sec)
}
fn med(p: &[f32], buf: &mut [f32]) -> (f32, f32) {
    buf.copy_from_slice(p);
    let (a, b, _) = buf.select_nth_unstable_by(N / 2, f32::total_cmp);
    let low = a.iter().copied().fold(0., f32::max);
    ((low + *b) * 0.5, (low * *b).sqrt())
}
fn db(x: f32) -> f32 {
    10. * x.log10()
}
fn powers(row: &[u8], v: &mut [f32]) {
    for (p, b) in v.iter_mut().zip(row[256..].as_chunks::<4>().0) {
        *p = f32::from_le_bytes(*b);
        assert!(p.is_finite() && *p >= 0.);
    }
}
fn argmax(x: &[f32]) -> usize {
    let mut best = 0;
    for (k, &v) in x.iter().enumerate() {
        if v > x[best] {
            best = k
        }
    }
    best
}
fn scan_one(root: &Path, i: usize) -> io::Result<(String, String)> {
    use std::fmt::Write as _;
    let data = fs::read(root.join(filename(i)))?;
    let n = data.len() / REC;
    let expected = if i + 1 == FILES {
        46 * REC + 17088
    } else {
        60 * REC
    };
    if data.len() != expected {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("unexpected size for {}", filename(i)),
        ));
    }
    let mut mean = vec![0f32; N];
    let mut scratch = mean.clone();
    let mut v = mean.clone();
    let mut out = String::new();
    let mut t0 = 0;
    let mut end = 0;
    let mut seconds = 0.;
    for (j, row) in data.as_chunks::<REC>().0.iter().enumerate() {
        let (t, sec) = metadata(row);
        if j == 0 {
            t0 = t
        }
        end = t;
        seconds += sec;
        powers(row, &mut v);
        for (s, p) in mean.iter_mut().zip(&v) {
            *s += p;
        }
        let (floor, g) = med(&v, &mut scratch);
        assert!(g > 0.);
        let threshold = g * 10f32.powf(1.4);
        let max = argmax(&v);
        write!(out, "{t} {sec} {floor} {max} {:.6}", db(v[max] / floor)).unwrap();
        for k in 1..N - 1 {
            let p = v[k];
            if p > threshold && p > v[k - 1] && p > v[k + 1] {
                let mut lo = k;
                let mut hi = k;
                while lo > 0 && v[lo - 1] >= p * 0.1 {
                    lo -= 1;
                }
                while hi + 1 < N && v[hi + 1] >= p * 0.1 {
                    hi += 1;
                }
                write!(out, " {k} {:.5} {}", db(p / g), hi + 1 - lo).unwrap();
            }
        }
        out.push('\n');
    }
    for p in &mut mean {
        *p /= n as f32
    }
    let k = argmax(&mean);
    let floor = med(&mean, &mut scratch).0;
    let rem = data.len() % REC;
    let leftover = if rem >= 256 {
        metadata(&data[n * REC..]).0
    } else {
        -1
    };
    Ok((
        format!(
            "{i},{t0},{end},{n},{seconds:.6},{floor},{k},{:.6},{rem},{leftover}",
            db(mean[k] / floor)
        ),
        out,
    ))
}
fn scan(root: &Path, dest: &Path) -> io::Result<()> {
    fs::create_dir_all(dest)?;
    let mut files = BufWriter::new(fs::File::create_new(dest.join("minutes.csv"))?);
    let mut rows = BufWriter::new(fs::File::create_new(dest.join("spectra.txt"))?);
    writeln!(
        files,
        "file,start_ms,last_ms,records,seconds,median_power,peak_channel,peak_db,unused_bytes,incomplete_start_ms"
    )?;
    const WORKERS: usize = 6;
    for block in (0..FILES).step_by(192) {
        let batches = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..WORKERS)
                .map(|j| {
                    scope.spawn(move || {
                        let from = block + 32 * j;
                        (from..(from + 32).min(FILES))
                            .map(|i| scan_one(root, i))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            threads
                .into_iter()
                .flat_map(|h| h.join().unwrap())
                .collect::<Vec<_>>()
        });
        for res in batches {
            let (info, data) = res?;
            writeln!(files, "{info}")?;
            rows.write_all(data.as_bytes())?;
        }
        if block % 1920 == 0 {
            eprintln!("{} files", (block + 192).min(FILES));
        }
    }
    files.flush()?;
    rows.flush()
}
#[path = "sband/stats.rs"]
mod stats;
fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 4 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "sband scan|report <starshield_sband> <output>",
        ));
    }
    let root = Path::new(&args[2]);
    let dest = Path::new(&args[3]);
    match args[1].as_str() {
        "scan" => scan(root, dest),
        "report" => stats::report(root, dest),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected scan or report",
        )),
    }
}
