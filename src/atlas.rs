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
        Kind::Control => d.l("广播控制区", "Broadcast control", "Control de difusión"),
        Kind::Allocation(_) => d.l("码字分配区", "Codeword allocation", "Bloque asignado"),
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
        d.num(1308., 35., 22., DIM, format!("{:.6} ms", f.time_ms));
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
        inspect(d, f, state.region, state.focus);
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
