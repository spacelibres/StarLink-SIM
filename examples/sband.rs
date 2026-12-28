//! Offline analysis for Scott Tilley's October 2025 S-band power spectra.
//! No IQ, orbit propagation or source identification.
use starlink_sim::sband::{
    FILES, N, REC, STEP, argmax, db, filename, freq, med, metadata, powers, read_file,
};
use std::{
    fs,
    io::{self, BufWriter, Write},
    path::Path,
};
fn scan_one(root: &Path, i: usize) -> io::Result<(String, String)> {
    use std::fmt::Write as _;
    let data = read_file(root, i)?;
    let n = data.len() / REC;
    let mut mean = vec![0f32; N];
    let mut scratch = mean.clone();
    let mut v = mean.clone();
    let mut out = String::new();
    let mut t0 = 0;
    let mut end = 0;
    let mut seconds = 0.;
    for (j, row) in data.as_chunks::<REC>().0.iter().enumerate() {
        let (t, sec) = metadata(row)?;
        if j == 0 {
            t0 = t
        }
        end = t;
        seconds += sec;
        powers(row, &mut v)?;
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
        metadata(&data[n * REC..])?.0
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
