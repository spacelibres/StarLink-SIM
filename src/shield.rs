//! Offline replay of the October S-band power archive.
use crate::paint::*;
use eframe::egui::*;
use starlink_sim::sband::*;
use std::path::PathBuf;

const SPEED: [i64; 7] = [1, 2, 5, 10, 30, 60, 300];
const W: usize = 720;
const H: usize = 500;
const X: f32 = 150.;
const Y: f32 = 170.;
const WIDTH: f32 = 1194.;
const HEIGHT: f32 = 412.;
fn hms(t: i64) -> String {
    let s = t / SECOND;
    format!("{:02}:{:02}:{:02}", s / 3600 % 24, s / 60 % 60, s % 60)
}
fn clock(t: i64) -> String {
    format!("{}.{:03}", hms(t), t / 1000 % 1000)
}
fn jump_time(input: &str, t: i64) -> Option<i64> {
    let mut s = input.trim().trim_end_matches('Z').replace(' ', "T");
    if !s.contains('T') {
        s = format!("2025-10-{:02}T{s}", t / DAY + 1);
    }
    if s.len() == 19 {
        s.push_str(".000")
    }
    timestamp(&s)
}
fn heat(db: f32) -> Ink {
    let stops = [rgb(0x0e1b30), rgb(0x175178), rgb(0x32afc2), MINT, GOLD, FG];
    let a = (db / 6.).clamp(0., 5.);
    let j = (a as usize).min(4);
    let ramp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * (a - j as f32)) as u8;
    let (l, r) = (stops[j], stops[j + 1]);
    Ink::from_rgb(ramp(l.r(), r.r()), ramp(l.g(), r.g()), ramp(l.b(), r.b()))
}
fn edges(full: bool) -> (f64, f64) {
    if full {
        (2067.6 - 0.260417, 2067.6 + 0.260417)
    } else {
        (2067.45, 2067.55)
    }
}
fn waterfall(data: &Archive, full: bool) -> ColorImage {
    let (lo, hi) = edges(full);
    let mut im = ColorImage::filled([W, H], GRID);
    let groups: Vec<_> = (0..N)
        .filter_map(|k| {
            let f = freq(k);
            (lo..hi)
                .contains(&f)
                .then(|| (k, H - 1 - ((f - lo) / (hi - lo) * H as f64) as usize))
        })
        .collect();
    for x in 0..W {
        // One sample at each UTC second cell's center. No interpolation in gaps.
        if let Some(row) = data.at(data.left + x as i64 * SECOND + SECOND / 2) {
            let mut values = [0f32; H];
            for &(k, y) in &groups {
                values[y] = values[y].max(row.power[k])
            }
            for (y, v) in values.iter().enumerate() {
                im.pixels[y * W + x] = heat(*v)
            }
        }
    }
    im
}
pub struct Player {
    source: anyhow::Result<Archive>,
    texture: Option<TextureHandle>,
    t: i64,
    speed: usize,
    full: bool,
    looped: bool,
    jump: Option<String>,
}

