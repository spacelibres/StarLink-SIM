use crate::{
    paint::*,
    replay::{self, Replay},
    scene,
};
use starlink_sim::{Capture, Frame, N, Profile};
pub fn spectrum(
    d: &Canvas,
    capture: Option<&Capture>,
    time: f64,
    hold: bool,
    replay: Option<(&Replay, &[Capture])>,
) {
    let real = capture.is_some();
    let (x, y, w, h) = (82., 145., 1194., 154.);
    d.block(16., 76., 1308., 273., PANEL);
    d.txt(
        33.,
        108.,
        26.,
        FG,
        if replay.is_some() {
            d.tr("Virtual IF")
        } else if real {
            d.tr("Baseband")
        } else {
            d.tr("IF spectrum")
        },
    );
    let (s, peak, center, span) = if let Some((r, cs)) = replay {
        d.num(
            201.,
            109.,
            21.,
            DIM,
            "dBr   /   8 × 250 MHz   /   976.5625 kHz",
        );
        d.num(753., 109., 22., FG, format!("{time:.3} ms"));
        let (s, p) = r.spectrum(cs, time);
        (s, p, 1228.8, 2000.)
    } else if let Some(c) = capture {
        let i = c.index(time);
        let rate = c.profile.spec().3;
        let unit = if c.profile == Profile::Ut {
            "dBFS"
        } else {
            "dB re 1"
        };
        d.num(
            201.,
            109.,
            21.,
            DIM,
            format!(
                "{unit}/bin   /   FFT 2048   /   {:.5} kHz",
                rate * 1000. / N as f64
            ),
        );
        d.num(753., 109., 22., FG, format!("{time:.3} ms"));
        (c.spectra[i].clone(), c.peak(i, 64), 0., rate)
    } else {
        d.num(
            201.,
            109.,
            22.,
            DIM,
            "dBFS/bin   /   FFT 2048   /   1.2 MHz",
        );
        d.num(753., 109., 22., FG, format!("{time:05.2} s"));
        let (a, b) = scene::overview(time);
        (a, b, 1228.8, 2000.)
    };
    d.line(941., 108., 966., 108., 4., MINT);
    d.txt(976., 108., 21., FG, d.tr("Now"));
    d.line(1073., 108., 1098., 108., 4., if hold { GOLD } else { GRID });
    d.txt(
        1108.,
        108.,
        21.,
        if hold { FG } else { DIM },
        d.tr("Peak hold"),
    );
    d.num(1254., 108., 21., DIM, "MHz");
    d.block(x, y, w, h, PLOT);
    for k in 0..=8 {
        let u = x + k as f32 * w / 8.;
        d.line(u, y, u, y + h, 1.25, GRID);
        let freq = center + (k as f64 / 8. - 0.5) * span;
        d.mid(
            u,
            y + h + 23.,
            20.,
            FG,
            if real {
                format!("{freq:.2}")
            } else {
                format!("{freq:.1}")
            },
        );
        if let Some(&channel) = CH.get(k) {
            d.line(
                u,
                y - 6.,
                u + w / 8. - 3.,
                y - 6.,
                3.5,
                if real { MINT } else { channel },
            );
        }
    }
    for k in 0..=6 {
        let v = y + k as f32 * h / 6.;
        d.line(x, v, x + w, v, 1.25, GRID);
        d.num(
            27.,
            v,
            20.,
            DIM,
            format!("{:>4}", if replay.is_some() { -10 * k } else { -20 * k }),
        );
    }
    for (bins, color, width) in [(&peak, GOLD, 1.65), (&s, MINT, 1.95)] {
        if !hold && color == GOLD {
            continue;
        }
        let pts = bins
            .iter()
            .enumerate()
            .map(|(i, v)| {
                d.pt(
                    x + w * (i as f32 / bins.len() as f32),
                    y + h * (-v / if replay.is_some() { 60. } else { 120. }).clamp(0., 1.),
                )
            })
            .collect();
        d.trace(pts, width, color);
    }
}
pub struct Row<'a> {
    capture: Option<&'a Capture>,
    pub label: String,
    pub sub: String,
    pub color: Ink,
    pub f: Option<&'a Frame>,
    pub history: Vec<f32>,
    pub power: f32,
    pub age: String,
    pub current: bool,
    pub idx: usize,
}
pub fn rows<'a>(
    captures: &'a [Capture],
    raw: Option<&'a Capture>,
    time: f64,
    replay: Option<&Replay>,
) -> Vec<Row<'a>> {
    if let Some(r) = replay {
        return (0..8)
            .map(|i| {
                let (c, t) = replay::cursor(captures, i, time);
                let f = c.at(t).checked_sub(1).map(|j| &c.frames[j]);
                let history = r.0[i % 2].history(c, c.index(t));
                Row {
                    capture: Some(c),
                    label: format!("CH {:02}", i + 1),
                    sub: format!("{} M", c.profile.spec().3),
                    color: CH[i],
                    f,
                    power: *history.last().unwrap(),
                    history,
                    age: f.map_or_else(String::new, |v| format!("{:.2} ms", t - v.time_ms)),
                    current: f.is_some_and(|v| t - v.time_ms < 1000. / 750.),
                    idx: i,
                }
            })
            .collect();
    }
    if let Some(c) = raw {
        let n = c.at(time);
        let start = n.saturating_sub(8);
        return (start..n)
            .map(|i| {
                let f = &c.frames[i];
                let end = c.index(f.time_ms);
                let span = (c.profile.spec().3 * 1000. / N as f64).round() as usize;
                let history = c.power[(end + 1).saturating_sub(span)..=end].to_vec();
                Row {
                    capture: Some(c),
                    label: format!("F {:02}", i + 1),
                    sub: format!("{:.3}", f.time_ms),
                    color: CH[i % 8],
                    f: Some(f),
                    history,
                    power: c.power[end],
                    age: format!("{:.2} ms", time - f.time_ms),
                    current: i + 1 == n,
                    idx: i,
                }
            })
            .collect();
    }
    (0..8)
        .map(|i| {
            let current = scene::live(i, time);
            let age = scene::age(i, time)
                .map(|a| {
                    if current {
                        format!("{} ms", 10 + ((time * 1000.) as usize + i * 21) % 52)
                    } else {
                        format!("{} s", a as u32)
                    }
                })
                .unwrap_or_default();
            let history = (0..=600)
                .map(|j| {
                    scene::level(i, time - 60. + j as f64 / 10.)
                        + scene::noise(j + i as u32 * 601 + (time * 10.) as u32) * 1.6
                })
                .collect();
            Row {
                capture: None,
                label: format!("CH {:02}", i + 1),
                sub: format!("{:.1}", 353.8 + 250. * i as f64),
                color: CH[i],
                f: scene::sample(captures, i, time),
                history,
                power: scene::level(i, time),
                age,
                current,
                idx: i,
            }
        })
        .collect()
}
pub fn table(
    d: &Canvas,
    raw: Option<&Capture>,
    rows: &[Row],
    sel: usize,
    hover: Option<usize>,
    eight: bool,
    allocation: Option<usize>,
) {
    let real = raw.is_some();
    let y = 378.;
    d.txt(
        32.,
        y,
        21.,
        FG,
        if eight {
            "MS/s"
        } else if real {
            d.tr("F / ms")
        } else {
            d.tr("Ch.")
        },
    );
    d.txt(142., y, 22., FG, d.tr("Power history"));
    d.txt(
        326.,
        y,
        20.,
        DIM,
        if eight {
            d.tr("~1 ms   /   source peak ref.")
        } else if real {
            d.tr("~1 ms to PSS")
        } else {
            d.tr("60 s    /    15 s per division")
        },
    );
    d.mid(
        798.,
        y,
        20.,
        DIM,
        if eight {
            "dBr"
        } else if raw.is_some_and(|c| c.profile == Profile::Legacy) {
            "dB re 1"
        } else {
            "dBFS"
        },
    );
    d.mid(
        911.,
        y,
        21.,
        FG,
        if allocation.is_some() {
            "I/Q · MCS"
        } else {
            d.tr("I / Q")
        },
    );
    d.txt(997., y, 21., FG, d.tr("Sat. ID"));
    d.txt(1170., y, 21., FG, d.tr("Last RX"));
    for j in 0..8 {
        let y = 404. + j as f32 * 76.;
        let row = rows.get(j);
        let picked = row.is_some_and(|r| r.idx == sel);
        d.block(
            16.,
            y,
            1308.,
            73.,
            if picked {
                rgb(0x315d54)
            } else if hover == Some(j) {
                rgb(0x265148)
            } else if j % 2 == 0 {
                PANEL
            } else {
                rgb(0x14332d)
            },
        );
        let Some(r) = row else {
            d.mid(670., y + 36., 20., GRID, "—");
            continue;
        };
        if picked {
            d.block(16., y, 6., 73., r.color)
        }
        d.num(34., y + 21., 25., r.color, &r.label);
        d.num(34., y + 52., 22., FG, &r.sub);
        d.block(142., y + 5., 606., 63., PLOT);
        for k in 0..=4 {
            let u = 142. + 151.5 * k as f32;
            d.line(u, y + 5., u, y + 68., 1.15, GRID);
        }
        d.line(142., y + 36., 748., y + 36., 1., GRID);
        let pts = r
            .history
            .iter()
            .enumerate()
            .map(|(k, v)| {
                d.pt(
                    748. - 606. * (r.history.len() - 1 - k) as f32
                        / if eight {
                            (if r.idx % 2 == 0 { 250. } else { 480. } * 1000f32 / N as f32).round()
                                - 1.
                        } else {
                            raw.map_or(600., |c| {
                                (c.profile.spec().3 as f32 * 1000. / N as f32).round() - 1.
                            })
                        },
                    y + 5.
                        + 63.
                            * (if eight {
                                (2. - v) / 24.
                            } else {
                                (-v - 5.) / 96.
                            })
                            .clamp(0., 1.),
                )
            })
            .collect();
        d.trace(pts, if real || eight { 1.55 } else { 3. }, r.color);
        d.mid(
            796.,
            y + 36.,
            23.,
            FG,
            if real || eight {
                format!("{:.1}", r.power)
            } else {
                format!("{:.0}", r.power)
            },
        );
        let tint = if r.current { r.color } else { DIM };
        let a = r.f.and_then(|f| {
            allocation.map(|index| &f.ofdm.allocations[index.min(f.ofdm.allocations.len() - 1)])
        });
        d.scatter(
            846.,
            y + 5.,
            false,
            a.map(|a| a.points.as_slice())
                .or_else(|| r.f.map(|f| f.points.as_slice())),
            tint,
        );
        if let Some(f) = r.f {
            d.num(998., y + 21., 25., FG, f.id);
            let status = if real || eight {
                if r.current {
                    d.tr("Now")
                } else {
                    d.tr("Hist.")
                }
            } else if r.current {
                d.tr("Live")
            } else {
                d.tr("Past")
            };
            if r.current {
                d.block(1096., y + 17., 8., 8., r.color)
            }
            if let Some(a) = a {
                d.num(1111., y + 21., 20., tint, format!("M{}", a.mcs))
            } else {
                d.txt(1111., y + 21., 20., tint, status);
            }
            d.num(1190., y + 21., 20., tint, &r.age);
            d.num(998., y + 52., 23., tint, &f.gps);
        } else {
            d.num(998., y + 21., 24., DIM, "--");
            d.num(998., y + 52., 21., DIM, "GPS   --");
            d.txt(1170., y + 21., 20., DIM, d.tr("No RX"));
        }
    }
}
pub fn detail(
    d: &Canvas,
    r: Option<&Row>,
    raw: bool,
    pinned: Option<bool>,
    t: f64,
    allocation: Option<usize>,
    beam: Option<bool>,
) {
    d.block(1344., 76., 560., 933., PANEL);
    let x = 1362.;
    let col = r.map_or(MINT, |r| r.color);
    let f = r.and_then(|r| r.f);
    let value = if r.is_some_and(|r| r.current) {
        col
    } else {
        DIM
    };
    d.txt(
        x,
        111.,
        29.,
        FG,
        if allocation.is_some() {
            "OFDM"
        } else {
            d.tr("Broadcast")
        },
    );
    d.num(1538., 111., 27., col, r.map_or("--", |r| r.label.as_str()));
    d.txt(
        1652.,
        111.,
        21.,
        DIM,
        if pinned.is_none() {
            "IQ"
        } else if pinned == Some(true) {
            d.tr("Pin")
        } else {
            d.tr("Auto")
        },
    );
    d.block(1748., 91., 138., 40., rgb(0x23574a));
    d.mid(
        1817.,
        111.,
        20.,
        MINT,
        if allocation.is_some() {
            d.tr("State [O]")
        } else {
            "OFDM [O]"
        },
    );
    if let Some(i) = allocation {
        if let Some(frame) = f {
            physical(d, frame, i, value)
        } else {
            d.mid(1624., 520., 26., DIM, d.tr("No complete frame"))
        }
        return;
    }
    if let Some(bits) = beam {
        if let Some((frame, capture)) = f.zip(r.and_then(|row| row.capture)) {
            if bits {
                beam_table(d, frame, capture)
            } else {
                beam_summary(d, frame, capture)
            }
        } else {
            d.mid(1624., 520., 23., DIM, d.tr("No complete frame"));
        }
        return;
    }
    for y in [146., 487., 658.] {
        d.line(x, y, 1886., y, 1.35, GRID);
    }
    d.num(x, 173., 23., FG, "MCS 5   /   BPSK");
    d.txt(
        1620.,
        173.,
        21.,
        DIM,
        if f.is_some() {
            d.tr("Equalized   /   256 pts")
        } else {
            d.tr("No sample")
        },
    );
    d.scatter(x, 202., true, f.map(|f| f.points.as_slice()), value);
    d.txt(x, 413., 21., DIM, d.tr("Sat. ID"));
    d.txt(1535., 413., 21., DIM, d.tr("GPS time  /  s"));
    d.num(
        x,
        451.,
        30.,
        value,
        f.map_or("--".into(), |s| s.id.to_string()),
    );
    d.num(1535., 451., 26., FG, f.map_or("--", |s| s.gps.as_str()));
    d.txt(x, 520., 23., FG, d.tr("Position   ECEF / m"));
    d.txt(1645., 520., 23., FG, d.tr("Velocity   /   m/s"));
    for (j, axis) in ["X", "Y", "Z"].iter().enumerate() {
        let y = 558. + j as f32 * 34.;
        for (u, s) in [
            (x, f.map(|s| format!("{:.1}", s.xyz[j]))),
            (1645., f.map(|s| format!("{:.2}", s.velocity[j]))),
        ] {
            d.num(u, y, 22., DIM, axis);
            d.num(u + 34., y, 23., FG, s.unwrap_or("--".into()));
        }
    }
    d.txt(x, 689., 21., DIM, d.tr("Subpoint   /   lat, lon, altitude"));
    for (j, u) in [x, 1537., 1727.].iter().enumerate() {
        d.num(
            *u,
            724.,
            23.,
            FG,
            f.map_or("--".into(), |s| {
                if j == 2 {
                    format!("{:.2} km", s.geo[j])
                } else {
                    format!("{:.5}", s.geo[j])
                }
            }),
        );
    }
    d.txt(
        x,
        769.,
        21.,
        DIM,
        d.tr("Beam center candidate   /   lat, lon"),
    );
    for (j, u) in [x, 1625.].iter().enumerate() {
        d.num(
            *u,
            804.,
            24.,
            value,
            f.and_then(|s| s.ground)
                .map_or("--".into(), |g| format!("{:.6}", g[j])),
        );
    }
    d.txt(x, 846., 21., DIM, d.tr("Region candidate"));
    let region = match f.and_then(|s| s.ground) {
        Some([a, b]) if (a - 30.281491).abs() < 0.00001 && (b + 97.623993).abs() < 0.00001 => "US",
        Some([a, b]) if (a - 50.292173).abs() < 0.00001 && (b - 35.857573).abs() < 0.00001 => "UA",
        _ => "--",
    };
    if raw {
        d.num(x + 330., 846., 21., FG, region);
        d.num(x + 434., 846., 20., MINT, "[B] +");
        d.line(x, 866., 1886., 866., 1., GRID);
        d.txt(
            x,
            889.,
            21.,
            MINT,
            d.tr("Future beam allocation candidates"),
        );
        if let Some((frame, c)) = f.zip(r.and_then(|row| row.capture))
            && let Some(a) = frame.ofdm.clock.after_ground.as_ref()
        {
            d.txt(x, 921., 19., DIM, d.tr("Adjacent byte"));
            d.num(x + 264., 921., 20., FG, period_text(a));
            if let Some(next) = c.beam_candidates(frame).first() {
                d.txt(x, 953., 19., DIM, d.tr("Next candidate"));
                d.num(
                    x + 220.,
                    953.,
                    21.,
                    FG,
                    format!("F {}   +{:.2} ms", next.counter, next.delay_ms),
                );
                let (label, col) = reference_label(d, next.check);
                d.txt(x, 985., 20., col, label);
                d.num(
                    x + 275.,
                    985.,
                    19.,
                    DIM,
                    format!("F {} → {}", frame.ofdm.clock.counter, next.counter),
                );
            } else {
                d.txt(x, 963., 20., GOLD, d.tr("No eligible slot"))
            }
            return;
        }
        d.mid(1624., 949., 20., DIM, d.tr("No sample"));
        return;
    }
    d.line(x, 905., 1886., 905., 1.35, GRID);
    d.num(x, 876., 23., FG, region);
    {
        // Approximate visible receiver throughput, not a decoded frame sequence.
        let seq = scene::counters(t)[2];
        let count = r.filter(|r| r.f.is_some()).map(|r| {
            let (start, end) = scene::WINDOWS[r.idx];
            ((t.min(end) - start) * 750.).round() as u32
        });
        d.txt(x, 936., 21., DIM, d.tr("Channel total"));
        d.num(
            1524.,
            936.,
            22.,
            FG,
            count.map_or("--".to_string(), |n| format!("~{n}")),
        );
        d.num(1748., 936., 21., value, r.map_or("", |r| r.age.as_str()));
        d.num(x, 977., 22., DIM, "SEQ");
        d.num(x + 63., 977., 22., FG, format!("~{seq}"));
    }
    d.num(1662., 977., 22., DIM, "CW");
    d.num(
        1720.,
        977.,
        22.,
        FG,
        f.map_or("--".into(), |s| s.cw.to_string()),
    );
}

