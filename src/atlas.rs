//! Per-frame atlas. Each numbered region has one geometry in the map,
//! boundary table, scatter panel, and data export.
use crate::{App, arg, paint::*};
use eframe::egui::*;
use starlink_sim::{
    Frame, Profile,
    grid::{self, Cell, Coord, Kind, Region},
};
use std::time::Instant;

pub struct Atlas {
    pub open: bool,
    source: usize,
    frame: usize,
    region: usize,
    focus: Option<usize>,
    active: (usize, usize, usize),
    page: usize,
    records: bool,
    doppler: bool,
    rf: Option<(Profile, f64)>,
    zoom: bool,
    magnitude: bool,
    running: bool,
    last: Instant,
    texture: Option<(String, bool, TextureHandle)>,
}
impl Atlas {
    pub fn new(open: bool, source: usize, frame: usize) -> Self {
        Self {
            open,
            source,
            frame,
            region: arg("--region")
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(4)
                .saturating_sub(1),
            active: (usize::MAX, 0, 0),
            page: 0,
            records: crate::flag("--records"),
            doppler: crate::flag("--doppler"),
            rf: crate::rf_setting().ok().flatten(),
            zoom: false,
            focus: None,
            magnitude: false,
            running: false,
            last: Instant::now(),
            texture: None,
        }
    }
}
pub fn title(profile: Profile, index: usize) -> String {
    match profile {
        Profile::Ut => format!("U{:02}", index + 1),
        Profile::Legacy => format!("L{index:02}"),
    }
}
pub fn coords(c: Coord) -> String {
    format!("({:03},{:04},{:+04})", c.s, c.q, c.k)
}
pub fn color(k: Kind) -> Ink {
    match k {
        Kind::H1 => rgb(0xffb964),
        Kind::Control => rgb(0x73dfcf),
        Kind::H2 => rgb(0xf783af),
        Kind::Allocation(i) => [
            rgb(0x89b9ff),
            rgb(0xb0a0ec),
            rgb(0x61cfab),
            rgb(0xf7d47c),
            rgb(0x72daef),
            rgb(0xff9393),
        ][i % 6],
        Kind::Suffix => rgb(0x57708c),
    }
}
const PILOT: Ink = rgb(0x080f20);
const ABSENT: Ink = rgb(0x323c4c);
fn render(f: &Frame, mag: bool) -> ColorImage {
    let mut im = ColorImage::filled([300, 1024], ABSENT);
    for s in 2..=301 {
        for k in -512..512 {
            let pixel = match grid::cell(s, k) {
                Cell::Null => Ink::WHITE,
                Cell::Pilot => PILOT,
                Cell::Data(r) => {
                    if let Some(&[i, q]) = f.grid.iq.get(r) {
                        if mag {
                            let t = (i.hypot(q) / 1.6).min(1.);
                            Ink::from_rgb(
                                (20. + 210. * t.powi(3)) as u8,
                                (35. + 210. * t) as u8,
                                (68. + 125. * t) as u8,
                            )
                        } else {
                            color(f.grid.regions[f.grid.region(r)].kind)
                        }
                    } else {
                        ABSENT
                    }
                }
            };
            im.pixels[(511 - k) as usize * 300 + s - 2] = pixel;
        }
    }
    im
}
pub fn fmt(f: &Frame, r: &Region) -> String {
    match r.kind {
        Kind::H1 | Kind::H2 => "BCC".into(),
        Kind::Control => "BPSK".into(),
        Kind::Allocation(i) => f.ofdm.allocations[i].modulation.clone(),
        Kind::Suffix if r.observed == 0 => "—".into(),
        Kind::Suffix if f.grid.periodic.is_some() => "P60".into(),
        Kind::Suffix => "REF?".into(),
    }
}
fn geometry(d: &Canvas, frames: &[&Frame], index: usize, rf: Option<f64>) {
    let f = frames[index];
    let x = 1356.;
    d.block(1336., 144., 568., 873., PANEL);
    d.block(x, 162., 7., 30., MINT);
    d.txt(
        x + 20.,
        177.,
        25.,
        FG,
        d.l(
            "广播参考点与多普勒",
            "Reference Doppler",
            "Doppler de referencia",
        ),
    );
    let models = frames
        .iter()
        .map(|f| starlink_sim::doppler::predict(f, rf))
        .collect::<Vec<_>>();
    let Some(m) = &models[index] else {
        d.txt(
            x,
            240.,
            21.,
            GOLD,
            d.l("缺少地面参考点", "No reference", "Sin referencia"),
        );
        return;
    };
    d.num(
        x,
        230.,
        21.,
        FG,
        format!(
            "ID {}     F {}    M28 × {}",
            f.id, f.ofdm.clock.counter, m.m28_words
        ),
    );
    d.num(
        x,
        273.,
        22.,
        MINT,
        format!("{:+.6}°   {:+.6}°", m.reference_deg[0], m.reference_deg[1]),
    );
    if let (Some((lo, cell)), Some((hi, _))) = (
        m.compatible_h3_centers.first(),
        m.compatible_h3_centers.last(),
    ) {
        d.num(x, 314., 21., FG, format!("H3  {cell}   R{lo}…{hi}"));
    }
    d.txt(
        x,
        351.,
        18.,
        DIM,
        d.l(
            "显示最粗相容网格。M28 的服务小区未确认。",
            "Coarsest match. M28 serving cell unknown.",
            "Celda mayor compatible. Servicio M28 sin validar.",
        ),
    );
    d.line(x, 381., 1884., 381., 1., GRID);
    d.num(
        x,
        417.,
        20.,
        FG,
        format!(
            "{:.3} km    El {:.2}°    {:+.3} m/s",
            m.range_m / 1e3,
            m.elevation_deg,
            m.range_rate_mps
        ),
    );
    d.txt(
        x,
        469.,
        20.,
        DIM,
        d.l(
            "几何预测 · 静止参考点",
            "Prediction · stationary reference",
            "Predicción · referencia fija",
        ),
    );
    d.num(x, 513., 30., MINT, format!("{:+.3} Hz/GHz", m.hz_per_ghz));
    if let (Some(r), Some(hz)) = (m.assumed_rf_hz, m.geometric_hz) {
        d.num(
            x,
            556.,
            21.,
            FG,
            format!("RF {:.6} GHz    {hz:+.2} Hz", r / 1e9),
        );
    } else {
        d.txt(
            x,
            556.,
            19.,
            GOLD,
            d.l(
                "未指定射频载频，按每 GHz 显示。",
                "No RF supplied. Normalized per GHz.",
                "Sin portadora. Valor por GHz.",
            ),
        );
    }
    d.block(x, 590., 528., 180., PLOT);
    let lo = models
        .iter()
        .flatten()
        .map(|m| m.hz_per_ghz)
        .fold(f64::INFINITY, f64::min);
    let hi = models
        .iter()
        .flatten()
        .map(|m| m.hz_per_ghz)
        .fold(f64::NEG_INFINITY, f64::max);
    let start = frames[0].time_ms;
    let duration = (frames[frames.len() - 1].time_ms - start).max(1e-9);
    let mut prev = None;
    for (i, item) in models.iter().enumerate() {
        let Some(v) = item else {
            prev = None;
            continue;
        };
        let u = x + 18. + 492. * ((frames[i].time_ms - start) / duration) as f32;
        let y = 721. - 108. * ((v.hz_per_ghz - lo) / (hi - lo).max(1e-12)) as f32;
        if let Some((a, b)) = prev {
            d.line(a, b, u, y, 2., MINT)
        }
        prev = Some((u, y));
        d.p.circle_filled(
            d.pt(u, y),
            4. * d.scale,
            if v.m28_words > 0 { GOLD } else { MINT },
        );
        if i == index {
            d.p.circle_stroke(d.pt(u, y), 9. * d.scale, Stroke::new(2., FG));
        }
    }
    d.num(
        x + 12.,
        747.,
        17.,
        DIM,
        format!("Δ {:.3} Hz/GHz    {:.3} ms", hi - lo, duration),
    );
    d.num(x + 425., 747., 17., GOLD, "● M28");
    d.txt(
        x,
        812.,
        19.,
        DIM,
        d.l(
            "接收机频偏 · 包含本振等误差",
            "Receiver CFO · includes oscillator errors",
            "CFO con errores de oscilador",
        ),
    );
    if let Some(cfo) = m.receiver_cfo_hz {
        d.num(x, 852., 25., FG, format!("{cfo:+.3} Hz"))
    } else {
        d.txt(
            x,
            852.,
            19.,
            GOLD,
            d.l(
                "沿用前帧，未独立测量",
                "Inherited from prior frame",
                "Heredado de la trama anterior",
            ),
        )
    }
    d.line(x, 892., 1884., 892., 1., GRID);
    d.txt(
        x,
        931.,
        20.,
        GOLD,
        d.l(
            "单星短弧，无法可靠定位接收机。",
            "Short single-satellite arc. No reliable fix.",
            "Arco corto de un satélite. Sin posición fiable.",
        ),
    );
    d.txt(
        x,
        978.,
        18.,
        DIM,
        d.l(
            "左右切帧   ·   V 返回区域详情",
            "Arrows change frame   ·   V returns to region",
            "Flechas para cambiar   ·   V para volver",
        ),
    );
}
fn inspect(d: &Canvas, f: &Frame, id: usize, focus: Option<usize>) {
    let g = &f.grid;
    let p = &f.ofdm;
    let r = &g.regions[id];
    let col = color(r.kind);
    let x = 1356.;
    d.block(1336., 144., 568., 873., PANEL);
    d.block(x, 162., 7., 30., col);
    let title = match r.kind {
        Kind::H1 => d.l("第一头部", "First header", "Primera cabecera"),
        Kind::H2 => d.l("第二头部", "Second header", "Segunda cabecera"),
        Kind::Control => d.l("广播控制", "Control", "Control"),
        Kind::Allocation(_) => d.l("码字分配", "Block", "Bloque"),
        Kind::Suffix => d.l("帧尾候选", "Candidate suffix", "Cola candidata"),
    };
    d.txt(
        x + 20.,
        177.,
        26.,
        FG,
        format!("{:02}   {}   /   {}", id + 1, r.label(p), title),
    );
    d.block(x, 210., 528., 300., PLOT);
    let (cx, cy, z) = (1620., 360., 87.);
    for i in [-1., 0., 1.] {
        let c = if i == 0. {
            rgb(0x66819d)
        } else {
            rgb(0x2e4258)
        };
        d.line(x, cy + z * i, x + 528., cy + z * i, 1., c);
        d.line(cx + z * i, 210., cx + z * i, 510., 1., c);
    }
    d.num(
        x + 12.,
        232.,
        18.,
        DIM,
        format!("n = {}", r.observed.min(4000)),
    );
    d.num(cx + 8., 228., 18., DIM, "Q");
    d.num(x + 499., cy - 15., 18., DIM, "I");
    d.num(cx + z - 5., cy + 18., 16., DIM, "1");
    d.num(cx - z - 14., cy + 18., 16., DIM, "-1");
    let scatter = d.p.with_clip_rect(d.area(x, 210., 528., 300.));
    for &[a, b] in r.samples(&g.iq) {
        scatter.circle_filled(
            d.pt(cx + z * a, cy - z * b),
            (1.35 * d.scale).max(0.8),
            if r.kind == Kind::Suffix { CH[0] } else { col },
        );
    }
    if let Some(i) = focus
        && let Some(&[a, b]) = g.iq.get(i)
    {
        scatter.circle_stroke(
            d.pt(cx + z * a, cy - z * b),
            7. * d.scale,
            Stroke::new(2., Ink::WHITE),
        );
    }
    if r.observed == 0 {
        d.mid(
            cx,
            cy,
            23.,
            GOLD,
            d.l("录波未覆盖", "Outside recording", "Fuera de la captura"),
        )
    }
    d.num(
        x,
        538.,
        21.,
        FG,
        format!("RE  [{}, {})    N = {}", r.start, r.stop, r.stop - r.start),
    );
    d.num(
        x,
        572.,
        20.,
        DIM,
        format!("{}   →   {}", coords(r.first), coords(r.last)),
    );
    d.line(x, 596., 1884., 596., 1., GRID);
    let line = |j: usize, c, t: &str| d.txt(x, 627. + j as f32 * 34., 20., c, t);
    let num = |j: usize, t: String| d.num(x, 627. + j as f32 * 34., 20., FG, t);
    match r.kind {
        Kind::H1 | Kind::H2 => {
            let h1 = r.kind == Kind::H1;
            let words = if h1 { &p.h1 } else { &p.h2 };
            let entries = if h1 { 1 } else { p.allocations.len() };
            line(
                0,
                MINT,
                d.l(
                    "实测   /   CRC8 通过",
                    "Observed   /   CRC8 passed",
                    "Medida   /   CRC8 válido",
                ),
            );
            num(
                1,
                format!(
                    "Role {}    N {}    D {}    CRC 0x{}",
                    u8::from(!h1),
                    words.len(),
                    entries,
                    &words.last().unwrap()[8..]
                ),
            );
            for (j, chunk) in words.chunks(3).enumerate() {
                num(2 + j, chunk.join(" "))
            }
            line(
                4,
                DIM,
                d.l(
                    "每块 32 位信息 + 6 位终止 → 114 个 BPSK",
                    "32 bits + 6 tail bits → 114 BPSK per block",
                    "32 bits + 6 de cola → 114 BPSK por bloque",
                ),
            );
            line(
                5,
                FG,
                if h1 {
                    d.l(
                        "给出后续 MCS 5 数量，定位 H2。",
                        "MCS 5 count locates the start of H2.",
                        "La cantidad MCS 5 localiza H2.",
                    )
                } else {
                    d.l(
                        "依次给出后续分配的 MCS 和码字数。",
                        "Lists MCS and word count per allocation.",
                        "Indica MCS y cantidad por asignación.",
                    )
                },
            );
            line(
                6,
                GOLD,
                d.l(
                    "8 + 12 位为条件布局，保留位含义待证。",
                    "8 + 12 is conditional. Spare bits unresolved.",
                    "Modelo 8 + 12. Bits restantes por confirmar.",
                ),
            );
        }
        Kind::Control => {
            let t = &p.clock;
            line(
                0,
                MINT,
                d.l(
                    "目录 CRC24 通过   /   MCS 5",
                    "Directory CRC24 passed   /   MCS 5",
                    "CRC24 de directorio válido   /   MCS 5",
                ),
            );
            num(1, format!("{} × 2048 RE     K/N  1024/2048", f.cw));
            num(2, format!("ID {}    GPS {}", f.id, f.gps));
            num(3, format!("F {}    T0 {} s", t.counter, t.anchor_gps_s));
            num(4, format!("540 MHz    {} ticks", t.correction_ticks_540mhz));
            line(
                5,
                FG,
                d.l(
                    "首记录可读出时间、位置、速度和编号。",
                    "First record gives time, position, velocity, ID.",
                    "Primer registro con hora, posición, velocidad e ID.",
                ),
            );
            line(
                6,
                GOLD,
                d.l(
                    "地面向量的业务用途仍待确认。",
                    "Ground vector purpose is unconfirmed.",
                    "Uso del vector terrestre sin confirmar.",
                ),
            );
        }
        Kind::Allocation(j) => {
            let a = &p.allocations[j];
            let n = focus.map_or(0, |i| (i - r.start) / a.resources_per_word);
            num(
                0,
                format!(
                    "MCS {}    {}    {} × {} RE",
                    a.mcs, a.modulation, a.words, a.resources_per_word
                ),
            );
            num(
                1,
                format!(
                    "K/N   {}/{}     FEC   {}/{}",
                    a.systematic_bits,
                    a.coded_bits,
                    a.passed(),
                    a.checks.len()
                ),
            );
            if let Some(c) = a.checks.get(n) {
                num(
                    2,
                    format!(
                        "CW {:02}   it {}   checks {} → {}",
                        n + 1,
                        c.iterations,
                        c.hard_failed,
                        c.final_failed
                    ),
                );
                line(
                    3,
                    MINT,
                    d.l(
                        "本地校验图   /   校验方程不满足数",
                        "Local graph   /   unsatisfied parity checks",
                        "Grafo local   /   ecuaciones incumplidas",
                    ),
                );
            } else {
                line(
                    2,
                    GOLD,
                    d.l(
                        "该码字采样不全",
                        "Incomplete codeword",
                        "Palabra incompleta",
                    ),
                )
            }
            line(
                4,
                FG,
                match a.mcs {
                    28 | 37 => d.l(
                        "Liu 仅确认核心码，整块采用后续模型。",
                        "Liu verifies the core only. Full graph is later.",
                        "Liu valida el núcleo. Grafo completo posterior.",
                    ),
                    68 => d.l(
                        "Liu 未确定此编码，使用后续模型。",
                        "Unresolved by Liu. Later model used here.",
                        "Sin resolver en Liu. Se usa otro modelo.",
                    ),
                    57.. => d.l(
                        "此档来自扩展模型，超出论文样本。",
                        "Extension beyond Liu’s format sample.",
                        "Formato adicional a la muestra de Liu.",
                    ),
                    _ => d.l(
                        "按 H2 指定的档位与数量顺序排布。",
                        "Ordered by the MCS and count from H2.",
                        "Orden según MCS y cantidad de H2.",
                    ),
                },
            );
            line(
                5,
                DIM,
                d.l(
                    "FEC 为通过数 / 实检数，缺样不计。",
                    "FEC counts passed / tested words.",
                    "FEC cuenta válidas / verificadas.",
                ),
            );
            line(
                6,
                GOLD,
                d.l(
                    "纠错通过不能确定业务类型或收件人。",
                    "FEC cannot identify service or recipient.",
                    "FEC no identifica el servicio ni el receptor.",
                ),
            );
        }
        Kind::Suffix => {
            if let Some(t) = &g.periodic {
                line(
                    0,
                    MINT,
                    d.l(
                        "周期 60 的符号模板   /   E067",
                        "60-symbol periodic template   /   E067",
                        "Plantilla de 60 símbolos   /   E067",
                    ),
                );
                num(1, format!("phase {}    held {:.4}", t.phase, t.held_score));
                num(2, format!("RE   {} → {}", t.coarse, t.refined));
                line(
                    3,
                    DIM,
                    d.l(
                        "倒序粗定位后用周期相位细化。",
                        "Reverse onset refined using template phase.",
                        "Inicio refinado con la fase periódica.",
                    ),
                );
            } else if let Some(ends) = g.signal_ends {
                line(
                    0,
                    MINT,
                    d.l(
                        "参考符号填充候选   /   Liu 式 16–17",
                        "Reference candidate   /   Liu Eq. 16–17",
                        "Referencia candidata   /   Liu ec. 16–17",
                    ),
                );
                num(1, "ν       0.01       0.02       0.04".into());
                num(
                    2,
                    format!("RE    {:6}     {:6}     {:6}", ends[0], ends[1], ends[2]),
                );
                line(
                    3,
                    DIM,
                    d.l(
                        "三个尺度独立估计尾段起点。",
                        "Three distance scales estimate the onset.",
                        "Tres escalas para estimar el inicio.",
                    ),
                );
            } else {
                line(
                    0,
                    GOLD,
                    d.l("无完整的帧尾观测", "No complete suffix", "Cola incompleta"),
                )
            }
            if let Some(v) = r.reference_rms {
                num(4, format!("RMS {:.4}     H2 end {}", v, g.descriptor_end))
            }
            line(
                5,
                FG,
                d.l(
                    "H2 的最后一段在此之前结束。",
                    "The last H2 allocation ends before this.",
                    "Aquí termina la última asignación de H2.",
                ),
            );
            line(
                6,
                GOLD,
                d.l(
                    "尚不能确认用途或判定为空闲。",
                    "Purpose and idle status remain unknown.",
                    "Uso y estado de inactividad desconocidos.",
                ),
            );
        }
    }
    d.line(x, 870., 1884., 870., 1., GRID);
    d.txt(
        x,
        902.,
        21.,
        DIM,
        d.l(
            "帧尾起点校验   /   头部预测与信号估计",
            "Suffix onset   /   header vs. signal",
            "Inicio de cola   /   cabecera y señal",
        ),
    );
    let measured = g
        .signal_ends
        .map(|e| e[1])
        .or_else(|| g.periodic.as_ref().map(|z| z.refined));
    if let Some(t) = measured {
        let delta = g.descriptor_end as isize - t as isize;
        d.num(
            x,
            942.,
            23.,
            if delta == 0 { MINT } else { GOLD },
            format!("{} − {} = {delta:+} RE", g.descriptor_end, t),
        );
    } else {
        d.txt(
            x,
            942.,
            21.,
            GOLD,
            d.l("末尾缺样，无法核验", "End not observed", "Fin no observado"),
        )
    }
    d.txt(
        x,
        986.,
        19.,
        DIM,
        if g.observed < grid::SIZE {
            d.l("未进行尾段估计", "No tail estimate", "Sin estimación final")
        } else if g.periodic.is_some() {
            d.l(
                "60 资源相位细化   /   独立于分配终点",
                "P60 phase refinement   /   independent of H2 end",
                "Refinado P60 independiente del fin de H2",
            )
        } else {
            d.l(
                "固定参考假设   /   距离尺度 0.02",
                "Fixed reference hypothesis   /   scale 0.02",
                "Referencia fija   /   escala 0.02",
            )
        },
    );
}

