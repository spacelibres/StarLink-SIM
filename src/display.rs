use crate::{paint::*, scene};
use starlink_sim::{Capture, Frame, N, Profile};
pub fn spectrum(d: &Canvas, capture: Option<&Capture>, time: f64, hold: bool) {
    let real = capture.is_some();
    let (x, y, w, h) = (82., 145., 1194., 154.);
    d.block(16., 76., 1308., 273., PANEL);
    d.txt(
        33.,
        108.,
        26.,
        FG,
        if real {
            d.l("基带频谱", "Baseband", "Banda base")
        } else {
            d.l("中频频谱", "IF spectrum", "Espectro FI")
        },
    );
    let (s, peak, center, span) = if let Some(c) = capture {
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
    d.txt(976., 108., 21., FG, d.l("瞬时", "Now", "Actual"));
    d.line(1073., 108., 1098., 108., 4., if hold { GOLD } else { GRID });
    d.txt(
        1108.,
        108.,
        21.,
        if hold { FG } else { DIM },
        d.l("峰值保持", "Peak hold", "Máximo"),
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
        if k < 8 {
            d.line(
                u,
                y - 6.,
                u + w / 8. - 3.,
                y - 6.,
                3.5,
                if real { MINT } else { CH[k] },
            );
        }
    }
    for k in 0..=6 {
        let v = y + k as f32 * h / 6.;
        d.line(x, v, x + w, v, 1.25, GRID);
        d.num(27., v, 20., DIM, format!("{:>4}", -20 * k));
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
                    y + h * (-v / 120.).clamp(0., 1.),
                )
            })
            .collect();
        d.trace(pts, width, color);
    }
}
pub struct Row<'a> {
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
pub fn rows<'a>(captures: &'a [Capture], raw: Option<&'a Capture>, time: f64) -> Vec<Row<'a>> {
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
pub fn table(d: &Canvas, raw: Option<&Capture>, rows: &[Row], sel: usize, hover: Option<usize>) {
    let real = raw.is_some();
    let y = 378.;
    d.txt(
        32.,
        y,
        21.,
        FG,
        if real {
            d.l("帧 / ms", "F / ms", "F / ms")
        } else {
            d.l("通道", "Ch.", "Canal")
        },
    );
    d.txt(
        142.,
        y,
        22.,
        FG,
        d.l("功率历史", "Power history", "Potencia"),
    );
    d.txt(
        326.,
        y,
        20.,
        DIM,
        if real {
            d.l("帧起点前约 1 ms", "~1 ms to PSS", "~1 ms hasta PSS")
        } else {
            d.l(
                "60 s    /    每格 15 s",
                "60 s    /    15 s per division",
                "60 s    /    15 s por división",
            )
        },
    );
    d.mid(
        798.,
        y,
        20.,
        DIM,
        if raw.is_some_and(|c| c.profile == Profile::Legacy) {
            "dB re 1"
        } else {
            "dBFS"
        },
    );
    d.mid(911., y, 21., FG, d.l("星座", "I / Q", "I / Q"));
    d.txt(997., y, 21., FG, d.l("星号候选", "Sat. ID", "Satélite"));
    d.txt(1170., y, 21., FG, d.l("最近接收", "Last RX", "Última RX"));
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
                rgb(0x334f73)
            } else if hover == Some(j) {
                rgb(0x2a415f)
            } else if j % 2 == 0 {
                PANEL
            } else {
                rgb(0x1d2c45)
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
                        / raw.map_or(600., |c| {
                            (c.profile.spec().3 as f32 * 1000. / N as f32).round() - 1.
                        }),
                    y + 5. + 63. * ((-v - 5.) / 96.).clamp(0., 1.),
                )
            })
            .collect();
        d.trace(pts, if real { 1.55 } else { 3. }, r.color);
        d.mid(
            796.,
            y + 36.,
            23.,
            FG,
            if real {
                format!("{:.1}", r.power)
            } else {
                format!("{:.0}", r.power)
            },
        );
        let tint = if r.current { r.color } else { DIM };
        d.scatter(846., y + 5., false, r.f, tint);
        if let Some(f) = r.f {
            d.num(998., y + 21., 25., FG, f.id);
            let status = if real {
                if r.current {
                    d.l("当前", "Now", "Act.")
                } else {
                    d.l("历史", "Hist.", "Hist.")
                }
            } else if r.current {
                d.l("实时", "Live", "Act.")
            } else {
                d.l("已过期", "Past", "Ant.")
            };
            if r.current {
                d.block(1096., y + 17., 8., 8., r.color)
            }
            d.txt(1111., y + 21., 20., tint, status);
            d.num(1190., y + 21., 20., tint, &r.age);
            d.num(998., y + 52., 23., tint, &f.gps);
        } else {
            d.num(998., y + 21., 24., DIM, "--");
            d.num(998., y + 52., 21., DIM, "GPS   --");
            d.txt(1170., y + 21., 20., DIM, d.l("未接收", "No RX", "Sin RX"));
        }
    }
}
pub fn detail(d: &Canvas, r: Option<&Row>, raw: bool, pinned: bool, t: f64) {
    d.block(1344., 76., 560., 933., PANEL);
    let x = 1362.;
    let col = r.map_or(MINT, |r| r.color);
    let f = r.and_then(|r| r.f);
    let value = if r.is_some_and(|r| r.current) {
        col
    } else {
        DIM
    };
    d.txt(x, 111., 29., FG, d.l("广播详情", "Broadcast", "Difusión"));
    d.num(1538., 111., 27., col, r.map_or("--", |r| r.label.as_str()));
    d.txt(
        1652.,
        111.,
        21.,
        DIM,
        if raw {
            "IQ"
        } else if pinned {
            d.l("锁定", "Pin", "Fijo")
        } else {
            d.l("轮显", "Auto", "Auto")
        },
    );
    d.txt(
        1760.,
        111.,
        22.,
        value,
        if raw {
            d.l("录波帧", "IQ frame", "Trama IQ")
        } else if r.is_some_and(|r| r.current) {
            d.l("实时记录", "Live", "Actual")
        } else {
            d.l("历史记录", "History", "Historial")
        },
    );
    for y in [146., 487., 658., 905.] {
        d.line(x, y, 1886., y, 1.35, GRID);
    }
    d.num(x, 173., 23., FG, "MCS 5   /   BPSK");
    d.txt(
        1620.,
        173.,
        21.,
        DIM,
        d.l(
            "均衡去扰后   /   256 点",
            "Equalized   /   256 pts",
            "Ecualizada   /   256 pts",
        ),
    );
    d.scatter(x, 202., true, f, value);
    d.txt(x, 413., 21., DIM, d.l("星号候选", "Sat. ID", "Satélite"));
    d.txt(
        1535.,
        413.,
        21.,
        DIM,
        d.l("GPS 时间  /  s", "GPS time  /  s", "Tiempo GPS  /  s"),
    );
    d.num(
        x,
        451.,
        30.,
        value,
        f.map_or("--".into(), |s| s.id.to_string()),
    );
    d.num(1535., 451., 26., FG, f.map_or("--", |s| s.gps.as_str()));
    d.txt(
        x,
        520.,
        23.,
        FG,
        d.l(
            "三维位置   ECEF / m",
            "Position   ECEF / m",
            "Posición   ECEF / m",
        ),
    );
    d.txt(
        1645.,
        520.,
        23.,
        FG,
        d.l(
            "速度   /   m/s",
            "Velocity   /   m/s",
            "Velocidad   /   m/s",
        ),
    );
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
    d.txt(
        x,
        689.,
        21.,
        DIM,
        d.l(
            "星下点纬度、经度与高度",
            "Subpoint   /   lat, lon, altitude",
            "Punto subsatelital   /   lat, lon, altitud",
        ),
    );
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
        d.l(
            "波束中心候选    纬度、经度",
            "Beam center candidate   /   lat, lon",
            "Posible centro del haz   /   lat, lon",
        ),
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
    d.txt(
        x,
        846.,
        21.,
        DIM,
        d.l("区域候选", "Region candidate", "Posible región"),
    );
    let region = match f.and_then(|s| s.ground) {
        Some([a, b]) if (a - 30.281491).abs() < 0.00001 && (b + 97.623993).abs() < 0.00001 => {
            "United States of America"
        }
        Some([a, b]) if (a - 50.292173).abs() < 0.00001 && (b - 35.857573).abs() < 0.00001 => {
            "Ukraine"
        }
        _ => "--",
    };
    d.num(x, 876., 23., FG, region);
    if !raw {
        // Approximate visible receiver throughput, not a decoded frame sequence.
        let seq = scene::counters(t)[2];
        let count = r.filter(|r| r.f.is_some()).map(|r| {
            let (start, end) = scene::WINDOWS[r.idx];
            ((t.min(end) - start) * 750.).round() as u32
        });
        d.txt(
            x,
            936.,
            21.,
            DIM,
            d.l("本路累计", "Channel total", "Total canal"),
        );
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
    } else {
        d.txt(
            x,
            936.,
            21.,
            DIM,
            if raw {
                d.l("样点时间", "Sample time", "Muestra")
            } else {
                d.l("源帧时间", "Source time", "Tiempo IQ")
            },
        );
        d.num(
            1524.,
            936.,
            22.,
            FG,
            f.map_or("--".into(), |s| format!("{:.6} ms", s.time_ms)),
        );
        d.num(1748., 936., 21., value, r.map_or("", |r| r.age.as_str()));
        d.num(x, 977., 22., DIM, "CFO");
        d.num(
            x + 63.,
            977.,
            22.,
            FG,
            f.map_or("--".into(), |s| format!("{:+.1} Hz", s.cfo_hz)),
        );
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