fn reference_label(d: &Canvas, state: starlink_sim::ReferenceCheck) -> (&'static str, Ink) {
    use starlink_sim::ReferenceCheck::*;
    match state {
        Same => (d.tr("Same reference"), MINT),
        Changed => (d.tr("Reference changed"), GOLD),
        Outside => (d.tr("Beyond last frame"), DIM),
        Unmatched => (d.tr("No match"), DIM),
    }
}
fn period_text(a: &starlink_sim::ofdm::AfterGround) -> String {
    let r = a.period(0);
    let p = r.period.map_or("—".to_owned(), |v| v.to_string());
    format!("{} (0x{:02X}) → {p}", r.byte, r.byte)
}

fn beam_summary(d: &Canvas, f: &Frame, c: &Capture) {
    use starlink_sim::ReferenceCheck;
    let x = 1362.;
    let t = &f.ofdm.clock;
    let Some(a) = &t.after_ground else {
        d.mid(1624., 520., 20., DIM, d.tr("No sample"));
        return;
    };
    let candidates = c.beam_candidates(f);
    let same = candidates
        .iter()
        .filter(|r| r.check == ReferenceCheck::Same)
        .count();
    let changed = candidates
        .iter()
        .filter(|r| r.check == ReferenceCheck::Changed)
        .count();
    d.txt(
        x,
        169.,
        24.,
        MINT,
        d.tr("Future beam allocation candidates"),
    );
    d.num(x + 395., 169., 21., FG, format!("F {}", t.counter));
    d.block(x, 197., 524., 110., PLOT);
    d.txt(x + 12., 221., 20., DIM, d.tr("Adjacent byte"));
    d.num(x + 273., 221., 23., FG, period_text(a));
    let h3 = starlink_sim::doppler::predict(f, None)
        .and_then(|p| p.compatible_h3_centers.into_iter().next())
        .map_or("—".to_owned(), |(_, id)| id);
    d.txt(x + 12., 258., 20., DIM, d.tr("Region candidate"));
    d.num(x + 258., 258., 21., FG, format!("H3 {h3}"));
    if let Some([lat, lon]) = f.ground {
        d.num(
            x + 12.,
            289.,
            21.,
            FG,
            format!(
                "{:.6}° {}      {:.6}° {}",
                lat.abs(),
                if lat >= 0. { "N" } else { "S" },
                lon.abs(),
                if lon >= 0. { "E" } else { "W" }
            ),
        );
    }
    let r = a.period(t.counter);
    d.txt(x, 332., 20., DIM, d.tr("Countdown boundary"));
    let label = match (r.boundary, r.delay_ms) {
        (Some(n), Some(ms)) => format!("F {n}   +{ms:.2} ms"),
        _ if r.state == starlink_sim::period::State::Reload => {
            format!("{}  K = {}", d.tr("Reload"), r.k)
        }
        _ => format!("—   W = 0x{:04X}", r.word),
    };
    d.num(
        x + 220.,
        332.,
        21.,
        if r.state == starlink_sim::period::State::Aligned {
            MINT
        } else {
            GOLD
        },
        label,
    );
    if let Some(first) = candidates.first() {
        d.txt(x, 364., 20., DIM, d.tr("Next candidate"));
        d.num(
            x + 220.,
            364.,
            24.,
            GOLD,
            format!("F {}   +{:.2} ms", first.counter, first.delay_ms),
        );
    } else {
        d.txt(x, 364., 21., GOLD, d.tr("No eligible slot"));
    }
    d.block(x, 392., 524., 40., GRID);
    for (dx, title) in [
        (8., d.tr("Frame")),
        (98., d.tr("Delay")),
        (169., "ms"),
        (215., d.tr("Value (byte)")),
        (299., d.tr("Result")),
    ] {
        d.txt(x + dx, 412., 18., FG, title);
    }
    for (i, cand) in candidates.iter().enumerate() {
        let y = 458. + i as f32 * 34.;
        if i % 2 == 0 {
            d.block(x, y - 16., 524., 32., PLOT);
        }
        d.num(x + 8., y, 21., FG, cand.counter);
        d.num(x + 108., y, 21., FG, format!("{:.2}", cand.delay_ms));
        d.num(
            x + 211.,
            y,
            21.,
            FG,
            cand.observed_byte.map_or("—".to_owned(), |v| v.to_string()),
        );
        let (label, col) = reference_label(d, cand.check);
        d.txt(x + 299., y, 18., col, label);
    }
    if candidates.is_empty() {
        d.num(
            x,
            477.,
            21.,
            DIM,
            format!(
                "K = {}     J = {}     W = 0x{:04X}",
                t.countdown.unwrap_or_default(),
                t.groups.unwrap_or_default(),
                a.timing_word
            ),
        );
        d.txt(x, 528., 19., FG, d.tr("Check complete groups before K."));
    }
    d.line(x, 866., 1886., 866., 1., GRID);
    d.txt(
        x,
        895.,
        19.,
        MINT,
        format!("{}  {}", d.tr("Same reference"), same),
    );
    d.txt(
        x + 257.,
        895.,
        19.,
        GOLD,
        format!("{}  {}", d.tr("Reference changed"), changed),
    );
    d.txt(x, 939., 18., DIM, d.tr("Bytes come from later frames."));
    d.txt(x, 977., 20., MINT, d.tr("Raw bits [D]"));
    d.num(x + 246., 977., 19., FG, "←  F  →      [B]  −");
}