impl Player {
    pub fn open(root: PathBuf, start: Option<String>) -> Self {
        let mut t = 0;
        let source = Archive::open(root).and_then(|mut data| {
            t = match start {
                None => data.first,
                Some(s) => timestamp(s.trim_end_matches('Z'))
                    .filter(|&v| (data.first..data.end).contains(&v))
                    .ok_or_else(|| anyhow::anyhow!("--utc 2025-10-DDTHH:MM:SS.sssZ"))?,
            };
            data.load(t)?;
            Ok(data)
        });
        Self {
            source,
            t,
            texture: None,
            speed: 0,
            full: false,
            looped: false,
            jump: None,
        }
    }
    pub fn draw(
        &mut self,
        ui: &mut Ui,
        d: &Canvas,
        logo: &TextureHandle,
        playing: &mut bool,
        dt: f64,
    ) -> bool {
        let editing = self.jump.is_some();
        let key = |k| !editing && ui.ctx().input(|i| i.key_pressed(k));
        let button = |x: f32, y: f32, w: f32, label: &str, active: bool| {
            let r = ui
                .interact(
                    d.area(x, y, w, 48.),
                    Id::unique(("shield", x as i32, y as i32)),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            d.block(
                x,
                y,
                w,
                48.,
                if active {
                    MINT
                } else if r.hovered() {
                    GRID
                } else {
                    PANEL
                },
            );
            d.mid(
                x + w / 2.,
                y + 24.,
                22.,
                if active { BG } else { FG },
                label,
            );
            r.clicked()
        };
        for j in 0..3 {
            let path = (0..=96)
                .map(|i| {
                    let x = i as f32 * 20.;
                    d.pt(
                        x,
                        100. - 0.12 * (x - 790.) + 0.00005 * (x - 790.).powi(2) + 14. * j as f32,
                    )
                })
                .collect();
            d.trace(path, 1.3, rgb(0x194052));
        }
        let size = 58. * d.scale;
        d.p.image(
            logo.id(),
            Rect::from_center_size(d.pt(60., 51.), vec2(size, size)),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Ink::WHITE,
        );
        d.txt(
            112.,
            49.,
            35.,
            FG,
            d.l(
                "星盾 S 波段回放",
                "Starshield S-band replay",
                "Starshield · banda S",
            ),
        );
        d.num(
            550.,
            50.,
            21.,
            MINT,
            concat!("SPACELIBRE   /   RF REPLAY    v", env!("CARGO_PKG_VERSION")),
        );
        let language =
            button(1760., 26., 126., d.l("中文  L", "EN  L", "ES  L"), false) || key(Key::L);
        let data = match &mut self.source {
            Ok(s) => s,
            Err(e) => {
                *playing = false;
                d.txt(
                    98.,
                    405.,
                    32.,
                    GOLD,
                    d.l(
                        "无法读取录播，请检查 starshield.path 或 --starshield 目录",
                        "Check starshield.path or --starshield directory",
                        "Revise starshield.path o la ruta --starshield",
                    ),
                );
                d.txt(98., 472., 23., DIM, format!("{e:#}"));
                return language;
            }
        };
        if *playing {
            self.t += (dt * SECOND as f64 * SPEED[self.speed] as f64).round() as i64;
            if self.t >= data.end {
                if self.looped {
                    self.t = data.first + (self.t - data.first) % (data.end - data.first)
                } else {
                    self.t = data.end - 1;
                    *playing = false
                }
            }
        }
        let play = if *playing {
            d.l("暂停", "Pause", "Pausa")
        } else {
            d.l("播放", "Play", "Reproducir")
        };
        if button(34., 994., 221., &format!("{play}   Space"), true) || key(Key::Space) {
            self.jump = None;
            if self.t == data.end - 1 {
                self.t = data.first
            }
            *playing = !*playing;
            ui.ctx().request_repaint();
        }
        let mut target = None;
        if button(269., 994., 128., d.l("上条", "Prev", "Anterior"), false) || key(Key::ArrowLeft)
        {
            target = Some(data.step(self.t, false))
        }
        if button(409., 994., 128., d.l("下条", "Next", "Siguiente"), false) || key(Key::ArrowRight)
        {
            target = Some(data.step(self.t, true))
        }
        if button(550., 994., 124., "-60 s", false) || key(Key::PageUp) {
            target = Some(self.t - 60 * SECOND)
        }
        if button(686., 994., 124., "+60 s", false) || key(Key::PageDown) {
            target = Some(self.t + 60 * SECOND)
        }
        if button(
            826.,
            994.,
            152.,
            &format!("{}×   S", SPEED[self.speed]),
            false,
        ) || key(Key::S)
        {
            self.speed = (self.speed + 1) % SPEED.len();
            ui.ctx().request_repaint();
        }
        if button(
            994.,
            994.,
            157.,
            d.l("循环   R", "Loop   R", "Bucle   R"),
            self.looped,
        ) || key(Key::R)
        {
            self.looped = !self.looped;
            ui.ctx().request_repaint();
        }
        if button(1165., 994., 122., "Home", false) || key(Key::Home) {
            target = Some(data.first)
        }
        if button(1301., 994., 105., "End", false) || key(Key::End) {
            target = Some(data.end - 1)
        }
        if button(
            1420.,
            994.,
            218.,
            d.l("强峰示例", "Strong peak", "Pico intenso"),
            false,
        ) {
            target = timestamp("2025-10-12T00:27:15.526")
        }
        if button(
            1652.,
            994.,
            234.,
            d.l("缺测示例", "Gap example", "Sin muestras"),
            false,
        ) {
            target = timestamp("2025-10-03T16:00:50.000")
        }
        let day = self.t / DAY;
        d.num(36., 871., 22., MINT, "2025 / 10");
        for i in 0..14 {
            if button(
                191. + 122. * i as f32,
                847.,
                109.,
                &format!("{:02}", i + 1),
                day == i,
            ) {
                target = Some((i * DAY + self.t % DAY).clamp(
                    (i * DAY).max(data.first),
                    ((i + 1) * DAY - 1).min(data.end - 1),
                ))
            }
        }
        let start = (day * DAY).max(data.first);
        let end = ((day + 1) * DAY).min(data.end);
        let bar = ui
            .interact(
                d.area(194., 915., 1514., 54.),
                Id::unique("utc-day"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        let day_at = |p: Pos2| {
            start
                + ((((p.x - d.rect.left()) / d.sx - 194.) / 1514.).clamp(0., 1.) as f64
                    * (end - start - 1) as f64)
                    .round() as i64
        };
        if (bar.clicked() || bar.dragged())
            && let Some(p) = bar.interact_pointer_pos()
        {
            target = Some(day_at(p))
        }
        if let Some(p) = bar.hover_pos() {
            bar.on_hover_text(format!("{} UTC", clock(day_at(p))));
        }
        d.num(35., 941., 23., DIM, hms(start));
        d.num(1758., 941., 23., DIM, hms(end - 1));
        d.block(194., 936., 1514., 10., GRID);
        let progress = 1514. * (self.t - start) as f32 / (end - start) as f32;
        d.block(194., 936., progress, 10., PRIMARY);
        for i in 0..=24 {
            let x = 194. + 1514. * i as f32 / 24.;
            d.line(x, 926., x, 954., 1., DIM)
        }
        d.p.circle_filled(d.pt(194. + progress, 941.), 11. * d.scale, MINT);
        let graph = ui
            .interact(
                d.area(X, Y, WIDTH, HEIGHT),
                Id::unique("utc-window"),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::Crosshair);
        let graph_at = |p: Pos2| {
            data.left
                + ((((p.x - d.rect.left()) / d.sx - X) / WIDTH).clamp(0., 1.) as f64
                    * (SPAN - 1) as f64) as i64
        };
        if graph.clicked()
            && let Some(p) = graph.interact_pointer_pos()
        {
            target = Some(graph_at(p))
        }
        if let Some(p) = graph.hover_pos() {
            let (lo, hi) = edges(self.full);
            let f = hi - ((p.y - d.rect.top()) / d.sy - Y) as f64 / HEIGHT as f64 * (hi - lo);
            let t = graph_at(p);
            let k = ((f - 2067.6) * 1e6 / STEP + N as f64 / 2.)
                .floor()
                .clamp(0., (N - 1) as f64) as usize;
            let level = data
                .at(t)
                .map_or("--".to_owned(), |row| format!("{:.2} dB", row.power[k]));
            graph.on_hover_text(format!("{} UTC   {:.6} MHz   {}", clock(t), freq(k), level));
        }
        if let Some(t) = target {
            self.jump = None;
            self.t = t.clamp(data.first, data.end - 1);
            *playing = false;
            ui.ctx().request_repaint()
        }
        if button(
            1134.,
            105.,
            210.,
            if self.full {
                "520.834 kHz   Z"
            } else {
                "100 kHz   Z"
            },
            false,
        ) || key(Key::Z)
        {
            self.full = !self.full;
            ui.ctx().request_repaint();
            self.texture = None;
        }
        let toggle = button(
            1026.,
            26.,
            140.,
            if editing {
                "Esc"
            } else {
                d.l("定位 T", "Go to T", "Ir a T")
            },
            editing,
        );
        if toggle || key(Key::T) {
            self.jump = (!editing).then(String::new);
            *playing = false;
            ui.ctx().request_repaint();
        }
        if let Some(text) = &mut self.jump {
            let value = jump_time(text, self.t).filter(|v| (data.first..data.end).contains(v));
            let go = button(1620., 26., 118., "Enter", value.is_some());
            let input = ui.put(
                d.area(1180., 26., 426., 48.),
                TextEdit::singleline(text)
                    .hint_text("HH:MM:SS.sss  /  ISO UTC")
                    .font(FontId::monospace(24. * d.scale))
                    .text_color(if value.is_some() { MINT } else { GOLD })
                    .char_limit(25),
            );
            if !editing {
                input.request_focus()
            }
            if (go || ui.ctx().input(|i| i.key_pressed(Key::Enter)))
                && let Some(v) =
                    jump_time(text, self.t).filter(|v| (data.first..data.end).contains(v))
            {
                *playing = false;
                self.t = v;
                self.jump = None;
                ui.ctx().request_repaint()
            } else if ui.ctx().input(|i| i.key_pressed(Key::Escape)) {
                self.jump = None;
                ui.ctx().request_repaint()
            }
        } else {
            d.num(
                1200.,
                50.,
                29.,
                FG,
                format!("2025-10-{:02}  {} UTC", self.t / DAY + 1, clock(self.t)),
            );
        }
        match data.load(self.t) {
            Err(e) => {
                *playing = false;
                d.txt(
                    80.,
                    435.,
                    27.,
                    GOLD,
                    format!(
                        "{}  {e:#}",
                        d.l("读取失败", "Read error", "Error de lectura")
                    ),
                );
                return language;
            }
            Ok(true) => self.texture = None,
            _ => {}
        }
        let im = self.texture.get_or_insert_with(|| {
            ui.ctx().load_texture(
                "S-band",
                waterfall(data, self.full),
                TextureOptions::NEAREST,
            )
        });
        d.txt(
            34.,
            129.,
            25.,
            FG,
            d.l("时频瀑布图", "Waterfall", "Cascada"),
        );
        d.num(244., 129., 21., DIM, "MHz   /   12 min");
        d.txt(
            524.,
            129.,
            20.,
            DIM,
            d.l(
                "相对中位功率",
                "Relative to median",
                "Respecto a la mediana",
            ),
        );
        d.num(795., 129., 19., DIM, "0");
        for j in 0..200 {
            d.block(822. + j as f32, 122., 1.5, 14., heat(j as f32 * 30. / 199.))
        }
        d.num(1034., 129., 19., FG, "30 dB");
        d.p.image(
            im.id(),
            d.area(X, Y, WIDTH, HEIGHT),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Ink::WHITE,
        );
        let (lo, hi) = edges(self.full);
        for j in 0..=4 {
            let y = Y + HEIGHT * j as f32 / 4.;
            d.num(
                31.,
                y,
                20.,
                DIM,
                format!("{:.3}", hi - (hi - lo) * j as f64 / 4.),
            );
            d.line(X - 10., y, X, y, 1., DIM);
        }
        for j in 0..=6 {
            let x = X + WIDTH * j as f32 / 6.;
            d.num(x - 50., 610., 20., DIM, hms(data.left + j * 120 * SECOND));
            d.line(x, Y, x, Y + HEIGHT, 1., Ink::from_white_alpha(35))
        }
        let cursor = X + WIDTH * (self.t - data.left) as f32 / SPAN as f32;
        d.line(cursor, Y - 7., cursor, Y + HEIGHT + 5., 2., GOLD);
        d.block(cursor - 5., Y - 8., 10., 8., GOLD);
        details(d, data.at(self.t), self.full);
        language
    }
}
fn details(d: &Canvas, row: Option<&Spectrum>, full: bool) {
    d.block(1400., 104., 486., 715., PLOT);
    d.txt(
        1430.,
        143.,
        26.,
        MINT,
        d.l("当前记录", "Current record", "Registro actual"),
    );
    d.txt(
        34.,
        658.,
        24.,
        FG,
        d.l("单条功率谱", "Power spectrum", "Espectro"),
    );
    d.num(
        320.,
        658.,
        20.,
        DIM,
        "dB    /    5 208 bins    /    100.0065 Hz",
    );
    d.block(X, 687., WIDTH, 111., PLOT);
    let Some(row) = row else {
        d.mid(
            1643.,
            345.,
            33.,
            GOLD,
            d.l("缺测", "No sample", "Sin muestra"),
        );
        d.mid(
            1643.,
            406.,
            22.,
            DIM,
            d.l(
                "灰色区域没有记录",
                "Gray indicates gaps",
                "Gris indica huecos",
            ),
        );
        d.mid(
            742.,
            742.,
            23.,
            DIM,
            d.l(
                "没有覆盖此时刻的积分记录",
                "No integration covers this instant",
                "Sin datos para este instante",
            ),
        );
        return;
    };
    let k = row.strongest;
    d.num(
        1430.,
        195.,
        26.,
        FG,
        format!("#{:07} / {COUNT}", row.index + 1),
    );
    d.num(
        1430.,
        234.,
        21.,
        DIM,
        format!(
            "BIN {:06}    /    {:02}",
            row.index / 60,
            row.index % 60 + 1
        ),
    );
    d.line(1430., 268., 1854., 268., 1., GRID);
    for (j, (label, value)) in [
        (d.l("开始 UTC", "Start UTC", "Inicio UTC"), clock(row.start)),
        (
            d.l("积分时间", "Integration", "Integración"),
            format!("{:.6} s", (row.end - row.start) as f64 / 1e6),
        ),
        (d.l("最强通道", "Peak bin", "Pico"), format!("{k}")),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 303. + 44. * j as f32;
        d.txt(1430., y, 22., DIM, label);
        d.num(1640., y, 24., FG, value);
    }
    d.num(1430., 462., 35., MINT, format!("{:.6} MHz", freq(k)));
    d.num(1430., 508., 29., GOLD, format!("{:+.2} dB", row.power[k]));
    d.line(1430., 547., 1854., 547., 1., GRID);
    d.txt(
        1430.,
        582.,
        21.,
        DIM,
        d.l("局部峰 > 14 dB", "Peaks > 14 dB", "Picos > 14 dB"),
    );
    d.num(1788., 582., 23., FG, row.peaks.len());
    for (i, &j) in row.peaks.iter().take(4).enumerate() {
        let y = 631. + 39. * i as f32;
        d.num(1430., y, 22., FG, format!("{:.6} MHz", freq(j)));
        d.num(1712., y, 22., CH[0], format!("{:+.2} dB", row.power[j]));
    }
    d.txt(
        1430.,
        795.,
        18.,
        DIM,
        d.l(
            "功率谱录播   /   未校准绝对功率",
            "Power spectra   /   uncalibrated",
            "Potencia relativa sin calibrar",
        ),
    );
    let (lo, hi) = edges(full);
    d.num(954., 658., 20., DIM, format!("{lo:.4} - {hi:.4} MHz"));
    let top = (row.power[k] / 10.).ceil().max(3.) * 10.;
    let y = |v: f32| 798. - 111. * (v.max(-10.) + 10.) / (top + 10.);
    for v in [-10., 0., top] {
        d.line(X, y(v), X + WIDTH, y(v), 1., GRID);
        d.num(86., y(v), 19., DIM, format!("{v:.0}"));
    }
    let points = (0..N)
        .filter_map(|j| {
            let f = freq(j);
            (lo..hi)
                .contains(&f)
                .then(|| d.pt(X + WIDTH * ((f - lo) / (hi - lo)) as f32, y(row.power[j])))
        })
        .collect();
    d.trace(points, 1.6, MINT);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn utc_input() {
        assert_eq!(jump_time("00:01:01", DAY), Some(DAY + 61 * SECOND));
        assert_eq!(jump_time("2025-10-01T00:00:00.001Z", DAY), Some(1000));
        assert_eq!(jump_time("25:00:00", 0), None);
    }
    #[test]
    #[ignore = "set SBAND_ROOT to the local archive"]
    fn local_player_controls() {
        let ctx = Context::default();
        let mut app = crate::App::new(&ctx, vec![], logo());
        app.playing = false;
        app.shield = Some(Player::open(
            std::env::var("SBAND_ROOT").unwrap().into(),
            Some("2025-10-03T16:00:50.000Z".into()),
        ));
        let time = |a: &crate::App| a.shield.as_ref().unwrap().t;
        let index = |a: &crate::App| {
            a.shield
                .as_ref()
                .unwrap()
                .source
                .as_ref()
                .unwrap()
                .at(time(a))
                .map(|r| r.index)
        };
        assert_eq!(index(&app), None);
        for (key, expected) in [
            (Key::ArrowRight, "2025-10-03T16:01:31.037"),
            (Key::Home, "2025-10-01T07:55:49.964"),
        ] {
            crate::tests::press(&ctx, &mut app, key);
            assert_eq!(time(&app), timestamp(expected).unwrap());
        }
        assert_eq!(index(&app), Some(0));
        crate::tests::press(&ctx, &mut app, Key::T);
        app.shield.as_mut().unwrap().jump = Some("2025-10-12T00:27:15.526Z".into());
        crate::tests::press(&ctx, &mut app, Key::Enter);
        crate::tests::press(&ctx, &mut app, Key::L);
        assert_eq!(index(&app), Some(923040));
        crate::tests::press(&ctx, &mut app, Key::Home);
        crate::tests::press(&ctx, &mut app, Key::ArrowRight);
        assert_eq!(index(&app), Some(1));
        for key in [Key::Z, Key::S, Key::R, Key::End] {
            crate::tests::press(&ctx, &mut app, key);
        }
        let p = app.shield.as_ref().unwrap();
        assert!(p.full && p.looped && p.speed == 1);
        assert_eq!(index(&app), Some(COUNT - 1));
        crate::tests::press(&ctx, &mut app, Key::Space);
        assert!(app.playing);
        assert_eq!(index(&app), Some(0));
        let mut playing = true;
        let mut advance = |p: &mut Player, dt| {
            let _ = ctx.run_ui(RawInput::default(), |ui| {
                let d = Canvas::new(ui, 0);
                p.draw(ui, &d, &app.logo, &mut playing, dt);
            });
        };
        let p = app.shield.as_mut().unwrap();
        let start = p.t;
        advance(p, 0.75);
        assert_eq!(p.t, start + 1_500_000);
        p.t = p.source.as_ref().unwrap().end - 1_000_000;
        advance(p, 0.75);
        assert_eq!(p.t, start + 500_000);
        crate::tests::press(&ctx, &mut app, Key::Space);
        assert!(!app.playing);
    }
}
