use super::*;
use std::io::BufRead;
const DAY: i64 = 86_400_000;
fn time(t: i64) -> String {
    format!(
        "2025-10-{:02}T{:02}:{:02}:{:02}.{:03}Z",
        1 + t / DAY,
        t / 3600000 % 24,
        t / 60000 % 60,
        t / 1000 % 60,
        t % 1000
    )
}

fn distr(a: &mut [f64]) -> [f64; 7] {
    a.sort_unstable_by(f64::total_cmp);
    [0., 0.01, 0.1, 0.5, 0.9, 0.99, 1.].map(|p| {
        let x = (a.len() - 1) as f64 * p;
        let i = x.floor() as usize;
        a[i] + (a[x.ceil() as usize] - a[i]) * x.fract()
    })
}
#[derive(Clone, Copy, Default)]
struct Row {
    t: i64,
    sec: f64,
    k: usize,
    db: f64,
}
fn trend(part: &[Row], threshold: f64) -> Option<(f64, f64)> {
    let n = part.len() as f64;
    if part.len() != 30
        || part
            .iter()
            .any(|r| r.db <= threshold || !(0.8..=1.2).contains(&r.sec))
        || part
            .windows(2)
            .any(|w| !(800..=1200).contains(&(w[1].t - w[0].t)) || w[0].k.abs_diff(w[1].k) > 10)
    {
        return None;
    }
    let x = |r: &Row| (r.t - part[0].t) as f64 / 1000. + r.sec / 2.;
    let mx = part.iter().map(x).sum::<f64>() / n;
    let my = part.iter().map(|r| r.k as f64).sum::<f64>() / n;
    let slope = part
        .iter()
        .map(|r| (x(r) - mx) * (r.k as f64 - my))
        .sum::<f64>()
        / part.iter().map(|r| (x(r) - mx).powi(2)).sum::<f64>();
    let rms = (part
        .iter()
        .map(|r| (r.k as f64 - my - slope * (x(r) - mx)).powi(2))
        .sum::<f64>()
        / n)
        .sqrt();
    (rms <= 1.5).then_some((slope * STEP, rms * STEP))
}
pub fn report(root: &Path, dest: &Path) -> io::Result<()> {
    let input = io::BufReader::new(fs::File::open(dest.join("spectra.txt"))?);
    let mut rows = Vec::new();
    let mut hits = Vec::new();
    let mut widths = vec![];
    let mut channels = vec![0usize; N];
    let mut counts = [0usize; 5];
    let mut gaps = vec![];
    let mut totals = 0.;
    let mut last_end = 0.;
    let mut overlap = 0.;
    let mut biggest_jump = 0;
    let mut jumps = 0;
    let mut pairs = 0;
    let mut last = Row::default();
    let mut long = vec![];
    let mut short = 0;
    for l in input.lines() {
        let line = l?;
        let mut f = line.split_whitespace();
        let t: i64 = f.next().unwrap().parse().unwrap();
        let sec: f64 = f.next().unwrap().parse().unwrap();
        let _floor = f.next().unwrap();
        let k = f.next().unwrap().parse().unwrap();
        let db = f.next().unwrap().parse().unwrap();
        let r = Row { t, sec, k, db };
        if !rows.is_empty() {
            assert!(t > last.t);
            let gap = t as f64 - last_end;
            if gap > 0. {
                gaps.push((gap, t))
            } else {
                overlap -= gap;
            }
            if t - last.t <= 1200 && t - last.t >= 800 && db > 14. && last.db > 14. {
                let jump = k.abs_diff(last.k);
                jumps += usize::from(jump >= 100);
                pairs += 1;
                biggest_jump = biggest_jump.max(jump);
            }
        }
        last = r;
        totals += sec;
        last_end = t as f64 + sec * 1000.;
        if sec > 2. {
            long.push((sec, t))
        }
        if sec < 0.8 {
            short += 1;
        }
        let mut nh = 0;
        while let Some(ch) = f.next() {
            let p: usize = ch.parse().unwrap();
            let level: f64 = f.next().unwrap().parse().unwrap();
            let width: f64 = f.next().unwrap().parse().unwrap();
            if level >= 20. {
                widths.push(width)
            }
            channels[p] += 1;
            hits.push((rows.len(), p, level));
            nh += 1;
        }
        counts[nh.min(4)] += 1;
        rows.push(r);
    }
    let mut file_db = vec![];
    let mut noise = vec![];
    let mut idx = 0;
    let mut best = (0, 0.);
    let mut longfiles = vec![];
    for line in io::BufReader::new(fs::File::open(dest.join("minutes.csv"))?)
        .lines()
        .skip(1)
    {
        let l = line?;
        let a: Vec<_> = l.split(',').collect();
        let i: usize = a[0].parse().unwrap();
        let n: usize = a[3].parse().unwrap();
        let db = a[7].parse::<f64>().unwrap();
        let t0: i64 = a[1].parse().unwrap();
        assert_eq!(rows[idx].t, t0);
        assert_eq!(rows[idx + n - 1].t, a[2].parse::<i64>().unwrap());
        if i > 0 && t0 - rows[idx - 60].t > 90_000 {
            longfiles.push((i, time(rows[idx - 60].t), t0 - rows[idx - 60].t));
        }
        if db > best.1 {
            best = (i, db);
        }
        idx += n;
        file_db.push(db);
        noise.push(a[5].parse().unwrap());
    }
    assert_eq!(idx, rows.len());
    assert_eq!(file_db.len(), FILES);
    let mut dbs = rows.iter().map(|r| r.db).collect::<Vec<_>>();
    let mut lengths = rows.iter().map(|r| r.sec).collect::<Vec<_>>();
    let mut trends = vec![];
    let mut slopes = vec![];
    for (i, part) in rows.as_chunks::<30>().0.iter().enumerate() {
        if let Some((s, e)) = trend(part, 14.) {
            slopes.push(s);
            trends.push((i * 30, s, e));
        }
    }
    let mut abs = slopes.iter().map(|v| v.abs()).collect::<Vec<_>>();
    println!(
        "{} records {} -> last start {} end {} duration {:.6} h summed {:.6} h",
        rows.len(),
        time(rows[0].t),
        time(last.t),
        time(last_end.round() as i64),
        (last_end - rows[0].t as f64) / 3600000.,
        totals / 3600.
    );
    gaps.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    long.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    println!(
        "gaps >1s {} sumGap_s {} overlap_s {} max gaps {:?} long files {:?}",
        gaps.iter().filter(|x| x.0 > 1000.).count(),
        gaps.iter().map(|g| g.0).sum::<f64>() / 1000.,
        overlap / 1000.,
        &gaps[..6],
        longfiles
    );
    println!(
        "length {:?} <0.8 {short} >2 {} longest {:?}",
        distr(&mut lengths),
        long.len(),
        &long[..5]
    );
    println!(
        "file db {:?} >10 {} best {:?} {} noise {:?}",
        distr(&mut file_db.clone()),
        file_db.iter().filter(|x| **x > 10.).count(),
        best,
        time(rows[best.0 * 60].t),
        distr(&mut noise)
    );
    let strongest = rows.iter().max_by(|a, b| a.db.total_cmp(&b.db)).unwrap();
    println!(
        "row db {:?} >10/14/20/30 {:?}; strongest {} {} MHz",
        distr(&mut dbs),
        [10., 14., 20., 30.].map(|u| dbs.iter().filter(|v| **v > u).count()),
        time(strongest.t),
        freq(strongest.k)
    );
    println!(
        "local maxima {} record distribution {:?}; widths >=20dB N {} {:?}; most frequent channel {} {}MHz {} hits",
        hits.len(),
        counts,
        widths.len(),
        distr(&mut widths),
        channels
            .iter()
            .position(|v| v == channels.iter().max().unwrap())
            .unwrap(),
        freq(
            channels
                .iter()
                .position(|v| v == channels.iter().max().unwrap())
                .unwrap()
        ),
        channels.iter().max().unwrap()
    );
    let mut freqs = hits.iter().map(|(_, k, _)| freq(*k)).collect::<Vec<_>>();
    println!(
        "peaks MHz {:?} in +–50k {} +/-45k {} >center +/-0.5k {}",
        distr(&mut freqs),
        freqs.iter().filter(|f| (**f - 2067.5).abs() < 0.05).count(),
        freqs
            .iter()
            .filter(|f| (**f - 2067.5).abs() < 0.045)
            .count(),
        freqs
            .iter()
            .filter(|f| (**f - 2067.6).abs() < 0.0005)
            .count()
    );
    println!(
        "jumps >=100 bins {jumps} of {pairs} max {biggest_jump} bins, fits {} below -30 {} above 30 {} slope {:?} abs {:?}",
        trends.len(),
        slopes.iter().filter(|s| **s < -30.).count(),
        slopes.iter().filter(|s| **s > 30.).count(),
        distr(&mut slopes),
        distr(&mut abs)
    );
    let files_over10 = file_db.iter().filter(|d| **d > 10.).count();
    let mut daily = [[0usize; 7]; 14];
    let mut band = [[0usize; 4]; 521];
    let mut window = vec![vec![[0usize; 3]; 288]; 14];
    let mut seen = vec![false; rows.len()];
    let mut bounds = vec![None; rows.len()];
    let mut pk_db = vec![0.; rows.len()];
    for &(i, k, d) in &hits {
        let day = rows[i].t as usize / DAY as usize;
        daily[day][2] += 1;
        let bin = ((freq(k) - 2067.339583) * 1000.).floor() as usize;
        band[bin][0] += 1;
        band[bin][1] += usize::from(d >= 20.);
        if !seen[i] {
            daily[day][1] += 1;
            seen[i] = true;
            bounds[i] = Some((k, k));
        }
        if let Some((_, b)) = &mut bounds[i] {
            *b = k;
        }
        if d > pk_db[i] {
            pk_db[i] = d;
        }
    }
    for (i, r) in rows.iter().enumerate() {
        let day = (r.t / DAY) as usize;
        let multi = bounds[i].is_some_and(|(a, b)| (b - a) as f64 * STEP >= 2000.);
        daily[day][0] += 1;
        daily[day][3] += usize::from(multi);
        daily[day][4] += usize::from(pk_db[i] > 20.);
        daily[day][5] += usize::from(!(0.8..=1.2).contains(&r.sec));
        let w = &mut window[day][((r.t % DAY) / 300000) as usize];
        w[0] += 1;
        w[1] += usize::from(seen[i]);
        w[2] += usize::from(multi);
        let ix = ((freq(r.k) - 2067.339583) * 1000.).floor() as usize;
        band[ix][2] += 1;
        band[ix][3] += usize::from(r.db > 14.);
    }
    let mut perday = [0usize; 14];
    for (file, d) in file_db.iter().enumerate() {
        let day = (rows[file * 60].t / DAY) as usize;
        if *d > file_db[perday[day]] || rows[perday[day] * 60].t / DAY != day as i64 {
            perday[day] = file
        }
    }
    let out = dest.join("report");
    fs::create_dir_all(&out)?;
    let writer =
        |name: &str| -> io::Result<_> { Ok(BufWriter::new(fs::File::create(out.join(name))?)) };
    let mut fit = writer("drift.csv")?;
    writeln!(
        fit,
        "utc_first,utc_last,first_mhz,last_mhz,slope_hz_s,residual_rms_hz"
    )?;
    for &(i, s, e) in &trends {
        daily[(rows[i].t / DAY) as usize][6] += 1;
        writeln!(
            fit,
            "{},{},{:.7},{:.7},{s:.4},{e:.3}",
            time(rows[i].t),
            time(rows[i + 29].t),
            freq(rows[i].k),
            freq(rows[i + 29].k)
        )?;
    }
    fit.flush()?;
    let mut bins = writer("activity.csv")?;
    writeln!(
        bins,
        "utc_start,records,with_peak_14db,separated_peaks_2khz"
    )?;
    for (i, [n, active, multi]) in window.iter().flatten().enumerate() {
        writeln!(bins, "{},{n},{active},{multi}", time(i as i64 * 300000))?;
    }
    bins.flush()?;
    let mut by_day = writer("daily.csv")?;
    writeln!(
        by_day,
        "utc_day,records,with_peak_14db,peaks_14db,separated_peaks_2khz,with_peak_20db,outside_0.8_to_1.2s,drift_windows,peak_file_utc,peak_file_db"
    )?;
    for (d, r) in daily.iter().enumerate() {
        let j = perday[d];
        writeln!(
            by_day,
            "2025-10-{:02},{},{},{},{},{},{},{},{},{:.4}",
            d + 1,
            r[0],
            r[1],
            r[2],
            r[3],
            r[4],
            r[5],
            r[6],
            time(rows[j * 60].t),
            file_db[j]
        )?;
        println!(
            "day {} {:.2}% multi {:.2}% fits {} peak {:.1}",
            d + 1,
            100. * r[1] as f64 / r[0] as f64,
            100. * r[3] as f64 / r[0] as f64,
            r[6],
            file_db[j]
        );
    }
    by_day.flush()?;
    let mut files = writer("files.csv")?;
    writeln!(
        files,
        "filename,start_utc,last_start_utc,records,integration_s,median_power,peak_channel,peak_mhz,ratio_db,remaining_bytes"
    )?;
    for line in io::BufReader::new(fs::File::open(dest.join("minutes.csv"))?)
        .lines()
        .skip(1)
    {
        let l = line?;
        let a: Vec<_> = l.split(',').collect();
        writeln!(
            files,
            "{},{},{},{},{},{},{},{:.7},{},{}",
            filename(a[0].parse().unwrap()),
            time(a[1].parse().unwrap()),
            time(a[2].parse().unwrap()),
            a[3],
            a[4],
            a[5],
            a[6],
            freq(a[6].parse().unwrap()),
            a[7],
            a[8]
        )?;
    }
    files.flush()?;
    let mut by_freq = writer("frequency.csv")?;
    writeln!(
        by_freq,
        "start_mhz,stop_mhz,local_peaks_gt14,local_peaks_ge20,dominant_records,dominant_records_gt14"
    )?;
    for (i, [a, b, c, d]) in band.iter().enumerate() {
        let f = 2067.339583 + i as f64 / 1000.;
        writeln!(
            by_freq,
            "{f:.6},{:.6},{a},{b},{c},{d}",
            (f + 0.001).min(2067.860417)
        )?;
    }
    by_freq.flush()?;
    let mut bad = writer("timing.csv")?;
    writeln!(
        bad,
        "file_zero_based,row_zero_based,start_utc,integration_s,gap_from_previous_s"
    )?;
    let mut end = rows[0].t as f64;
    let mut uncovered = 0.;
    for (i, r) in rows.iter().enumerate() {
        let gap = (r.t as f64 - end) / 1000.;
        if gap.abs() > 0.1 || !(0.8..=1.2).contains(&r.sec) {
            writeln!(
                bad,
                "{},{},{},{:.6},{:.6}",
                i / 60,
                i % 60,
                time(r.t),
                r.sec,
                gap
            )?;
        }
        uncovered += gap.max(0.);
        end = end.max(r.t as f64 + r.sec * 1000.);
    }
    bad.flush()?;
    let total = |i: usize| daily.iter().map(|r| r[i]).sum::<usize>();
    let near = hits
        .iter()
        .filter(|(_, k, _)| (freq(*k) - 2067.5).abs() <= 0.05)
        .count();
    let mut ctl = vec![];
    for (offset, threshold) in [(0, 10.), (0, 14.), (0, 18.), (15, 14.)] {
        let mut v: Vec<_> = rows[offset..]
            .as_chunks::<30>()
            .0
            .iter()
            .filter_map(|r| trend(r, threshold).map(|(s, _)| s))
            .collect();
        let down = v.iter().filter(|s| **s < 0.).count();
        let d = distr(&mut v);
        ctl.push([offset as f64, threshold, v.len() as f64, down as f64, d[3]]);
    }
    let mut prominent = rows
        .iter()
        .filter(|r| r.db > 14.)
        .map(|r| freq(r.k))
        .collect::<Vec<_>>();
    let inner = rows
        .iter()
        .filter(|r| r.db > 14. && (2067.45..=2067.55).contains(&freq(r.k)))
        .map(|r| r.k)
        .collect::<Vec<_>>();
    let main_band = inner.len();
    println!(
        "uncovered_s {uncovered} multi {} >20 {} irregular {} mains {main_band}, dominant f {:?} control {:?}",
        total(3),
        total(4),
        total(5),
        distr(&mut prominent),
        ctl
    );
    println!(
        "longest gap resumes {} s interval ~= {:.6} loudest integrated {}s",
        time(gaps[0].1),
        gaps[0].0 / 1000.,
        strongest.sec
    );
    let mut top = channels.iter().enumerate().collect::<Vec<_>>();
    top.sort_by_key(|p| std::cmp::Reverse(*p.1));
    println!(
        "top bins {:?}",
        top[..6]
            .iter()
            .map(|(i, n)| (freq(*i), n))
            .collect::<Vec<_>>()
    );
    let mut slides = Vec::new();
    for i in perday {
        let t0 = rows[i * 60].t - 330000;
        let bytes = waterfall(root, &rows, t0)?;
        slides.push(format!(
            r#"[{t0},{},{:.5},"{bytes}"]"#,
            rows[i * 60].t,
            file_db[i]
        ));
    }
    let sign = slopes.iter().filter(|s| **s < 0.).count();
    let html = include_str!("report.html")
        .replace(
            "@ICON@",
            include_str!("../../assets/icon-primary.svg")
                .split_once("<svg")
                .map(|(_, s)| format!("<svg{s}"))
                .unwrap()
                .replace("#002044", "#CE43EF")
                .replace("#007bff", "#12D6B0")
                .trim(),
        )
        .replace("@DAYS@", &format!("{daily:?}"))
        .replace("@WINDOW@", &format!("{window:?}"))
        .replace("@SLIDES@", &slides.join(","))
        .replace("@SENS@", &format!("{ctl:?}"))
        .replace(
            "@TOTAL@",
            &format!(
                "{:?}",
                [
                    rows.len(),
                    total(1),
                    hits.len(),
                    near,
                    total(3),
                    trends.len(),
                    sign,
                    files_over10,
                    best.0,
                    counts[0]
                ]
            ),
        )
        .replace("@FIRST@", &time(rows[0].t))
        .replace("@LAST@", &time(end.round() as i64))
        .replace("@GAP@", &format!("{:.3}", gaps[0].0 / 1e3))
        .replace("@RESUME@", &time(gaps[0].1))
        .replace("@HOURS@", &format!("{:.3}", totals / 3600.))
        .replace("@UNCOVERED@", &format!("{uncovered:.1}"))
        .replace("@MAXTIME@", &time(strongest.t))
        .replace("@DBMAX@", &format!("{:.2}", strongest.db))
        .replace("@MAXF@", &format!("{:.6}", freq(strongest.k)))
        .replace("@FILETIME@", &time(rows[best.0 * 60].t))
        .replace("@DBFILE@", &format!("{:.2}", best.1));
    fs::write(out.join("index.html"), html)?;
    Ok(())
}
fn waterfall(root: &Path, rows: &[Row], start: i64) -> io::Result<String> {
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let first = rows.partition_point(|r| r.t < start);
    let last = rows.partition_point(|r| r.t < start + 720000);
    let mut image = vec![0u8; 720 * 200];
    let mut v = vec![0.; N];
    let mut tmp = v.clone();
    for i in first / 60..last.div_ceil(60) {
        let data = fs::read(root.join(filename(i)))?;
        for (j, row) in data.as_chunks::<REC>().0.iter().enumerate() {
            let (t, sec) = metadata(row)?;
            assert_eq!(t, rows[i * 60 + j].t);
            let x = (t - start) as f64 / 1000. + sec / 2.;
            if t < start || !(0.0..720.).contains(&x) {
                continue;
            }
            powers(row, &mut v)?;
            let (floor, _) = med(&v, &mut tmp);
            for (k, &val) in v.iter().enumerate() {
                let pos = (freq(k) - 2067.45) * 2000.;
                if !(0.0..200.).contains(&pos) {
                    continue;
                }
                let y = 199 - pos as usize;
                let p = &mut image[y * 720 + x as usize];
                *p = (*p).max(1 + (db(val / floor) * 2.).round().clamp(0., 62.) as u8);
            }
        }
    }
    Ok(image.iter().map(|p| CHARS[*p as usize] as char).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn time_and_frequency_units() {
        let t = "2025-10-14T02:53:37.092";
        assert_eq!(
            time(starlink_sim::sband::timestamp(t).unwrap() / 1000),
            format!("{t}Z")
        );
        assert!((freq(2603) + freq(2604) - 4135.2).abs() < 1e-9);
        assert!((1e6 * (freq(1) - freq(0)) - STEP).abs() < 1e-6);
    }
    #[test]
    fn rising_and_falling_tracks_are_treated_equally() {
        for sign in [-1, 1] {
            let mut r: Vec<_> = (0..30)
                .map(|j| Row {
                    t: j * 1000,
                    sec: 1.,
                    k: (1300 + j * sign * 3) as usize,
                    db: 19.,
                })
                .collect();
            let (s, e) = trend(&r, 14.).unwrap();
            assert!((s - 3. * STEP * sign as f64).abs() < 1e-9 && e < 1e-9);
            assert!(trend(&r, 20.).is_none());
            r[10].k += 150;
            assert!(trend(&r, 14.).is_none());
            r[10].k -= 150;
            r[12].t += 3500;
            assert!(trend(&r, 14.).is_none());
        }
    }
    #[test]
    fn every_spectrum_has_a_new_header() {
        let mut bytes = vec![0; REC * 2 + 17088];
        for i in 0..2 {
            let text = format!(
                "HEADER\nUTC_START 2025-10-02T01:02:0{i}.001\nFREQ 2067600000.000000 Hz\nBW 520834.000000 Hz\nLENGTH 1.000000 s\nNCHAN 5208\nNSUB 60\nEND\n"
            );
            bytes[i * REC..i * REC + text.len()].copy_from_slice(text.as_bytes());
            bytes[i * REC + 256..i * REC + 260].copy_from_slice(&(i as f32 + 2.).to_le_bytes());
        }
        let (rows, tail) = bytes.as_chunks::<REC>();
        assert_eq!(tail.len(), 17088);
        assert_eq!(
            metadata(&rows[1]).unwrap().0 - metadata(&rows[0]).unwrap().0,
            1000
        );
        let mut p = vec![0.; N];
        powers(&rows[1], &mut p).unwrap();
        assert_eq!(p[0], 3.);
    }
    #[test]
    fn power_median_and_log_median_are_distinct() {
        let mut x = vec![1.; N];
        x[N / 2..].fill(9.);
        assert_eq!(med(&x, &mut vec![0.; N]), (5., 3.));
        assert_eq!(distr(&mut [1., 4., 2., 3.])[3], 2.5);
    }
}