fn beam_table(d: &Canvas, f: &Frame, c: &Capture) {
    let x = 1362.;
    let t = &f.ofdm.clock;
    d.txt(
        x,
        169.,
        23.,
        MINT,
        d.tr("Future beam allocation candidates"),
    );
    let Some(a) = &t.after_ground else {
        d.mid(1624., 520., 22., DIM, d.tr("No sample"));
        return;
    };
    d.num(
        x,
        207.,
        21.,
        FG,
        format!(
            "F {}    +0 {:02X}    W {:04X}    K {}  J {}",
            t.counter,
            a.adjacent_byte,
            a.timing_word,
            t.countdown.unwrap_or_default(),
            t.groups.unwrap_or_default()
        ),
    );
    d.num(x, 239., 20., DIM, {
        let r = a.period(t.counter);
        match (r.period, r.phase) {
            (Some(p), Some(phase)) => format!(
                "F % {p} = {phase}    F+K = {}    ID {}",
                r.boundary.map_or("—".to_owned(), |b| b.to_string()),
                f.id
            ),
            _ => format!("ID {}", f.id),
        }
    });
    d.block(x, 263., 524., 34., PLOT);
    d.num(
        x + 8.,
        280.,
        19.,
        FG,
        " i    hex    F+4i      +0    +1    +2    +3",
    );
    for (i, &n) in a.slot_nibbles.iter().enumerate() {
        let y = 319. + i as f32 * 36.;
        let base = t.counter + 4 * i as u64;
        let available = a.candidate(i * 4).is_some();
        d.num(
            x + 8.,
            y,
            20.,
            if available { FG } else { DIM },
            format!("{i:02}     {n:X}    {base:5}"),
        );
        for bit in 0..4 {
            let delta = 4 * i + bit;
            let on = (n >> bit) & 1;
            let at = x + 248. + bit as f32 * 69.;
            let obs = c.atlas().find(|next| {
                next.ofdm.clock.counter == base + bit as u64 && f.slot_match(next).is_some()
            });
            let fill = if !available {
                PLOT
            } else if on == 1 {
                PRIMARY
            } else {
                GRID
            };
            d.block(at, y - 15., 63., 30., fill);
            let mark = match obs.and_then(|next| next.ground.zip(f.ground)) {
                Some((p, q)) if p == q => "=",
                Some(_) => "≠",
                None => "",
            };
            let col = match a.candidate(delta) {
                Some(true) => BG,
                Some(false) => FG,
                None => DIM,
            };
            d.mid(at + 31., y, 19., col, format!("{on} {mark}"));
        }
    }
    d.line(x, 819., 1886., 819., 1., GRID);
    d.txt(
        x,
        842.,
        19.,
        MINT,
        d.tr("Mint = candidate. Dim = outside test."),
    );
    d.txt(
        x,
        874.,
        19.,
        FG,
        d.tr("Observed reference   = same   ≠ changed"),
    );
    d.txt(x, 909., 18., DIM, d.tr("Sample time"));
    d.num(
        x + 205.,
        909.,
        18.,
        FG,
        format!("{:.4} ms  CW {}", f.time_ms, f.cw),
    );
    d.num(
        x,
        942.,
        19.,
        DIM,
        format!("CFO {:+.1} Hz   ΔF = 4i + d", f.cfo_hz),
    );
    d.num(x, 980., 21., MINT, "[D]  ↩     ←  F  →      [B]  −");
}

