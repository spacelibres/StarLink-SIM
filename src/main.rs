#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod atlas;
mod display;
mod export;
mod paint;
mod replay;
mod scene;
mod shield;
use eframe::egui::*;
use paint::*;
use starlink_sim::{Capture, Profile, load};
use std::{path::PathBuf, time::Instant};

struct App {
    shield: Option<shield::Player>,
    atlas: atlas::Atlas,
    captures: Vec<Capture>,
    logo: TextureHandle,
    lang: usize,
    cjk: bool,
    source: usize,
    eight: bool,
    bands: replay::Replay,
    ofdm: bool,
    allocation: usize,
    time: f64,
    playing: bool,
    pin: Option<usize>,
    last: Instant,
    hold: bool,
    rate: usize,
    screenshot: Option<String>,
    count: u32,
    fullscreen: bool,
}
fn arg(key: &str) -> Option<String> {
    std::env::args().skip_while(|v| v != key).nth(1)
}
fn flag(key: &str) -> bool {
    std::env::args().any(|v| v == key)
}
impl App {
    fn new(ctx: &Context, captures: Vec<Capture>, im: ColorImage) -> Self {
        let cjk = fonts(ctx);
        let lang = match arg("--lang").as_deref() {
            Some("es") => 2,
            Some("en") => 1,
            _ => usize::from(!cjk),
        };
        let source = arg("--source")
            .and_then(|v| {
                captures
                    .iter()
                    .position(|c| v == format!("{}", c.profile.spec().3))
            })
            .map_or(0, |i| i + 1);
        let eight = captures.len() == 2 && source == 0 && !flag("--video");
        let grid = flag("--doppler")
            || flag("--grid")
            || flag("--records")
            || flag("--beacon-project")
            || arg("--frame").is_some();
        let grid_source = source
            .checked_sub(1)
            .unwrap_or_else(|| captures.len().saturating_sub(1));
        let grid_frame = arg("--frame")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(1)
            .saturating_sub(1);
        let mut app = Self {
            shield: None,
            atlas: atlas::Atlas::new(grid, grid_source, grid_frame),
            bands: replay::Replay::new(&captures),
            eight,
            ofdm: flag("--ofdm") || eight,
            allocation: arg("--allocation")
                .and_then(|s| s.parse::<usize>().ok())
                .unwrap_or(1)
                .saturating_sub(1),
            captures,
            logo: ctx.load_texture("spacelibre", im, TextureOptions::LINEAR),
            lang,
            cjk,
            source,
            time: 0.,
            playing: !flag("--paused") && !flag("--shot"),
            pin: None,
            last: Instant::now(),
            hold: true,
            rate: 1,
            screenshot: arg("--shot"),
            count: 0,
            fullscreen: false,
        };
        app.time = arg("--time")
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|t| t.is_finite())
            .unwrap_or(if eight {
                1.8
            } else if source == 0 {
                0.
            } else {
                app.length() * 0.65
            })
            .clamp(0., app.length());
        app
    }
    fn raw(&self) -> Option<&Capture> {
        self.source.checked_sub(1).map(|i| &self.captures[i])
    }
    fn length(&self) -> f64 {
        if self.eight {
            replay::LENGTH
        } else {
            self.raw().map_or(scene::LENGTH, |c| c.duration_ms)
        }
    }
    fn switch(&mut self) {
        if self.eight {
            self.eight = false;
        } else {
            self.source = (self.source + 1) % (1 + self.captures.len());
            self.eight = self.source == 0 && self.captures.len() == 2;
        }
        self.ofdm = self.eight || self.source > 0;
        self.allocation = 0;
        self.pin = None;
        self.time = if self.eight {
            1.8
        } else if self.source == 0 {
            0.
        } else {
            self.length() * 0.65
        };
    }
    fn step(&mut self, forward: bool) {
        self.playing = false;
        self.time = if let Some(c) = self.raw() {
            let n = c.at(self.time);
            let idx = if forward {
                n % c.frames.len()
            } else {
                let before = c.at(self.time - 1e-7);
                if before == 0 {
                    c.frames.len() - 1
                } else {
                    before - 1
                }
            };
            c.frames[idx].time_ms
        } else {
            (self.time + if forward { 0.25 } else { -0.25 }).clamp(0., self.length())
        };
    }
    fn draw(&mut self, ui: &mut Ui) {
        let d = Canvas::new(ui, self.lang);
        d.block(0., 0., 1920., 1080., BG);
        let ctx = ui.ctx().clone();
        let click = |id: &str, x: f32, y: f32, w: f32, h: f32, tip: &str| {
            let resp = ui
                .interact(d.area(x, y, w, h), Id::unique(id), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            if resp.hovered() {
                d.block(x, y, w, h, rgb(0x273d58));
            }
            resp.on_hover_text(tip).clicked()
        };
        let key = |k| ctx.input(|i| i.key_pressed(k));
        if key(Key::F11) || key(Key::Escape) && self.fullscreen {
            self.fullscreen = !self.fullscreen;
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.fullscreen));
        }
        if let Some(player) = &mut self.shield {
            let now = Instant::now();
            let dt = now.duration_since(self.last).as_secs_f64();
            self.last = now;
            if player.draw(ui, &d, &self.logo, &mut self.playing, dt) {
                self.lang = (self.lang + 1) % 3;
                if self.lang == 0 && !self.cjk {
                    self.lang = 1
                }
                ctx.request_repaint();
            }
            self.finish_draw(&ctx);
            return;
        }
        if !self.captures.is_empty()
            && (key(Key::G)
                || !self.atlas.open
                    && click(
                        "open-grid",
                        1485.,
                        1034.,
                        286.,
                        42.,
                        d.l("打开帧格", "Open frame grid", "Abrir mapa"),
                    ))
        {
            if self.atlas.open {
                self.atlas.open = false;
                self.last = Instant::now();
            } else {
                let (index, t) = if self.eight {
                    let lane = self.pin.unwrap_or((self.time / 2.) as usize % 8);
                    (lane % 2, replay::cursor(&self.captures, lane, self.time).1)
                } else {
                    (self.source.saturating_sub(1), self.time)
                };
                let c = &self.captures[index];
                let frame = c
                    .atlas()
                    .take_while(|f| f.time_ms <= t)
                    .count()
                    .saturating_sub(1);
                self.atlas = atlas::Atlas::new(true, index, frame);
                self.playing = false;
            }
        }
        if self.atlas.open {
            self.atlas_view(ui, &d);
            self.finish_draw(&ctx);
            return;
        }
        if key(Key::Space)
            || click(
                "play",
                1728.,
                10.,
                176.,
                49.,
                d.l(
                    "播放 / 暂停   Space",
                    "Play / pause   Space",
                    "Reproducir / pausar   Space",
                ),
            )
        {
            self.last = Instant::now();
            self.playing = !self.playing
        }
        if key(Key::L)
            || click(
                "language",
                1610.,
                10.,
                104.,
                49.,
                "中文  /  English  /  Español   [L]",
            )
        {
            self.lang = (self.lang + 1) % 3;
            if self.lang == 0 && !self.cjk {
                self.lang = 1
            }
        }
        if key(Key::M)
            || click(
                "mode",
                1160.,
                10.,
                213.,
                49.,
                d.l(
                    "切换视频仿真与原始 IQ 录波   M",
                    "Switch simulation / raw IQ   M",
                    "Cambiar simulación / IQ   M",
                ),
            )
        {
            self.switch()
        }
        if key(Key::O)
            || click(
                "ofdm",
                1748.,
                91.,
                138.,
                40.,
                d.l("切换广播和 OFDM", "State / OFDM", "Datos / OFDM"),
            )
        {
            self.ofdm = !self.ofdm;
        }
        if key(Key::P)
            || click(
                "hold",
                1062.,
                85.,
                177.,
                43.,
                d.l(
                    "切换峰值保持   P",
                    "Toggle peak hold   P",
                    "Retener picos   P",
                ),
            )
        {
            self.hold = !self.hold
        }
        if key(Key::R)
            || click(
                "rotate",
                1634.,
                87.,
                105.,
                49.,
                d.l(
                    "恢复轮显   R",
                    "Resume rotation   R",
                    "Reanudar rotación   R",
                ),
            )
        {
            self.pin = None
        }
        if key(Key::ArrowRight) {
            self.step(true)
        } else if key(Key::ArrowLeft) {
            self.step(false)
        }
        if key(Key::Home) {
            self.time = 0.;
        }
        if key(Key::S)
            || click(
                "rate",
                1330.,
                1035.,
                139.,
                40.,
                d.l("切换速度   S", "Playback speed   S", "Velocidad   S"),
            )
        {
            self.rate = (self.rate + 1) % 4;
        }
        if self.source == 0 {
            for (k, keycode) in [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
                Key::Num8,
            ]
            .iter()
            .enumerate()
            {
                if key(*keycode) {
                    self.pin = Some(k)
                }
            }
        }
        let elapsed = self.last.elapsed().as_secs_f64();
        self.last = Instant::now();
        let speed = [0.5, 1., 2., 4.][self.rate];
        if self.playing {
            self.time = (self.time + elapsed * speed) % self.length();
        }
        let seek = ui
            .interact(
                d.area(16., 1010., 1888., 25.),
                Id::unique("seek"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        if (seek.clicked() || seek.dragged())
            && let Some(p) = seek.interact_pointer_pos()
        {
            self.time =
                (((p.x - d.rect.left()) / d.sx - 16.) as f64 / 1888.).clamp(0., 1.) * self.length();
            self.playing = false;
        }
        let mut hover = None;
        for j in 0..8 {
            let resp = ui
                .interact(
                    d.area(16., 404. + 76. * j as f32, 1308., 73.),
                    Id::unique(("row", j)),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            if resp.hovered() {
                hover = Some(j)
            }
            if resp.clicked() {
                if let Some(c) = self.raw() {
                    let n = c.at(self.time);
                    let idx = n.saturating_sub(8) + j;
                    if idx < n {
                        self.time = c.frames[idx].time_ms;
                        self.playing = false;
                    }
                } else {
                    self.pin = if self.pin == Some(j) { None } else { Some(j) };
                }
            }
        }
        let t = self.time;
        let rows = display::rows(
            &self.captures,
            self.source.checked_sub(1).map(|i| &self.captures[i]),
            t,
            self.eight.then_some(&self.bands),
        );
        let selected = if let Some(c) = self.raw() {
            c.at(t).saturating_sub(1)
        } else {
            self.pin.unwrap_or_else(|| {
                if self.eight {
                    (t / 2.) as usize % 8
                } else {
                    scene::selected(t)
                }
            })
        };
        let row = rows.iter().find(|r| r.idx == selected);
        if self.ofdm
            && let Some(f) = row.and_then(|r| r.f)
        {
            let n = f.ofdm.allocations.len();
            self.allocation = self.allocation.min(n - 1);
            if key(Key::ArrowDown) {
                self.allocation = (self.allocation + 1) % n
            }
            if key(Key::ArrowUp) {
                self.allocation = (self.allocation + n - 1) % n
            }
            for j in 0..n {
                if click(
                    &format!("alloc{j}"),
                    1362.,
                    536. + 46. * j as f32,
                    524.,
                    42.,
                    "I / Q",
                ) {
                    self.allocation = j;
                    self.playing = false;
                    if self.eight {
                        self.pin = Some(selected)
                    }
                }
            }
        }
        let c = self.raw();
        let size = 54. * d.scale;
        d.p.image(
            self.logo.id(),
            Rect::from_center_size(d.pt(45., 34.), vec2(size, size)),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Ink::WHITE,
        );
        d.txt(
            84.,
            34.,
            if d.lang == 0 { 36. } else { 30. },
            FG,
            d.l("宽带下行监测", "Downlink monitor", "Monitor de enlace"),
        );
        if let Some(raw) = c {
            d.num(
                395.,
                35.,
                24.,
                FG,
                format!(
                    "IQ   /   {} MS/s   /   {:.3} ms",
                    raw.profile.spec().3,
                    raw.duration_ms
                ),
            );
            d.num(963., 35., 21., MINT, "SHA-256 OK");
        } else if self.eight {
            d.num(395., 35., 22., FG, "IQ   /   250 + 480 MS/s");
            d.txt(
                765.,
                35.,
                21.,
                GOLD,
                d.l(
                    "两份录波复用，非同步",
                    "2 sources · unsynced",
                    "2 fuentes sin sincronía",
                ),
            );
        } else {
            d.num(395., 35., 24., FG, "IW 48DR  /  J11");
            d.line(620., 17., 620., 52., 1.5, GRID);
            d.num(654., 35., 23., FG, "2 GHz  /  1228.8 MHz  /  2.4576 GS/s");
        }
        d.block(1160., 10., 213., 49., rgb(0x253953));
        let mode = c.map_or_else(
            || {
                if self.eight {
                    d.l("八路复用", "8 IQ views", "8 vistas IQ")
                } else {
                    d.l("视频仿真", "Simulation", "Simulación")
                }
                .to_owned()
            },
            |c| format!("IQ  {} M", c.profile.spec().3),
        );
        d.mid(
            1250.,
            35.,
            22.,
            if self.eight || c.is_some() {
                MINT
            } else {
                GOLD
            },
            mode,
        );
        d.line(1340., 27., 1348., 35., 2., DIM);
        d.line(1348., 35., 1340., 43., 2., DIM);
        d.txt(
            1397.,
            35.,
            20.,
            DIM,
            if c.is_some() {
                d.l("帧", "Frame", "Trama")
            } else {
                d.l("当前帧", "Current", "Actual")
            },
        );
        d.num(
            1500.,
            35.,
            24.,
            MINT,
            if let Some(c) = c {
                format!("{}/{}", c.at(t), c.frames.len())
            } else if self.eight {
                format!("{} / 8", rows.iter().filter(|r| r.current).count())
            } else {
                format!("{} / 8", scene::active(t).len())
            },
        );
        d.line(1605., 17., 1605., 52., 1.2, GRID);
        d.mid(1663., 35., 21., FG, ["中文", "EN", "ES"][self.lang]);
        d.block(
            1728.,
            10.,
            176.,
            49.,
            if self.playing {
                rgb(0x16504c)
            } else {
                rgb(0x58432a)
            },
        );
        let pc = if self.playing { MINT } else { GOLD };
        if self.playing {
            for x in [1754., 1762.] {
                d.block(x, 26., 4., 17., pc)
            }
        } else {
            d.p.add(Shape::convex_polygon(
                vec![d.pt(1753., 25.), d.pt(1769., 34.), d.pt(1753., 43.)],
                pc,
                Stroke::NONE,
            ));
        }
        d.mid(
            1831.,
            35.,
            21.,
            pc,
            if self.playing {
                d.l("回放中", "Playing", "Activo")
            } else {
                d.l("已暂停", "Paused", "Pausa")
            },
        );
        display::spectrum(
            &d,
            c,
            t,
            self.hold,
            self.eight.then_some((&self.bands, &self.captures)),
        );
        display::table(
            &d,
            c,
            &rows,
            selected,
            hover,
            self.eight,
            self.ofdm.then_some(self.allocation),
        );
        display::detail(
            &d,
            row,
            c.is_some() || self.eight,
            c.is_none().then_some(self.pin.is_some()),
            t,
            self.ofdm.then_some(self.allocation),
        );
        let cursor = 16. + 1888. * (self.time / self.length()) as f32;
        d.line(16., 1022., 1904., 1022., 3., GRID);
        d.line(16., 1022., cursor, 1022., 3., PRIMARY);
        d.p.circle_filled(
            d.pt(cursor, 1022.),
            if seek.hovered() { 7. } else { 4.5 } * d.scale,
            MINT,
        );
        let y = 1054.;
        if let Some(c) = c {
            d.txt(
                37.,
                y,
                20.,
                DIM,
                d.l("频谱快照", "FFT window", "Ventana FFT"),
            );
            d.num(
                208.,
                y,
                22.,
                FG,
                format!("{} / {}", c.index(t) + 1, c.power.len()),
            );
            d.txt(450., y, 20., DIM, d.l("有效广播", "Decoded", "Válidas"));
            d.num(595., y, 23., MINT, c.frames.len());
            d.txt(
                705.,
                y,
                20.,
                DIM,
                d.l("未通过窗口", "Rejected windows", "Ventanas fallidas"),
            );
            d.num(923., y, 22., FG, c.rejected.len());
            d.num(1040., y, 20., DIM, "PL 1024");
        } else if self.eight {
            let frames = self.captures.iter().flat_map(|c| &c.frames);
            let n = frames.clone().count();
            let (passed, total) = frames
                .flat_map(|f| &f.ofdm.allocations)
                .fold((0, 0), |(p, n), a| (p + a.passed(), n + a.words));
            d.txt(
                35.,
                y,
                21.,
                DIM,
                d.l("原始帧", "Source frames", "Tramas fuente"),
            );
            d.num(219., y, 23., FG, n);
            d.num(305., y, 22., MINT, format!("H2 FEC   {passed} / {total}"));
            d.txt(
                665.,
                y,
                21.,
                DIM,
                d.l(
                    "所选通道源时刻",
                    "Selected source time",
                    "Tiempo de la fuente",
                ),
            );
            let (_, ms) = replay::cursor(&self.captures, selected, t);
            d.num(937., y, 22., FG, format!("{ms:.6} ms"));
        } else {
            let [snap, pairs, broadcast] = scene::counters(t);
            for (x, title, v) in [
                (36., d.l("频谱快照", "Snapshots", "Espectros"), snap),
                (268., d.l("星座配对", "I/Q pairs", "Pares IQ"), pairs),
                (500., d.l("有效广播", "Broadcasts", "Mensajes"), broadcast),
                (739., d.l("漏读", "Missed", "Perdidos"), 0),
                (925., d.l("拒收", "Rejected", "Rechazos"), 0),
            ] {
                d.txt(x, y, 20., DIM, title);
                d.num(x + 124., y, 22., if x == 500. { MINT } else { FG }, v)
            }
            d.num(1110., y, 20., DIM, "PL 1024");
            d.txt(1225., y, 19., GOLD, d.l("仿真值", "Sim.", "Sim."));
        }
        d.mid(
            1397.,
            y,
            20.,
            MINT,
            if self.eight || c.is_some() {
                format!("{speed} ms/s")
            } else {
                format!("{speed}×")
            },
        );
        if !self.captures.is_empty() {
            d.block(1485., 1034., 286., 42., PANEL);
            d.mid(
                1628.,
                1054.,
                20.,
                MINT,
                d.l("逐帧帧格图   [G]", "Frame grid   [G]", "Mapa de trama  [G]"),
            );
        } else {
            d.txt(
                1497.,
                1054.,
                19.,
                GOLD,
                d.l("缺少录波", "Missing IQ", "Falta IQ"),
            )
        }
        d.num(1798., y, 19., DIM, concat!("v", env!("CARGO_PKG_VERSION")));
        self.finish_draw(&ctx);
    }
    fn finish_draw(&mut self, ctx: &Context) {
        self.count += 1;
        if self.count >= 6
            && let Some(path) = self.screenshot.take()
        {
            let c = ctx.clone();
            ctx.request_screenshot(move |im| {
                let file = std::fs::File::create(path).unwrap();
                let mut enc = png::Encoder::new(file, im.width() as u32, im.height() as u32);
                enc.set_color(png::ColorType::Rgba);
                let bytes: Vec<u8> = im.pixels.iter().flat_map(|p| p.to_array()).collect();
                enc.write_header()
                    .unwrap()
                    .write_image_data(&bytes)
                    .unwrap();
                c.send_viewport_cmd(ViewportCommand::Close);
            });
        }
        if self.playing || self.count < 12 {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
    }
}
impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.draw(ui);
    }
}
fn rf_setting() -> anyhow::Result<Option<(Profile, f64)>> {
    if !flag("--rf-hz") {
        return Ok(None);
    }
    let hz = arg("--rf-hz")
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0. && *v <= 1e12)
        .ok_or_else(|| anyhow::anyhow!("invalid --rf-hz"))?;
    let profile = match arg("--source").as_deref() {
        Some("480") => Profile::Legacy,
        Some("250") => Profile::Ut,
        _ => anyhow::bail!("--rf-hz requires --source 250 or 480"),
    };
    Ok(Some((profile, hz)))
}
fn main() -> anyhow::Result<()> {
    let rf = rf_setting()?;
    let exe = std::env::current_exe()?;
    let sidecar = exe.with_file_name("starshield.path");
    if flag("--starshield") || (std::env::args().len() == 1 && sidecar.is_file()) {
        let root = if flag("--starshield") {
            PathBuf::from(
                arg("--starshield").ok_or_else(|| anyhow::anyhow!("--starshield <folder>"))?,
            )
        } else {
            exe.parent().unwrap().join(
                std::fs::read_to_string(sidecar)?
                    .trim()
                    .trim_start_matches('\u{feff}'),
            )
        };
        return desktop(vec![], Some(shield::Player::open(root, arg("--utc"))));
    }
    let dir = arg("--data").map(PathBuf::from).unwrap_or_else(|| {
        let local = exe.parent().unwrap().join("data");
        if local.is_dir() {
            local
        } else {
            PathBuf::from("data")
        }
    });
    let mut captures = vec![];
    let project = arg("--beacon-project").map(PathBuf::from);
    anyhow::ensure!(
        !flag("--beacon-project") || project.is_some(),
        "--beacon-project needs a path"
    );
    if let Some(ref folder) = project {
        anyhow::ensure!(
            !flag("--rebuild"),
            "external replay always decodes from source without writing cache"
        );
        captures.push(starlink_sim::beacon::load(&dir, folder)?);
    } else {
        for profile in [Profile::Ut, Profile::Legacy] {
            if !dir.join(profile.spec().0).exists() {
                continue;
            }
            let c = load(&dir, profile, flag("--rebuild"))?;
            println!(
                "{profile:?} {} frames, {} FFT windows",
                c.frames.len(),
                c.power.len()
            );
            captures.push(c);
        }
    }
    if let Some((source, _)) = rf {
        anyhow::ensure!(
            captures.iter().any(|c| c.profile == source),
            "RF source missing"
        );
    }
    if let Some(path) = arg("--atlas") {
        export::export(std::path::Path::new(&path), &captures)?;
        if !flag("--report") {
            return Ok(());
        }
    }
    if let Some(path) = arg("--report") {
        anyhow::ensure!(!captures.is_empty(), "no verified IQ");
        let series=captures.iter().map(|c|{
            let (name,hash,_,rate)=c.profile.spec();
            serde_json::json!({
             "file":name,"sha256":hash,"rate_Msps":rate,"duration_ms":c.duration_ms,
             "fft_windows":c.spectra.len(),"window_length":starlink_sim::N,
             "power_reference":if c.profile==Profile::Ut{"CI16 / 32768"}else{"complex amplitude 1"},
             "accepted":c.frames.len(),"failed_candidates":c.rejected,
             "states":c.frames,"edge":c.edge,
             "doppler_arc":starlink_sim::doppler::arc_check(c,false),
             "m28_arc":starlink_sim::doppler::arc_check(c,true),
             "atlas":c.atlas().enumerate().map(|(i,f)|serde_json::json!({"label":atlas::title(c.profile,i),"gps":f.gps,"observed":f.grid.observed,"reference_prediction":starlink_sim::doppler::predict(f,c.rf(rf))})).collect::<Vec<_>>()
            })
        }).collect::<Vec<_>>();
        let report = serde_json::json!({"version":env!("CARGO_PKG_VERSION"),
            "scope":"Replay counts include only the loaded IQ captures. m28_history is a separate archived projection.",
            "verified_csv":project.as_ref().map(|_|serde_json::json!({"name":starlink_sim::beacon::CSV,"sha256":starlink_sim::beacon::CSV_SHA256,"pairs":starlink_sim::beacon::COUNT,"precision":"complex64","additional_captures":0})),
            "m28_history":starlink_sim::m28::history(),
            "m28_note":"C and T independently group 5-byte fields and 2-byte labels, in first-observed order. Only whole segments qualify. Descriptors are bitwise rereads. next_header_gap is the next scanned start minus the current start within one record. Split trials compare metadata before width checks. Qin gap_histogram [bytes,count], gap_exceptions [frame,start,bytes]. History histogram [C,T,bytes,count], lag_equal [lag,equal,pairs], m28_equal [L source,L target,equal], Qin links [source,target,counter step]. No user or terminal association. Null terminal count means unknown. The separate SID test applies only to 60-bit broadcast descriptors.",
            "doppler_note":"Stationary Code 5 ground reference, h=0 m, first-order ECEF. CFO includes frequency errors. H3 centers within 1 mm are candidates only. Arc checks exclude incomplete bodies and remove a fitted constant and linear drift. No terminal fix.",
            "grid":{"body":"slots 2..301 inclusive, k=-512..511, 1004 data positions per slot",
            "geometry":"r=1004*(s-2)+q, first and last inclusive, stop exclusive",
            "gain":"one complex least-squares gain per frame from 228 reencoded H1 resources",
            "edge":"separate from replay counts, Legacy leading PSS incomplete, UT last body truncated",
            "signal_ends":"Legacy onset by Eq. 17, nu=[0.01,0.02,0.04], fixed point (1+i)/sqrt(2)",
            "periodic":"UT E067 signed period 60, independent phase test before refinement",
            "iq":"v9.bin interleaved little-endian f32 I/Q, states in order followed by edge, observed pairs each"},
            "virtual_lanes":if captures.len()==2 {(0..8).map(|i|{
                let(c,ms)=replay::cursor(&captures,i,0.);
                serde_json::json!({"lane":i+1,"source":c.profile.spec().0,"offset_ms":ms,"period_ms":c.duration_ms})
            }).collect::<Vec<_>>()}else{vec![]},
            "broadcast":{"offsets":"bytes from M5 start, stop exclusive; bit ranges relative to each record LSB first","unmapped":"unassigned bit ranges, not a measure of semantic understanding","fine_candidate":"unconfirmed in 56-bit legacy units","footer":"60-bit format only, high bit meaning unresolved"},
            "ofdm":{"table_sha256":starlink_sim::ofdm::TABLE_SHA,"graph_sha256":starlink_sim::ofdm::GRAPH_SHA,
            "intervals":"non-pilot resources, zero-based [start,stop)",
            "tail_db_re_h1":"mean equalized power in unmapped suffix relative to mean H1 MCS5 power, dB",
            "fec":"zero syndrome only, not application data validation",
            "layout":"Offsets in PN15-normalized systematic bytes per allocation. Zero-based, stop exclusive. Null zero_tail means no verified closure. No child contents.",
            "negative_hits":"H2 wrong phase or omitted PN15 directory or closure hits",
            "codeword_sha256":"transmitted bits packed LSB first per byte",
            "shifted_failed":"unsatisfied rows after rotating final decisions left one bit",
            "nearest_rms":"RMS distance to nearest ideal point, decision directed"},"xyz":"ECEF m","velocity":"ECEF m/s",
            "geo":"WGS84 lat deg, lon deg, ellipsoidal height km","gps":"GPS seconds",
            "ground":"candidate lat deg, lon deg","time_ms":"PSS time from start of file","captures":series});
        serde_json::to_writer_pretty(std::fs::File::create_new(path)?, &report)?;
        return Ok(());
    }
    if flag("--rebuild") {
        anyhow::ensure!(!captures.is_empty(), "missing IQ files");
        return Ok(());
    }
    if let Some(rate) = arg("--source") {
        anyhow::ensure!(
            captures
                .iter()
                .any(|c| rate == format!("{}", c.profile.spec().3)),
            "requested IQ capture missing"
        );
    }
    if flag("--doppler") || flag("--grid") || flag("--records") || flag("--frame") {
        let c = captures
            .iter()
            .rev()
            .find(|c| arg("--source").is_none_or(|s| s == c.profile.spec().3.to_string()))
            .ok_or_else(|| anyhow::anyhow!("grid requires IQ"))?;
        if flag("--frame") {
            anyhow::ensure!(
                arg("--frame")
                    .and_then(|s| s.parse::<usize>().ok())
                    .is_some_and(|n| (1..=c.atlas().count()).contains(&n)),
                "invalid 1-based frame"
            )
        }
    }
    desktop(captures, None)
}
fn desktop(captures: Vec<Capture>, shield: Option<shield::Player>) -> anyhow::Result<()> {
    let im = logo();
    let width = arg("--width")
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(1440.);
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([width, width * 0.5625])
            .with_min_inner_size([960., 540.])
            .with_icon(IconData {
                rgba: im
                    .pixels
                    .iter()
                    .flat_map(|p| p.to_srgba_unmultiplied())
                    .collect(),
                width: 256,
                height: 256,
            }),
        ..Default::default()
    };
    eframe::run_native(
        concat!(
            "spacelibre   /   Starlink Sim   v",
            env!("CARGO_PKG_VERSION")
        ),
        opts,
        Box::new(move |cc| {
            let initial = std::env::args().len() == 1 && captures.len() == 2;
            let mut app = App::new(&cc.egui_ctx, captures, im);
            app.shield = shield;
            if initial {
                app.atlas = atlas::Atlas::new(true, 1, 2);
                app.playing = false;
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn press(ctx: &Context, app: &mut App, key: Key) {
        let events = [true, false].map(|pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
        let input = RawInput {
            events: events.to_vec(),
            ..Default::default()
        };
        let _ = ctx.run_ui(input, |ui| app.draw(ui));
    }
    #[test]
    fn keyboard() {
        let ctx = Context::default();
        let mut app = App::new(&ctx, vec![], logo());
        let lang = app.lang;
        press(&ctx, &mut app, Key::Space);
        assert!(!app.playing);
        press(&ctx, &mut app, Key::Home);
        press(&ctx, &mut app, Key::ArrowRight);
        assert_eq!(app.time, 0.25);
        press(&ctx, &mut app, Key::Num6);
        assert_eq!(app.pin, Some(5));
        press(&ctx, &mut app, Key::R);
        assert!(app.pin.is_none());
        press(&ctx, &mut app, Key::P);
        assert!(!app.hold);
        press(&ctx, &mut app, Key::L);
        assert_ne!(app.lang, lang);
        press(&ctx, &mut app, Key::S);
        assert_eq!(app.rate, 2);
    }
    #[test]
    #[ignore = "requires UT IQ file"]
    fn playback() {
        let ctx = Context::default();
        let c = load(std::path::Path::new("data"), Profile::Ut, false).unwrap();
        let mut app = App::new(&ctx, vec![c], logo());
        press(&ctx, &mut app, Key::M);
        assert_eq!(app.source, 1);
        press(&ctx, &mut app, Key::Home);
        press(&ctx, &mut app, Key::ArrowRight);
        assert_eq!(app.time, app.captures[0].frames[0].time_ms);
        assert!((app.time - 0.5).abs() < 0.00001);
        press(&ctx, &mut app, Key::ArrowLeft);
        assert_eq!(app.raw().unwrap().at(app.time), 9);
        press(&ctx, &mut app, Key::M);
        assert_eq!(app.source, 0);
    }

    #[test]
    #[ignore = "requires both source files"]
    fn eight_lane_replay() {
        let ctx = Context::default();
        let cs = [Profile::Ut, Profile::Legacy]
            .map(|p| load(std::path::Path::new("data"), p, false).unwrap());
        let mut app = App::new(&ctx, Vec::from(cs), logo());
        assert!(app.eight && app.ofdm);
        press(&ctx, &mut app, Key::Space);
        press(&ctx, &mut app, Key::Home);
        press(&ctx, &mut app, Key::Num1);
        for j in 0..=500 {
            let t = j as f64 / 10.;
            let rows = display::rows(&app.captures, None, t, Some(&app.bands));
            let (bands, peak) = app.bands.spectrum(&app.captures, t);
            assert_eq!(bands.len(), 2048);
            assert_eq!(rows.len(), 8);
            for (i, row) in rows.iter().enumerate() {
                let c = &app.captures[i % 2];
                let ms = (t + (i / 2) as f64 * c.duration_ms * 0.25) % c.duration_ms;
                let f = c.frames.iter().rev().find(|f| f.time_ms <= ms);
                assert_eq!(row.f.map(|f| &f.gps), f.map(|f| &f.gps));
                let bin = &bands[i * 256..(i + 1) * 256];
                assert!(bin.iter().zip(&peak[i * 256..]).all(|(b, p)| p >= b));
                let power = starlink_sim::db(bin.iter().map(|z| 10f64.powf(*z as f64 / 10.)).sum());
                assert!((row.power - power).abs() < 1e-4);
                assert!(row.power <= 0.);
            }
        }
        press(&ctx, &mut app, Key::G);
        assert!(app.atlas.open);
        for key in [
            Key::M,
            Key::Home,
            Key::ArrowRight,
            Key::ArrowDown,
            Key::CloseBracket,
            Key::Z,
            Key::D,
            Key::End,
            Key::M,
            Key::End,
        ] {
            press(&ctx, &mut app, key);
        }
        press(&ctx, &mut app, Key::G);
        assert!(!app.atlas.open);
        app.time = 1.;
        press(&ctx, &mut app, Key::ArrowDown);
        assert_eq!(app.allocation, 1);
        press(&ctx, &mut app, Key::O);
        assert!(!app.ofdm);
        for (source, eight) in [(0, false), (1, false), (2, false), (0, true)] {
            press(&ctx, &mut app, Key::M);
            assert_eq!((app.source, app.eight), (source, eight));
        }
    }
}