fn show_broadcast(
    d: &Canvas,
    f: &Frame,
    b: &starlink_sim::broadcast::Broadcast,
    page: &mut usize,
    step: i32,
) {
    use starlink_sim::broadcast::Detail;
    let x = 1356.;
    d.block(1336., 144., 568., 873., PANEL);
    d.block(x, 162., 7., 30., MINT);
    d.txt(
        x + 20.,
        177.,
        25.,
        FG,
        d.l(
            "02   M5   /   广播记录",
            "02   M5   /   Broadcast",
            "02   M5   /   Difusión",
        ),
    );
    let mut values = vec![];
    let mut gaps = vec![];
    let mut info = vec![];
    let mut table = vec![];
    let mut unit_caption = String::new();
    let t = &f.ofdm.clock;
    if let (Some(k), Some(j)) = (t.countdown, t.groups) {
        info.push((
            if j == k.div_ceil(8) { MINT } else { GOLD },
            format!(
                "F {}    K {k}    J {j}    F+K {}",
                t.counter,
                t.counter + u64::from(k)
            ),
        ));
    }
    let dir = b.records[0].start;
    table.push((MINT, "CRC24".to_string(), 0, dir));
    for r in &b.records {
        let label = match &r.detail {
            Detail::State => format!("00  ID {}", f.id),
            Detail::Entries {
                count, common_word, ..
            } => {
                info.push((
                    MINT,
                    format!("08 5D    {count} × 8 B     LE32 {common_word}"),
                ));
                format!("08 5D  {count}×8")
            }
            Detail::Difference { delta } => {
                info.push((
                    GOLD,
                    format!("02   Δ LE32 {delta:+}    F mod 4 = {}", t.counter % 4),
                ));
                format!("02  Δ{delta:+}")
            }
            Detail::Units {
                counter,
                delta,
                width,
                units,
                groups,
                footer,
            } => {
                if let Some(count) = r.distinct_sid_candidates {
                    info.push((
                        GOLD,
                        format!(
                            "SID × {count}   /   {}",
                            d.l(
                                "候选标签，终端未确认",
                                "Candidate labels only",
                                "Etiquetas sin atribución"
                            )
                        ),
                    ))
                }
                unit_caption = format!(
                    "{} × {} bit     {} {}     ΔF {delta:+}",
                    units.len(),
                    width,
                    groups,
                    d.l("组", "groups", "grupos")
                );
                for u in units {
                    let tail = footer
                        .get(u.group)
                        .map_or("—".into(), |v| format!("{v:02X}"));
                    values.push((
                        if u.group % 2 == 0 { FG } else { MINT },
                        format!(
                            "{:5}    {:2}   {:2}   {:5}  {:3}    {tail}",
                            u.bit, u.group, u.sequence, u.shared, u.fine_candidate
                        ),
                    ));
                }
                format!("{:02X}  F {counter}", r.tag)
            }
            Detail::Unknown => format!("{:02X}  ?", r.tag),
        };
        table.push((
            if matches!(r.detail, Detail::Unknown) {
                GOLD
            } else {
                FG
            },
            label,
            r.start,
            r.stop,
        ));
        for &(start, stop) in &r.unmapped {
            gaps.push((
                GOLD,
                format!(
                    "  {:02X}    [{start:5}, {stop:5})   {:5}",
                    r.tag,
                    stop - start
                ),
            ))
        }
    }
    if let Some(items) = f.control.control_span.as_ref().and_then(|s| s.optional) {
        for (i, (tag, id)) in items.into_iter().enumerate() {
            let at = dir + 66 + 7 * i;
            info.push((
                FG,
                format!(
                    "00 / {}   [{at:3}, {:3})   {tag:02X}  {id:05}",
                    i + 1,
                    at + 7
                ),
            ));
        }
    }
    table.push((
        DIM,
        d.l("零填充", "Zeros", "Ceros").into(),
        b.padding_start,
        f.control.expected,
    ));
    let split = 2 + values.len().div_ceil(10);
    let pages = split + gaps.len().div_ceil(10);
    *page = ((*page).min(pages - 1) as i32 + step).rem_euclid(pages as i32) as usize;
    let p = *page;
    let (title, heading, hint) = if p == 0 {
        (
            d.l(
                "目录与记录边界",
                "Directory and records",
                "Directorio y registros",
            ),
            "Tag / field      [start, stop)    B",
            d.l(
                "目录 CRC24、总长度和零填充通过。",
                "CRC24, capacity and zero fill verified.",
                "CRC24, capacidad y relleno válidos.",
            ),
        )
    } else if p == 1 {
        (
            d.l(
                "内长与可选条目",
                "Entries and lengths",
                "Entradas y longitudes",
            ),
            "F / K / J     ·     Tag / value",
            d.l(
                "K 倒计数，J 分组数。00 条目显示标签和编号。",
                "K countdown, J groups. 00 gives tag and ID.",
                "K cuenta, J grupos. 00 indica etiqueta e ID.",
            ),
        )
    } else if p < split {
        (
            d.l("单元与分组", "Units and groups", "Unidades y grupos"),
            "  bit     G    S      K    f    T",
            d.l(
                "G 组，S 序号，K 共享值，f 候选，T 尾表。",
                "G group, S index, K shared, f candidate, T tail.",
                "G grupo, S orden, K común, f posible, T cola.",
            ),
        )
    } else {
        (
            d.l(
                "尚未归类的位段",
                "Unmapped bit ranges",
                "Bits sin clasificar",
            ),
            " Tag    [start, stop)      bits",
            d.l(
                "位偏移从每条记录起点算，每字节低位优先。",
                "Bit offset from each record, LSB first.",
                "Desde cada registro, bit bajo primero.",
            ),
        )
    };
    d.num(x, 229., 20., DIM, format!("ID {}    GPS {}", f.id, f.gps));
    d.num(
        x,
        270.,
        22.,
        FG,
        format!(
            "F {}    {} × 128 = {} B",
            f.ofdm.clock.counter, f.cw, f.control.expected
        ),
    );
    d.line(x, 304., 1884., 304., 1., GRID);
    d.txt(x, 345., 25., MINT, title);
    if (2..split).contains(&p) {
        d.num(x, 402., 20., FG, unit_caption);
    } else {
        d.txt(
            x,
            402.,
            20.,
            FG,
            format!(
                "{} {}      {} {} bit",
                b.records.len(),
                d.l("条记录", "records", "registros"),
                d.l("待归类", "Unmapped", "Pendientes"),
                b.unmapped_bits
            ),
        );
    }
    d.block(x, 446., 528., 42., PLOT);
    d.num(x + 10., 467., 19., DIM, heading);
    if p == 0 {
        for (i, (c, label, a, z)) in table.iter().enumerate() {
            let y = 516. + i as f32 * 49.;
            d.txt(x + 10., y, 20., *c, label);
            d.num(
                x + 197.,
                y,
                20.,
                *c,
                format!("[{a:4}, {z:4})   {:4}", z - a),
            );
        }
    } else {
        let (rows, skip) = if p == 1 {
            (&info, 0)
        } else if p < split {
            (&values, 10 * (p - 2))
        } else {
            (&gaps, 10 * (p - split))
        };
        for (i, (c, t)) in rows.iter().skip(skip).take(10).enumerate() {
            d.num(x + 10., 510. + i as f32 * 36., 20., *c, t)
        }
    }
    d.line(x, 862., 1884., 862., 1., GRID);
    d.txt(x, 895., 18., DIM, hint);
    d.txt(
        x,
        930.,
        18.,
        GOLD,
        d.l(
            "翻页查看条目、单元和未归类位段。",
            "Page through entries, units and unknown bits.",
            "Ver entradas, unidades y bits pendientes.",
        ),
    );
    pager(d, p, pages)
}
fn pager(d: &Canvas, page: usize, pages: usize) {
    for (x, t) in [(1356., "‹"), (1560., "›")] {
        d.block(x, 955., 60., 45., GRID);
        d.mid(x + 30., 978., 29., MINT, t)
    }
    d.mid(1488., 978., 21., FG, format!("{} / {pages}", page + 1));
}
fn segment_columns(d: &Canvas, f: &Frame, m: &starlink_sim::m28::Evidence, pages: usize) {
    let x = 1356.;
    d.block(1336., 144., 568., 873., PANEL);
    d.block(x, 162., 7., 30., MINT);
    d.txt(
        x + 20.,
        177.,
        25.,
        FG,
        d.l(
            "M28   /   同位置字节对照",
            "M28   /   Byte positions",
            "M28   /   Posiciones de bytes",
        ),
    );
    let Some((b, a)) = m
        .blocks
        .iter()
        .filter_map(|b| b.aligned.as_ref().map(|a| (b, a)))
        .max_by_key(|(_, a)| a.whole)
    else {
        d.txt(
            x,
            243.,
            20.,
            DIM,
            d.l(
                "缺少可比较的等长子段",
                "No comparable segments",
                "Sin segmentos comparables",
            ),
        );
        return pager(d, 4, pages);
    };
    let group = b.local_class.map_or("—".into(), |i| format!("C{i}"));
    d.num(
        x,
        233.,
        20.,
        MINT,
        format!("F {}    B8 @ {}    {group}", f.ofdm.clock.counter, b.offset),
    );
    d.txt(
        x,
        275.,
        18.,
        DIM,
        d.l(
            "同一记录内的等长完整子段，偏移从 0 起。",
            "Equal spans in one record. Offsets from 0.",
            "Longitud común en un registro. Desde 0.",
        ),
    );
    d.num(
        x,
        321.,
        21.,
        FG,
        format!(
            "{} × {} B    =    {} B",
            a.whole,
            a.width,
            a.whole * a.width
        ),
    );
    for i in 0..20 {
        let px = x + 53. * (i % 10) as f32;
        let py = 383. + 55. * (i / 10) as f32;
        let changed = a.changing_header_columns.contains(&i);
        d.block(px, py - 21., 47., 42., if changed { GOLD } else { PLOT });
        d.num(
            px + 10.,
            py,
            21.,
            if changed { PLOT } else { FG },
            format!("{i:02}"),
        );
        if i == 6 || i == 7 {
            d.block(px, py + 21., 47., 3., PRIMARY);
        }
    }
    for (i, (color, label)) in [
        (GOLD, d.l("变化位置", "Varies", "Varía")),
        (
            MINT,
            d.l("下划线为序号", "Underline = counter", "Línea = contador"),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        d.txt(x + 174. * i as f32, 501., 18., color, label);
    }
    d.line(x, 536., 1884., 536., 1., GRID);
    d.txt(
        x,
        571.,
        21.,
        FG,
        d.l(
            "边界与头后区域",
            "Boundary and remaining span",
            "Límite y bytes restantes",
        ),
    );
    for (i, (label, value)) in [
        (
            d.l(
                "忽略序号后首个变化偏移",
                "First change outside counter",
                "Primer cambio sin contador",
            ),
            a.first_change_excluding_counter
                .map_or("—".into(), |n| n.to_string()),
        ),
        (
            d.l(
                "头后固定位置 / 总字节",
                "Fixed positions / bytes",
                "Posiciones fijas / bytes",
            ),
            format!("{} / {}", a.constant_after_header, a.width - 20),
        ),
        (
            d.l("共同零尾", "Common zero suffix", "Ceros finales comunes"),
            format!("{} B", a.common_zero_suffix),
        ),
        (
            d.l(
                "188 B 同步检查命中段数",
                "188 B sync matches",
                "Coincidencias a 188 B",
            ),
            format!("{} / {}", a.transport_sync_runs, a.whole),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 627. + 52. * i as f32;
        d.txt(x, y, 19., DIM, label);
        d.num(x + 365., y, 20., MINT, value);
    }
    d.line(x, 817., 1884., 817., 1., GRID);
    d.txt(
        x,
        861.,
        18.,
        DIM,
        d.l(
            "仅统计各位置是否变化，不显示正文。",
            "Only positional changes are shown.",
            "Solo se indica si cada posición cambia.",
        ),
    );
    d.txt(
        x,
        908.,
        18.,
        GOLD,
        d.l(
            "这些变化不足以确定封装或业务类型。",
            "The format and service remain unknown.",
            "Se desconoce el formato y el servicio.",
        ),
    );
    pager(d, 4, pages)
}
fn fragment_lengths(d: &Canvas, f: &Frame, m: &starlink_sim::m28::Evidence, pages: usize) {
    let x = 1356.;
    d.block(1336., 144., 568., 873., PANEL);
    d.block(x, 162., 7., 30., MINT);
    d.txt(
        x + 20.,
        177.,
        25.,
        FG,
        d.l(
            "M28   /   分片与完整子段",
            "M28   /   Fragments and segments",
            "M28   /   Fragmentos y segmentos",
        ),
    );
    let Some(b) = m.blocks.iter().find(|b| b.partial_start && b.partial_end) else {
        d.txt(
            x,
            242.,
            20.,
            DIM,
            d.l(
                "未见双端分片记录",
                "No record with both fragments",
                "Sin registro con ambos fragmentos",
            ),
        );
        return pager(d, 0, pages);
    };
    let label = b.local_class.map_or("—".into(), |c| format!("C{c}"));
    d.num(
        x,
        233.,
        20.,
        MINT,
        format!("F {}    B8 @ {}    {label}", f.ofdm.clock.counter, b.offset),
    );
    let first = b.parts.first().unwrap().length;
    let last = b.parts.last().unwrap().length;
    let n = b.whole().count();
    let lo = b.whole().map(|p| p.length).min().unwrap_or_default();
    let hi = b.whole().map(|p| p.length).max().unwrap_or_default();
    let width = if n == 0 {
        "—".into()
    } else if lo == hi {
        format!("{hi}")
    } else {
        format!("{lo}–{hi}")
    };
    let scale = first.max(hi).max(last).max(1);
    for (i, (name, bytes, value, color)) in [
        (
            d.l("首片", "Leading fragment", "Fragmento inicial"),
            first,
            format!("{first} B"),
            GOLD,
        ),
        (
            d.l("完整子段", "Whole segments", "Segmentos completos"),
            hi,
            format!("{width} B  × {n}"),
            MINT,
        ),
        (
            d.l("尾片", "Trailing fragment", "Fragmento final"),
            last,
            format!("{last} B"),
            GOLD,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 283. + 78. * i as f32;
        d.txt(x, y, 20., FG, name);
        d.num(x + 287., y, 21., color, value);
        d.block(x, y + 24., 528., 11., PLOT);
        d.block(x, y + 24., 528. * bytes as f32 / scale as f32, 11., color);
    }
    d.txt(
        x,
        502.,
        18.,
        DIM,
        d.l(
            "按单段长度绘制。完整子段包含 20 B 头。",
            "Per segment, including the 20 B header if whole.",
            "Por segmento. Los completos incluyen 20 B.",
        ),
    );
    d.line(x, 535., 1884., 535., 1., GRID);
    d.txt(
        x,
        574.,
        21.,
        MINT,
        d.l(
            "长度复核   /   逐字节扫描",
            "Length audit   /   Byte scan",
            "Verificación por barrido de bytes",
        ),
    );
    for (i, (name, num)) in [
        (
            d.l(
                "逐位复读描述符",
                "Bitwise descriptors",
                "Descriptores bit a bit",
            ),
            format!("{} / {}", b.verified_descriptors(), b.segments),
        ),
        (
            d.l(
                "头间距与完整长度一致",
                "Matching gaps / whole",
                "Coinciden / completos",
            ),
            format!("{} / {n}", b.exact_gaps()),
        ),
        (
            d.l(
                "错移 ±1、±2 B 命中",
                "Hits at ±1, ±2 bytes",
                "Aciertos a ±1, ±2 bytes",
            ),
            b.shifted_hits.to_string(),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 622. + 43. * i as f32;
        d.txt(x, y, 19., DIM, name);
        d.num(x + 371., y, 20., FG, num)
    }
    if let Some(p) = b.whole().find(|p| p.next_header_gap.is_some())
        && let Some(g) = p.next_header_gap
    {
        d.block(x, 745., 528., 48., PLOT);
        d.num(
            x + 10.,
            769.,
            19.,
            if g == p.length { MINT } else { GOLD },
            format!("{} − {} = {g} B", p.start + g, p.start),
        );
    }
    d.txt(
        x,
        834.,
        19.,
        DIM,
        d.l(
            "不按长度筛选的入向接续",
            "Incoming matches without a size filter",
            "Enlaces entrantes sin filtrar el tamaño",
        ),
    );
    let mut matched = m
        .split_trials
        .iter()
        .filter(|t| t.to_offset == b.offset && t.length_free_match);
    match (matched.next(), matched.next()) {
        (Some(t), None) => d.num(
            x,
            881.,
            20.,
            GOLD,
            format!(
                "F {}   {} + {} = {} B",
                t.from_counter,
                t.tail,
                t.head,
                t.tail + t.head
            ),
        ),
        (None, _) => d.txt(
            x,
            881.,
            20.,
            GOLD,
            d.l(
                "首片缺少已核实的前序尾片",
                "No verified preceding fragment",
                "Sin fragmento previo verificado",
            ),
        ),
        _ => d.txt(
            x,
            881.,
            20.,
            GOLD,
            d.l(
                "有多个候选，无法唯一判定",
                "Multiple candidates",
                "Varios candidatos",
            ),
        ),
    }
    d.txt(
        x,
        925.,
        17.,
        DIM,
        d.l(
            "C 编号来自完整头。分片按所在记录单列。",
            "C groups whole headers. Fragments shown separately.",
            "C agrupa cabeceras. Fragmentos por separado.",
        ),
    );
    pager(d, 0, pages)
}
fn m28_analysis(
    d: &Canvas,
    f: &Frame,
    l: &starlink_sim::records::Layout,
    page: usize,
    pages: usize,
) {
    let m = l.m28.as_ref().unwrap();
    let x = 1356.;
    d.block(1336., 144., 568., 873., PANEL);
    d.block(x, 162., 7., 30., MINT);
    let title = if page == 1 {
        d.l(
            "M28   /   区域字节分布",
            "M28   /   Allocation bytes",
            "M28   /   Distribución de bytes",
        )
    } else {
        d.l(
            "M28   /   历史实验对照",
            "M28   /   Archive comparison",
            "M28   /   Archivo comparativo",
        )
    };
    d.txt(x + 20., 177., 25., FG, title);
    if page == 1 {
        let b = &m.budget;
        let sum = b.total();
        d.num(
            x,
            232.,
            24.,
            if sum == l.expected { MINT } else { GOLD },
            format!("F {}     {sum} / {} B", f.ofdm.clock.counter, l.expected),
        );
        let bins = [
            (
                d.l("B8 记录头", "B8 headers", "Cabeceras B8"),
                b.record_headers,
                CH[1],
            ),
            (
                d.l("完整子段头", "Whole segment headers", "Cabeceras completas"),
                b.whole_headers,
                CH[0],
            ),
            (
                d.l(
                    "完整子段头后字节",
                    "After whole headers",
                    "Tras las cabeceras",
                ),
                b.whole_remainder,
                MINT,
            ),
            (
                d.l("首尾分片", "Edge fragments", "Fragmentos"),
                b.fragments,
                GOLD,
            ),
            (
                d.l(
                    "目录、填充、未分类",
                    "Directory, padding, other",
                    "Directorio, relleno y otros",
                ),
                b.directory + b.padding + b.unclassified,
                DIM,
            ),
        ];
        let mut pos = 0.;
        for (i, (name, n, color)) in bins.into_iter().enumerate() {
            let w = 528. * n as f32 / sum.max(1) as f32;
            if n != 0 {
                d.block(x + pos, 271., w, 15., color);
            }
            pos += w;
            let y = 325. + 42. * i as f32;
            d.block(x, y - 6., 12., 12., color);
            d.txt(x + 25., y, 19., FG, name);
            d.num(
                x + 293.,
                y,
                19.,
                color,
                format!("{n:>6} B  {:>6.2}%", 100. * n as f64 / sum.max(1) as f64),
            );
        }
        d.line(x, 531., 1884., 531., 1., GRID);
        d.txt(
            x,
            569.,
            20.,
            MINT,
            d.l(
                "完整子段   /   五字节键 C 与双字节标签 T",
                "Whole segments   /   5 B key C, 2 B tag T",
                "Segmentos   /   Clave C (5 B), etiqueta T (2 B)",
            ),
        );
        d.block(x, 599., 528., 39., PLOT);
        for (i, name) in [
            d.l("记录偏移", "Offset", "Inicio"),
            "C / T",
            d.l("数量", "Count", "Total"),
            d.l("长度 B", "Bytes", "Bytes"),
        ]
        .into_iter()
        .enumerate()
        {
            d.txt(x + [9., 138., 270., 370.][i], 618., 18., DIM, name)
        }
        for (i, block) in m.blocks.iter().enumerate() {
            let y = 670. + i as f32 * 42.;
            let mut lengths = block
                .parts
                .iter()
                .filter(|p| p.class.is_some())
                .map(|p| p.length);
            let range = lengths
                .next()
                .map(|first| {
                    let (a, b) = lengths.fold((first, first), |(a, b), n| (a.min(n), b.max(n)));
                    if a == b {
                        a.to_string()
                    } else {
                        format!("{a}–{b}")
                    }
                })
                .unwrap_or_else(|| "—".into());
            let pair = block
                .local_class
                .zip(block.local_label)
                .map_or("—".into(), |(c, t)| format!("C{c} / T{t}"));
            for (j, v) in [
                block.offset.to_string(),
                pair,
                block.matching_headers.to_string(),
                range,
            ]
            .into_iter()
            .enumerate()
            {
                d.num(
                    x + [9., 138., 270., 370.][j],
                    y,
                    20.,
                    if j == 1 { MINT } else { FG },
                    v,
                )
            }
        }
        d.line(x, 798., 1884., 798., 1., GRID);
        let shared = m.shared13.as_ref().map(|s| s.copies).unwrap_or(0);
        d.num(
            x,
            838.,
            19.,
            FG,
            format!("E414    13 bit    {shared} / 4     ·    Code 5"),
        );
        d.txt(
            x,
            881.,
            18.,
            GOLD,
            d.l(
                "C、T 分开编号，无法据此确定设备数量。",
                "C and T do not establish a device count.",
                "C y T no determinan cuántos equipos hay.",
            ),
        );
        d.txt(
            x,
            922.,
            18.,
            DIM,
            d.l(
                "翻页查看接续、历史样本和逐段范围。",
                "Next pages show links, archive and byte spans.",
                "Avance para ver enlaces, archivo y rangos.",
            ),
        );
    } else {
        let h = starlink_sim::m28::history();
        let q = &h.qin;
        let a = &h.legacy;
        d.num(x, 234., 22., MINT, "480 MS/s    ·    E408 / E414 / E431");
        d.txt(
            x,
            282.,
            19.,
            DIM,
            d.l(
                "完整子段按 C、T 和字节长度归组",
                "Groups by C, T and byte length",
                "Grupos por C, T y longitud en bytes",
            ),
        );
        for (i, [c, t, n, k]) in a.histogram.iter().enumerate() {
            let y = 326. + 34. * i as f32;
            if i % 2 == 0 {
                d.block(x, y - 16., 528., 32., PLOT);
            }
            d.num(
                x + 12.,
                y,
                19.,
                FG,
                format!("C{c}   T{t}        {n:>4} B      × {k:>3}"),
            );
        }
        d.txt(
            x,
            591.,
            18.,
            GOLD,
            d.l(
                "三次分片接续时，广播共享值都发生了变化。",
                "Broadcast value changed at all three joins.",
                "El valor cambió en las tres uniones.",
            ),
        );
        d.line(x, 624., 1884., 624., 1., GRID);
        d.num(x, 667., 22., MINT, "Qin    ·    E350");
        for (i, (k, v)) in [
            (
                d.l(
                    "分配数 / 码字数",
                    "Allocations / words",
                    "Asignaciones / bloques",
                ),
                format!("{} / {}", q.rows.len(), q.words()),
            ),
            (
                d.l(
                    "头部起点 / 序号步进",
                    "Headers / steps",
                    "Cabeceras / pasos",
                ),
                format!("{} / {}", q.headers, q.steps),
            ),
            (
                d.l(
                    "相隔四帧 / 全部接续",
                    "4-frame / all joins",
                    "A 4 tramas / uniones",
                ),
                format!("{} / {}", q.lag4(), q.links.len()),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 725. + i as f32 * 47.;
            d.txt(x, y, 20., FG, k);
            d.num(x + 340., y, 20., MINT, v);
        }
        d.txt(
            x,
            883.,
            18.,
            DIM,
            d.l(
                "Qin 为历史系统字节复核，未计入回放帧。",
                "Qin is an archive, excluded from replay.",
                "Qin es un archivo aparte de la reproducción.",
            ),
        );
        let widths = q
            .gap_histogram
            .iter()
            .map(|[n, k]| format!("{n} B × {k}"))
            .collect::<Vec<_>>()
            .join("    ");
        d.num(x, 925., 19., GOLD, format!("Qin     {widths}"));
    }
    pager(d, page, pages)
}
fn m28_page(d: &Canvas, f: &Frame, ev: &starlink_sim::m28::Evidence, pages: usize) {
    let x = 1356.;
    d.block(1336., 144., 568., 873., PANEL);
    d.block(x, 162., 7., 30., MINT);
    d.txt(
        x + 20.,
        177.,
        25.,
        FG,
        d.l(
            "M28   /   终端归属核查",
            "M28   /   Terminal evidence",
            "M28   /   Evidencia de terminal",
        ),
    );
    d.num(
        x,
        229.,
        20.,
        DIM,
        format!("F {}     GPS {}", f.ofdm.clock.counter, f.gps),
    );
    d.txt(
        x,
        282.,
        25.,
        GOLD,
        d.l(
            "终端编号和数量均未知",
            "Terminal ID and count unknown",
            "ID y número de terminales sin verificar",
        ),
    );
    d.txt(
        x,
        328.,
        19.,
        DIM,
        d.l(
            "C 编号仅表示本文件中相同的子段头字段。",
            "C groups equal header fields in this file.",
            "C agrupa campos iguales en esta captura.",
        ),
    );
    d.line(x, 360., 1884., 360., 1., GRID);
    d.txt(
        x,
        395.,
        21.,
        MINT,
        d.l(
            "B8 记录与完整子段",
            "B8 records and whole segments",
            "Registros B8 y segmentos completos",
        ),
    );
    d.block(x, 427., 528., 42., PLOT);
    for (i, h) in [
        d.l("偏移 B", "Byte", "Byte"),
        d.l("类别", "Class", "Clase"),
        d.l("头匹配", "Headers", "Cabeceras"),
        d.l("序号 +1", "Steps", "Pasos"),
    ]
    .iter()
    .enumerate()
    {
        d.txt(x + 10. + i as f32 * 131., 448., 18., DIM, h)
    }
    for (i, b) in ev.blocks.iter().enumerate() {
        let y = 499. + i as f32 * 42.;
        let n = b
            .segments
            .saturating_sub(usize::from(b.partial_start) + usize::from(b.partial_end));
        let cls = b.local_class.map_or("—".into(), |v| format!("C{v}"));
        for (j, v) in [
            b.offset.to_string(),
            cls,
            format!("{} / {n}", b.matching_headers),
            b.adjacent_steps.to_string(),
        ]
        .into_iter()
        .enumerate()
        {
            d.num(x + 10. + j as f32 * 131., y, 20., FG, v)
        }
    }
    d.line(x, 635., 1884., 635., 1., GRID);
    d.txt(
        x,
        673.,
        21.,
        MINT,
        d.l(
            "跨帧接续   /   来自前 4 帧",
            "Links from four frames earlier",
            "Enlaces desde cuatro tramas atrás",
        ),
    );
    if ev.links.is_empty() {
        d.txt(
            x,
            726.,
            20.,
            DIM,
            d.l("未确认接续", "No verified link", "Sin enlace verificado"),
        )
    }
    for (i, l) in ev.links.iter().enumerate() {
        let why = if let Some([a, b]) = l.split_lengths {
            format!(
                "{a} + {b} = {} B   {}",
                a + b,
                if l.bilateral_header_match == Some(true) {
                    "2/2"
                } else {
                    "—"
                }
            )
        } else {
            d.l("完整子段", "Whole segments", "Segmentos enteros")
                .into()
        };
        d.num(
            x,
            724. + i as f32 * 47.,
            20.,
            FG,
            format!(
                "F {} → {}    {why}",
                l.previous_counter, f.ofdm.clock.counter
            ),
        );
    }
    d.line(x, 818., 1884., 818., 1., GRID);
    d.txt(
        x,
        859.,
        19.,
        DIM,
        d.l(
            "2/2 表示左右两侧均预测命中 20 字节头。",
            "2/2 means both sides predict the 20 B header.",
            "2/2 indica acierto desde ambos lados (20 B).",
        ),
    );
    d.txt(
        x,
        908.,
        19.,
        GOLD,
        d.l(
            "字段重复或序号连续不能确定用户身份。",
            "Sequence continuity cannot identify a user.",
            "Una secuencia no identifica al usuario.",
        ),
    );
    pager(d, 2, pages);
}
fn show_records(
    d: &Canvas,
    f: &Frame,
    id: usize,
    l: &starlink_sim::records::Layout,
    page: &mut usize,
    step: i32,
) {
    let r = &f.grid.regions[id];
    let x = 1356.;
    let control = r.kind == Kind::Control;
    if control && let Some(b) = &f.broadcast {
        return show_broadcast(d, f, b, page, step);
    }
    d.block(1336., 144., 568., 873., PANEL);
    d.block(x, 162., 7., 30., color(r.kind));
    d.txt(
        x + 20.,
        177.,
        25.,
        FG,
        format!(
            "{:02}   {}   /   {}",
            id + 1,
            r.label(&f.ofdm),
            d.l("字节结构", "Byte layout", "Estructura")
        ),
    );
    d.txt(
        x,
        232.,
        19.,
        DIM,
        d.l(
            "连续通过校验的系统字节 / 预计容量",
            "Verified prefix / capacity in bytes",
            "Prefijo verificado / capacidad en bytes",
        ),
    );
    d.num(
        x,
        273.,
        29.,
        FG,
        format!("{} / {} B", l.verified_prefix, l.expected),
    );
    let mut rows = vec![];
    let mut dir = "—".to_string();
    if let Some(h) = &l.directory {
        dir = format!("{} B", h.length);
        rows.push((MINT, "CRC24".to_string(), 0, h.length));
        if let Some(entries) = &h.entries {
            for &(off, tag) in entries {
                rows.push((
                    DIM,
                    format!("  tag {tag}"),
                    off,
                    off + if tag == 3 { 5 } else { 2 },
                ));
            }
        }
        if let Some(span) = &l.control_span {
            rows.push((FG, "M5".into(), h.length, span.next_marker));
            if let Some(items) = span.optional {
                for (i, (tag, id)) in items.into_iter().enumerate() {
                    let at = h.length + 66 + 7 * i;
                    rows.push((MINT, format!(" {tag:02X} {id:05}"), at, at + 7));
                }
            }
            rows.push((FG, "08 5D".into(), span.next_marker, span.next_marker + 2));
            if span.next_marker + 2 < l.verified_prefix {
                rows.push((GOLD, "?".into(), span.next_marker + 2, l.verified_prefix))
            }
        }
    }
    let mut children = 0;
    for rec in l.records.iter().chain(&l.prefix_candidates) {
        children += rec.child_lengths.len();
        rows.push((
            color(r.kind),
            format!("0x{} +{}", rec.type_hex.to_uppercase(), rec.header_bytes),
            rec.start,
            rec.stop,
        ));
        for (i, (&start, &n)) in rec.child_starts.iter().zip(&rec.child_lengths).enumerate() {
            let segment = l
                .m28
                .as_ref()
                .and_then(|m| m.blocks.iter().find(|b| b.offset == rec.start))
                .and_then(|b| b.parts.get(i));
            let (ink, text) = match segment {
                Some(p) if p.partial_start || p.partial_end => (
                    GOLD,
                    format!("#{:02}  {}", i + 1, if p.partial_start { "<" } else { ">" }),
                ),
                Some(p) => (
                    FG,
                    match p.class.zip(p.label) {
                        Some((c, t)) => format!(
                            "#{:02} C{c}T{t}{}",
                            i + 1,
                            match p.step {
                                Some(true) => "+",
                                Some(false) => "!",
                                None => "",
                            }
                        ),
                        None => format!("#{:02} ?", i + 1),
                    },
                ),
                None => (FG, format!("  #{:02}", i + 1)),
            };
            rows.push((ink, text, start, start + n));
        }
    }
    d.num(x, 320., 20., MINT, format!("CRC24  {dir}"));
    let tail = l.zero_tail.map_or("—".into(), |v| v.to_string());
    let status = if l.verified_prefix < l.expected {
        d.l(
            "采样或校验不完整",
            "Incomplete observation",
            "Observación incompleta",
        )
    } else if control {
        d.l("广播控制", "Broadcast control", "Control de difusión")
    } else if l.zero_tail.is_some() {
        d.l("记录边界闭合", "Boundaries verified", "Límites verificados")
    } else {
        d.l("未确认完整边界", "Open boundaries", "Límites sin confirmar")
    };
    d.txt(
        x,
        366.,
        22.,
        if control || l.zero_tail.is_some() {
            MINT
        } else {
            GOLD
        },
        status,
    );
    if !control && l.zero_tail.is_some() {
        d.num(
            x + 300.,
            366.,
            19.,
            FG,
            format!(
                "{}  {} {tail} B",
                if l.complemented { "INV" } else { "STD" },
                d.l("零尾", "zeros", "ceros")
            ),
        );
    }
    let label = if !l.prefix_candidates.is_empty() {
        d.l(
            "候选记录 / 子段",
            "Candidates / children",
            "Candidatos / partes",
        )
    } else {
        d.l(
            "外层记录 / 子段",
            "Records / children",
            "Registros / partes",
        )
    };
    if !control {
        d.txt(
            x,
            410.,
            20.,
            FG,
            format!(
                "{label}    {} / {children}",
                l.records.len() + l.prefix_candidates.len()
            ),
        )
    } else {
        d.num(x, 410., 20., FG, format!("ID {}   GPS {}", f.id, f.gps))
    }
    d.block(x, 446., 528., 42., PLOT);
    d.txt(x + 10., 467., 19., DIM, d.l("层级", "Level", "Nivel"));
    d.num(x + 176., 467., 19., DIM, "[start, stop)");
    d.num(x + 448., 467., 19., DIM, "bytes");
    let intro = 5 * usize::from(l.m28.is_some());
    let pages = rows.len().div_ceil(10).max(1) + intro;
    *page = ((*page).min(pages - 1) as i32 + step).rem_euclid(pages as i32) as usize;
    if *page < intro
        && let Some(m) = &l.m28
    {
        if *page == 0 {
            return fragment_lengths(d, f, m, pages);
        }
        if *page == 2 {
            return m28_page(d, f, m, pages);
        }
        if *page == 4 {
            return segment_columns(d, f, m, pages);
        }
        return m28_analysis(d, f, l, *page, pages);
    }
    for (i, (c, name, a, b)) in rows.iter().skip(10 * (*page - intro)).take(10).enumerate() {
        let y = 510. + i as f32 * 36.;
        d.num(x + 8., y, 20., *c, name);
        d.num(x + 146., y, 20., *c, format!("[{a:6}, {b:6})"));
        d.num(x + 434., y, 20., *c, format!("{:6}", b - a));
    }
    if rows.is_empty() {
        d.mid(
            1620.,
            655.,
            21.,
            DIM,
            d.l(
                "无已验证的记录",
                "No verified records",
                "Sin registros verificados",
            ),
        )
    }
    d.line(x, 862., 1884., 862., 1., GRID);
    d.txt(
        x,
        895.,
        18.,
        DIM,
        if l.m28.is_some() {
            d.l(
                "子段 + 序号加一　< 首片　> 尾片　! 不连续",
                "+ step   < first   > last   ! discontinuity",
                "+ paso   < inicio   > fin   ! discontinuidad",
            )
        } else if control {
            d.l(
                "可选条目显示标签和编号。",
                "Optional rows show tag and ID.",
                "Filas opcionales con etiqueta e ID.",
            )
        } else {
            d.l(
                "偏移从 0 开始，+ 为头长，# 为子段。",
                "Zero-based offsets. + header bytes, # child.",
                "Desde cero. + cabecera en bytes, # parte.",
            )
        },
    );
    d.txt(
        x,
        930.,
        18.,
        GOLD,
        d.l(
            "边界不能确定业务含义。",
            "Service semantics remain unknown.",
            "Servicio sin identificar.",
        ),
    );
    pager(d, *page, pages)
}

impl App {
    pub fn atlas_view(&mut self, ui: &mut Ui, d: &Canvas) {
        let key = |k| ui.ctx().input(|i| i.key_pressed(k));
        let button = |name: &str, x: f32, y: f32, w: f32, h: f32| {
            ui.interact(
                d.area(x, y, w, h),
                Id::unique(("atlas", name)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        };
        let state = &mut self.atlas;
        let icon = 54. * d.scale;
        d.p.image(
            self.logo.id(),
            Rect::from_center_size(d.pt(45., 34.), vec2(icon, icon)),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Ink::WHITE,
        );
        d.txt(
            86.,
            34.,
            30.,
            FG,
            d.l("OFDM 帧格", "Frame grid", "Mapa OFDM"),
        );
        d.block(345., 11., 188., 47., PANEL);
        d.mid(
            439.,
            35.,
            21.,
            MINT,
            d.l("监测台  [G]", "Monitor  [G]", "Monitor  [G]"),
        );
        if button("back", 345., 11., 188., 47.) {
            state.open = false;
            state.running = false;
            self.last = Instant::now()
        }
        if key(Key::M) || button("source", 558., 11., 251., 47.) {
            state.source = (state.source + 1) % self.captures.len();
            state.frame = 0;
            state.focus = None;
        }
        if key(Key::L) || button("lang", 1610., 10., 104., 49.) {
            self.lang = (self.lang + 1) % 3;
            if self.lang == 0 && !self.cjk {
                self.lang = 1;
            }
        }
        let c = &self.captures[state.source];
        let frames = c.atlas().collect::<Vec<_>>();
        let n = frames.len();
        d.block(558., 11., 251., 47., PANEL);
        d.mid(
            683.,
            35.,
            22.,
            FG,
            format!("IQ  {} MS/s    [M]", c.profile.spec().3),
        );
        if key(Key::Space) || button("auto", 1728., 10., 176., 49.) {
            state.running = !state.running;
            state.last = Instant::now()
        }
        d.mid(1662., 35., 22., DIM, ["中文", "EN", "ES"][self.lang]);
        d.block(1728., 10., 176., 49., rgb(0x16504c));
        d.mid(
            1816.,
            35.,
            21.,
            MINT,
            if state.running {
                d.l("暂停", "Pause", "Pausa")
            } else {
                d.l("逐帧播放", "Play frames", "Reproducir")
            },
        );
        if state.running {
            if state.last.elapsed().as_secs_f64() >= 1.5 {
                state.frame = (state.frame + 1) % n;
                state.last = Instant::now();
                state.focus = None
            }
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(60));
        }
        if key(Key::ArrowRight) || key(Key::ArrowLeft) || key(Key::Home) || key(Key::End) {
            state.frame = if key(Key::Home) {
                0
            } else if key(Key::End) {
                n - 1
            } else if key(Key::ArrowRight) {
                (state.frame + 1) % n
            } else {
                (state.frame + n - 1) % n
            };
            state.running = false;
            state.focus = None;
        }
        let width = 1888. / n as f32;
        for (i, f) in frames.iter().enumerate() {
            let x = 16. + i as f32 * width;
            if button(&format!("f{i}"), x, 77., width - 4., 51.) {
                state.frame = i;
                state.focus = None;
                state.running = false;
            }
            let active = i == state.frame;
            let edge = f.time_ms < 0. || f.grid.observed < grid::SIZE;
            let ink = if edge {
                GOLD
            } else if active {
                MINT
            } else {
                FG
            };
            d.block(
                x,
                77.,
                width - 4.,
                51.,
                if active { rgb(0x25535b) } else { PANEL },
            );
            if active {
                d.block(x, 125., width - 4., 3., ink)
            }
            d.mid(
                x + width * 0.5 - 2.,
                102.,
                22.,
                ink,
                format!("{}{}", title(c.profile, i), if edge { " *" } else { "" }),
            );
        }
        let f = frames[state.frame];
        let g = &f.grid;
        let regions = &g.regions;
        d.num(844., 35., 25., MINT, title(c.profile, state.frame));
        d.num(942., 35., 22., FG, format!("GPS  {}", f.gps));
        d.num(1270., 35., 20., DIM, format!("{:.6} ms", f.time_ms));
        if key(Key::V) || button("doppler", 1446., 11., 156., 47.) {
            state.doppler = !state.doppler;
        }
        d.block(
            1446.,
            11.,
            156.,
            47.,
            if state.doppler { rgb(0x16504c) } else { PANEL },
        );
        d.mid(
            1524.,
            35.,
            20.,
            MINT,
            d.l("多普勒 [V]", "Doppler [V]", "Doppler [V]"),
        );
        state.region = state.region.min(regions.len() - 1);
        if key(Key::ArrowUp) || key(Key::ArrowDown) {
            state.region = (state.region
                + if key(Key::ArrowUp) {
                    regions.len() - 1
                } else {
                    1
                })
                % regions.len();
            state.focus = None;
            state.running = false;
        }
        if key(Key::Z) || button("zoom", 925., 153., 183., 39.) {
            state.zoom = !state.zoom
        }
        if key(Key::D) || button("layer", 1118., 153., 184., 39.) {
            state.magnitude = !state.magnitude
        }
        d.block(16., 144., 1304., 424., PANEL);
        d.txt(
            36.,
            173.,
            23.,
            FG,
            d.l(
                "帧体  /  时隙 × 子载波",
                "Body  /  slot × carrier",
                "Cuerpo  /  slot × portadora",
            ),
        );
        for (x, col, label) in [
            (389., PILOT, d.l("导频", "Pilots", "Pilotos")),
            (540., Ink::WHITE, d.l("中心空载波", "DC nulls", "Nulos DC")),
            (739., ABSENT, d.l("缺样", "Missing", "Sin señal")),
        ] {
            d.block(x, 165., 18., 18., col);
            d.txt(x + 28., 174., 19., DIM, label);
        }
        d.block(925., 153., 183., 39., PLOT);
        d.block(1118., 153., 184., 39., PLOT);
        d.mid(
            1016.,
            173.,
            19.,
            MINT,
            if state.zoom {
                d.l("全帧  [Z]", "Full  [Z]", "Todo  [Z]")
            } else {
                d.l("放大  [Z]", "Zoom  [Z]", "Ampliar  [Z]")
            },
        );
        d.mid(
            1210.,
            173.,
            19.,
            MINT,
            if state.magnitude {
                d.l("分区  [D]", "Regions  [D]", "Regiones  [D]")
            } else {
                d.l("幅度  [D]", "Amplitude [D]", "Amplitud [D]")
            },
        );
        let (x, y, w, h) = (92., 207., 1200., 270.);
        let anchor = state.focus.unwrap_or(regions[state.region].start);
        let (lo, count) = if state.zoom {
            ((anchor / 1004).saturating_sub(5).min(280), 20)
        } else {
            (0, 300)
        };
        if !state
            .texture
            .as_ref()
            .is_some_and(|(gps, m, _)| *gps == f.gps && *m == state.magnitude)
        {
            let tex = ui.ctx().load_texture(
                "frame-grid",
                render(f, state.magnitude),
                TextureOptions::NEAREST,
            );
            state.texture = Some((f.gps.clone(), state.magnitude, tex));
        }
        let uv = Rect::from_min_max(
            pos2(lo as f32 / 300., 0.),
            pos2((lo + count) as f32 / 300., 1.),
        );
        d.p.image(
            state.texture.as_ref().unwrap().2.id(),
            d.area(x, y, w, h),
            uv,
            Ink::WHITE,
        );
        if !state.magnitude {
            let mut markers: Vec<(f32, f32)> = vec![];
            for (j, r) in regions.iter().enumerate() {
                if r.observed == 0 {
                    continue;
                }
                let pos = grid::coord(r.start + r.observed / 2);
                if !(lo + 2..lo + 2 + count).contains(&pos.s) {
                    continue;
                }
                let u = x + (pos.s - 2 - lo) as f32 * w / count as f32 + 0.5 * w / count as f32;
                let v = (y + (511 - pos.k) as f32 * h / 1024.).clamp(y + 13., y + h - 13.);
                let offset = marker(&mut markers, u, v, y, h) - v;
                if offset != 0. {
                    d.line(u, v, u, v + offset, 1., BG)
                }
                d.p.circle_filled(d.pt(u, v + offset), 12. * d.scale, BG);
                d.mid(
                    u,
                    v + offset,
                    16.,
                    if state.region == j { MINT } else { FG },
                    (j + 1).to_string(),
                )
            }
        }
        for (offset, t) in [
            (0., "+511"),
            (0.25, "+256"),
            (0.5, "0"),
            (0.75, "-256"),
            (1., "-512"),
        ] {
            d.mid(52., y + offset * h, 18., DIM, t)
        }
        for j in 0..=10 {
            let u = x + w * ((j * count / 10).min(count - 1) as f32 + 0.5) / count as f32;
            d.line(u, y + h, u, y + h + 5., 1., DIM);
            d.mid(
                u,
                500.,
                18.,
                DIM,
                (lo + 2 + (j * count / 10).min(count - 1)).to_string(),
            )
        }
        let resp = ui
            .interact(d.area(x, y, w, h), Id::unique("grid-hover"), Sense::click())
            .on_hover_cursor(CursorIcon::Crosshair);
        let mut pointer = None;
        if let Some(pos) = resp.hover_pos() {
            let s = 2
                + lo
                + ((((pos.x - d.rect.left()) / d.sx - x) / w * count as f32) as usize)
                    .min(count - 1);
            let k = 511 - ((((pos.y - d.rect.top()) / d.sy - y) / h * 1024.) as i32).clamp(0, 1023);
            pointer = Some((s, k));
            if resp.clicked()
                && let Cell::Data(i) = grid::cell(s, k)
            {
                state.focus = Some(i);
                state.region = g.region(i);
                state.running = false;
            }
        }
        if key(Key::OpenBracket) || key(Key::CloseBracket) {
            let i = state.focus.unwrap_or(regions[state.region].start);
            let r = if key(Key::OpenBracket) {
                i.saturating_sub(1)
            } else {
                (i + 1).min(grid::SIZE - 1)
            };
            state.focus = Some(r);
            state.region = g.region(r);
            state.running = false;
        }
        let selected = state.focus.unwrap_or(regions[state.region].start);
        let pos = grid::coord(selected);
        if (lo + 2..lo + 2 + count).contains(&pos.s) {
            let u = x + (pos.s - 2 - lo) as f32 * w / count as f32 + 0.5 * w / count as f32;
            let v = y + (511 - pos.k) as f32 * h / 1024.;
            d.p.circle_stroke(d.pt(u, v), 6. * d.scale, Stroke::new(2., BG));
            d.p.circle_stroke(d.pt(u, v), 8. * d.scale, Stroke::new(1.5, Ink::WHITE));
        }
        let (s, k) = pointer.unwrap_or((pos.s, pos.k));
        let note = match grid::cell(s, k) {
            Cell::Pilot => format!(
                "s {s}    k {k:+}      {}",
                d.l(
                    "边缘导频，用于跟踪公共相位与相位斜率，不计入 q。",
                    "Pilot: common phase and slope tracking, excluded from q.",
                    "Piloto de fase y pendiente, fuera de q."
                )
            ),
            Cell::Null => format!(
                "s {s}    k {k:+}      {}",
                d.l(
                    "中心空载波，不计入 q，无分配。",
                    "DC null, not counted in q.",
                    "Nulo central, fuera de q."
                )
            ),
            Cell::Data(i) => {
                let id = g.region(i);
                let r = &regions[id];
                let within = i - r.start;
                let cw = r.width(&f.ofdm).map_or(String::new(), |b| {
                    format!("  CW {:02} +{:04}", within / b + 1, within % b)
                });
                let iq =
                    g.iq.get(i)
                        .map_or("I/Q  —".into(), |[a, b]| format!("I {a:+.4}   Q {b:+.4}"));
                format!(
                    "s {s:03}   q {:04}   k {k:+04}    RE {i:06}   #{:02} {}{cw}     {iq}",
                    i % 1004,
                    id + 1,
                    r.label(&f.ofdm)
                )
            }
        };
        d.num(36., 539., 20., MINT, note);
        d.block(16., 580., 1304., 437., PANEL);
        for (u, t) in [
            (50., "#"),
            (114., d.l("区域", "Area", "Zona")),
            (238., d.l("调制", "Mod.", "Mod.")),
            (378., d.l("起点 (s,q,k)", "First (s,q,k)", "Inicio (s,q,k)")),
            (635., d.l("末点 (s,q,k)", "Last (s,q,k)", "Fin (s,q,k)")),
            (890., "N"),
            (1025., d.l("实测", "Measured", "Medidos")),
            (1175., d.l("校验", "Checks", "Control")),
        ] {
            d.txt(u, 607., 19., DIM, t);
        }
        let dy = (378. / regions.len() as f32).min(65.);
        for (i, r) in regions.iter().enumerate() {
            let top = 631. + dy * i as f32;
            let cy = top + (dy - 2.) / 2.;
            if button(&format!("r{i}"), 26., top, 1284., dy - 2.) {
                state.region = i;
                state.focus = None;
                state.running = false
            }
            if i == state.region {
                d.block(26., top, 1284., dy - 2., rgb(0x395573))
            }
            d.block(33., top + 3., 7., dy - 8., color(r.kind));
            let status = match r.kind {
                Kind::H1 | Kind::H2 => "CRC8 OK".into(),
                Kind::Control => "CRC24 OK".into(),
                Kind::Allocation(j) => {
                    let a = &f.ofdm.allocations[j];
                    if a.checks.is_empty() {
                        "—".into()
                    } else {
                        format!("{}/{}", a.passed(), a.checks.len())
                    }
                }
                Kind::Suffix => match r.reference_rms {
                    Some(v) => format!("rms {v:.3}"),
                    None => "—".into(),
                },
            };
            for (u, t) in [
                (50., format!("{:02}", i + 1)),
                (114., r.label(&f.ofdm)),
                (238., fmt(f, r)),
                (378., coords(r.first)),
                (635., coords(r.last)),
                (890., format!("{}", r.stop - r.start)),
                (1025., r.observed.to_string()),
                (1175., status),
            ] {
                d.num(
                    u,
                    cy,
                    20.,
                    if r.observed < r.stop - r.start {
                        GOLD
                    } else if u > 1150. {
                        MINT
                    } else {
                        FG
                    },
                    t,
                )
            }
        }
        let layout = match g.regions[state.region].kind {
            Kind::Control => Some(&f.control),
            Kind::Allocation(i) => Some(&f.ofdm.allocations[i].layout),
            _ => None,
        };
        let active = (state.source, state.frame, state.region);
        if state.active != active {
            state.page = if state.active.0 == usize::MAX {
                arg("--page")
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(1)
                    .saturating_sub(1)
            } else {
                0
            };
            state.active = active;
        }
        if state.doppler && key(Key::B) && layout.is_some() {
            state.doppler = false;
            state.records = false;
        }
        if state.doppler {
            geometry(d, &frames, state.frame, c.rf(state.rf));
        } else if let Some(l) = layout {
            let y = if state.records { 955. } else { 154. };
            if button("records", 1660., y, 220., 45.) || key(Key::B) {
                state.records = !state.records;
                state.running = false
            }
            let (y, label) = if state.records {
                let next = key(Key::PageDown) || button("next", 1560., 955., 60., 45.);
                let prev = key(Key::PageUp) || button("prev", 1356., 955., 60., 45.);
                show_records(
                    d,
                    f,
                    state.region,
                    l,
                    &mut state.page,
                    i32::from(next) - i32::from(prev),
                );
                (
                    955.,
                    d.l("星座图  [B]", "Scatter  [B]", "Constelación  [B]"),
                )
            } else {
                inspect(d, f, state.region, state.focus);
                (
                    154.,
                    d.l("字节结构  [B]", "Byte layout  [B]", "Estructura  [B]"),
                )
            };
            d.block(1660., y, 220., 45., GRID);
            d.mid(1770., y + 23., 20., MINT, label);
        } else {
            inspect(d, f, state.region, state.focus)
        }
        let note = if f.time_ms < 0. {
            d.l(
                "* PSS 起点外推，帧体完整",
                "* PSS start extrapolated, body complete",
                "* Inicio PSS extrapolado, cuerpo completo",
            )
        } else if g.observed < grid::SIZE {
            d.l(
                "* 截断帧，灰区仅有头部预测",
                "* Truncated, gray area is predicted only",
                "* Truncada, gris solo predicción",
            )
        } else {
            d.l(
                "附录 A   /   统一 H1 增益，最多 4000 点",
                "Appendix A   /   H1 gain, up to 4000 points",
                "Apéndice A   /   ganancia H1, hasta 4000 puntos",
            )
        };
        d.txt(
            32.,
            1050.,
            19.,
            if g.observed < grid::SIZE || f.time_ms < 0. {
                GOLD
            } else {
                DIM
            },
            note,
        );
        d.num(638., 1050., 20., FG, format!("{} / 301200 RE", g.observed));
        d.txt(
            960.,
            1050.,
            19.,
            DIM,
            d.l(
                "左右切帧   ·   上下选区   ·   [ ] 逐资源   ·   点击图中采样点",
                "Left/right: frame   ·   Up/down: region   ·   [ ] step RE   ·   Click grid",
                "Izq./der. trama   ·   Arriba/abajo zona   ·   [ ] recorrer RE",
            ),
        );
        d.num(
            1798.,
            1050.,
            19.,
            DIM,
            concat!("v", env!("CARGO_PKG_VERSION")),
        );
    }
}
pub fn marker(markers: &mut Vec<(f32, f32)>, x: f32, y: f32, top: f32, height: f32) -> f32 {
    let y = [
        0., 28., -28., 56., -56., 84., -84., 112., -112., 140., -140., 168., -168., 196., -196.,
        224., -224.,
    ]
    .into_iter()
    .map(|dv| y + dv)
    .find(|&v| {
        v >= top + 11.
            && v <= top + height - 11.
            && markers.iter().all(|&(a, b)| (a - x).hypot(b - v) > 25.)
    })
    .unwrap_or(y);
    markers.push((x, y));
    y
}