fn physical(d: &Canvas, f: &Frame, index: usize, col: Ink) {
    let phy = &f.ofdm;
    let index = index.min(phy.allocations.len() - 1);
    let a = &phy.allocations[index];
    let clk = &phy.clock;
    let x = 1362.;
    for y in [146., 485., 842.] {
        d.line(x, y, 1886., y, 1.35, GRID)
    }
    d.num(
        x,
        173.,
        23.,
        FG,
        format!("MCS {}  /  {}", a.mcs, a.modulation),
    );
    d.num(
        1650.,
        173.,
        20.,
        DIM,
        format!("256 IQ   RMS {:.3}", a.nearest_rms.unwrap_or_default()),
    );
    d.scatter(x, 202., true, Some(&a.points), col);
    d.num(x, 408., 22., MINT, "H1 + H2   CRC8 OK");
    d.num(
        1625.,
        408.,
        21.,
        FG,
        format!("RE {}..{}", phy.h2_start, phy.h2_end),
    );
    d.num(x, 451., 22., FG, format!("GPS  {}", f.gps));
    d.num(1734., 451., 21., col, format!("F {:05}", clk.counter));
    for (x, label) in [
        (1395., "MCS"),
        (1500., "Mod."),
        (1650., "RE [a,b)"),
        (1827., "FEC OK"),
    ] {
        d.mid(x, 515., 20., DIM, label)
    }
    for (j, a) in phy.allocations.iter().enumerate() {
        let y = 557. + j as f32 * 46.;
        if j == index {
            d.block(x, y - 21., 524., 42., rgb(0x315d54));
            d.block(x, y - 21., 4., 42., col)
        }
        d.mid(1395., y, 22., FG, a.mcs.to_string());
        d.mid(1500., y, 19., FG, &a.modulation);
        d.mid(1650., y, 19., FG, format!("{}..{}", a.start, a.stop));
        d.mid(
            1827.,
            y,
            21.,
            if a.passed() == a.words { MINT } else { GOLD },
            format!("{}/{}", a.passed(), a.words),
        );
    }
    d.txt(x, 830., 18., DIM, d.tr("Select a row or use up / down"));
    d.num(
        x,
        872.,
        21.,
        FG,
        format!(
            "K/N   {}/{}    RE/CW  {}",
            a.systematic_bits, a.coded_bits, a.resources_per_word
        ),
    );
    d.num(
        x,
        911.,
        20.,
        FG,
        format!(
            "T0  {} s    Δ  {}/27 ns",
            clk.anchor_gps_s, clk.residual_27ths_ns
        ),
    );
    d.num(
        x,
        947.,
        20.,
        FG,
        format!(
            "540 MHz  {}    RE?  {}",
            clk.correction_ticks_540mhz, phy.unassigned
        ),
    );
    d.txt(x, 983., 19., GOLD, d.tr("FEC per codeword"));
}
