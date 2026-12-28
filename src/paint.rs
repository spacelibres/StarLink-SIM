use eframe::egui::*;

pub type Ink = Color32;
pub const fn rgb(n: u32) -> Ink {
    Ink::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
pub const BG: Ink = rgb(0x0d211d);
pub const PANEL: Ink = rgb(0x193b35);
pub const GRID: Ink = rgb(0x41675f);
pub const PLOT: Ink = rgb(0x102e29);
pub const FG: Ink = rgb(0xf1f9f7);
pub const DIM: Ink = rgb(0xc9d8d5);
pub const MINT: Ink = rgb(0x89f5d9);
pub const GOLD: Ink = rgb(0xf7da64);
pub const PRIMARY: Ink = rgb(0x12d6b0);
pub const CH: [Ink; 8] = [
    rgb(0x93eeff),
    rgb(0xd4ceff),
    rgb(0x8bf0b7),
    GOLD,
    rgb(0xa5cbff),
    rgb(0xffb2ca),
    rgb(0xf4f7a0),
    rgb(0x99f4eb),
];
pub fn fonts(ctx: &Context) -> bool {
    let mut f = FontDefinitions::default();
    let mut cjk = false;
    for (key, paths) in [
        (
            "ui",
            vec![
                "C:/Windows/Fonts/arialbd.ttf",
                "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
                "/usr/share/fonts/truetype/liberation2/LiberationSans-Bold.ttf",
            ],
        ),
        (
            "num",
            vec![
                "C:/Windows/Fonts/consolab.ttf",
                "/Library/Fonts/Consolas Bold.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
            ],
        ),
        (
            "zh",
            vec![
                "C:/Windows/Fonts/msyhbd.ttc",
                "/System/Library/Fonts/PingFang.ttc",
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
                "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc",
            ],
        ),
        (
            "ko",
            vec![
                "C:/Windows/Fonts/malgunbd.ttf",
                "/System/Library/Fonts/AppleSDGothicNeo.ttc",
                "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            ],
        ),
        (
            "ja",
            vec![
                "C:/Windows/Fonts/YuGothB.ttc",
                "/System/Library/Fonts/ヒラギノ角ゴシック W6.ttc",
            ],
        ),
        (
            "hi",
            vec![
                "C:/Windows/Fonts/Nirmala.ttc",
                "/System/Library/Fonts/Supplemental/Devanagari Sangam MN.ttc",
                "/usr/share/fonts/truetype/noto/NotoSansDevanagari-Regular.ttf",
            ],
        ),
        (
            "th",
            vec![
                "C:/Windows/Fonts/LeelawUI.ttf",
                "/System/Library/Fonts/Supplemental/Thonburi.ttc",
                "/usr/share/fonts/truetype/noto/NotoSansThai-Regular.ttf",
            ],
        ),
        (
            "ar",
            vec![
                "C:/Windows/Fonts/tahoma.ttf",
                "/System/Library/Fonts/GeezaPro.ttc",
                "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
            ],
        ),
        (
            "he",
            vec![
                "C:/Windows/Fonts/arial.ttf",
                "/System/Library/Fonts/Supplemental/Arial Hebrew.ttc",
                "/usr/share/fonts/truetype/noto/NotoSansHebrew-Regular.ttf",
            ],
        ),
    ] {
        if let Some(bytes) = paths.iter().find_map(|path| std::fs::read(path).ok()) {
            f.font_data
                .insert(key.into(), FontData::from_owned(bytes).into());
            if !matches!(key, "ui" | "num") {
                cjk |= key == "zh";
                for names in f.families.values_mut() {
                    names.push(key.into())
                }
            } else {
                f.families
                    .get_mut(&if key == "ui" {
                        FontFamily::Proportional
                    } else {
                        FontFamily::Monospace
                    })
                    .unwrap()
                    .insert(0, key.into());
            }
        }
    }
    ctx.set_fonts(f);
    cjk
}
pub fn logo() -> ColorImage {
    let svg = include_str!("../assets/icon-primary.svg")
        .replace("#002044", "#CE43EF")
        .replace("#007bff", "#12D6B0");
    let tree = resvg::usvg::Tree::from_str(&svg, &Default::default()).unwrap();
    let mut pix = resvg::tiny_skia::Pixmap::new(256, 256).unwrap();
    resvg::render(&tree, Default::default(), &mut pix.as_mut());
    ColorImage::from_rgba_premultiplied([256, 256], pix.data())
}
pub struct Canvas {
    pub p: Painter,
    pub rect: Rect,
    pub sx: f32,
    pub sy: f32,
    pub scale: f32,
    pub lang: usize,
}
impl Canvas {
    pub fn new(ui: &Ui, lang: usize) -> Self {
        let rect = ui.max_rect();
        let sx = rect.width() / 1920.;
        let sy = rect.height() / 1080.;
        Self {
            p: ui.painter().clone(),
            rect,
            sx,
            sy,
            scale: sx.min(sy),
            lang,
        }
    }
    pub fn tr(&self, key: &'static str) -> &'static str {
        crate::i18n::text(self.lang, key)
    }
    pub fn pt(&self, x: f32, y: f32) -> Pos2 {
        self.rect.min + vec2(x * self.sx, y * self.sy)
    }
    pub fn area(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_max(self.pt(x, y), self.pt(x + w, y + h))
    }
    pub fn block(&self, x: f32, y: f32, w: f32, h: f32, c: Ink) {
        self.p.rect_filled(self.area(x, y, w, h), 0, c);
    }
    pub fn line(&self, x: f32, y: f32, u: f32, v: f32, w: f32, c: Ink) {
        self.p.line_segment(
            [self.pt(x, y), self.pt(u, v)],
            Stroke::new((w * self.scale).max(0.85), c),
        );
    }
    // Shape RTL text separately from Latin units and numbers. egui otherwise
    // applies the first script's direction to the entire glyph run (e.g. 256).
    fn label(&self, at: Pos2, align: Align2, font: FontId, c: Ink, t: impl ToString) {
        let text = t.to_string();
        let rtl = |ch: char| matches!(ch, '\u{0590}'..='\u{08ff}' | '\u{200c}' | '\u{200d}');
        if !text.chars().any(rtl) {
            self.p.text(at, align, text, font, c);
            return;
        }
        let mut parts = vec![];
        let mut offset = 0;
        let mut dir = false;
        for (i, ch) in text.char_indices() {
            if rtl(ch) != dir && !ch.is_whitespace() {
                let mut end = i;
                if dir {
                    end = offset + text[offset..i].trim_end().len()
                }
                if end > offset {
                    parts.push(&text[offset..end])
                }
                offset = end;
                dir = !dir;
            }
        }
        parts.push(&text[offset..]);
        let runs = parts
            .into_iter()
            .map(|s| self.p.layout_no_wrap(s.to_owned(), font.clone(), c))
            .collect::<Vec<_>>();
        let mut x = at.x;
        if align == Align2::CENTER_CENTER {
            x -= runs.iter().map(|g| g.size().x).sum::<f32>() / 2.
        }
        for g in runs {
            let p = pos2(x, at.y - g.size().y / 2.);
            x += g.size().x;
            self.p.galley(p, g, c)
        }
    }
    pub fn txt(&self, x: f32, y: f32, s: f32, c: Ink, t: impl ToString) {
        self.label(
            self.pt(x, y),
            Align2::LEFT_CENTER,
            FontId::proportional(s * self.scale),
            c,
            t,
        )
    }
    pub fn num(&self, x: f32, y: f32, s: f32, c: Ink, t: impl ToString) {
        self.label(
            self.pt(x, y),
            Align2::LEFT_CENTER,
            FontId::monospace(s * self.scale),
            c,
            t,
        )
    }
    pub fn mid(&self, x: f32, y: f32, s: f32, c: Ink, t: impl ToString) {
        self.label(
            self.pt(x, y),
            Align2::CENTER_CENTER,
            FontId::proportional(s * self.scale),
            c,
            t,
        )
    }
    pub fn trace(&self, points: Vec<Pos2>, w: f32, c: Ink) {
        self.p.add(Shape::line(
            points,
            Stroke::new((w * self.scale).max(1.), c),
        ));
    }
    pub fn scatter(&self, x: f32, y: f32, big: bool, points: Option<&[[f32; 2]]>, color: Ink) {
        let (w, h, dx) = if big {
            (526., 176., 57.)
        } else {
            (132., 62., 20.)
        };
        let (cx, cy) = (x + w / 2., y + h / 2.);
        self.block(x, y, w, h, PLOT);
        if big {
            for i in [-2., -1., 1., 2.] {
                self.line(cx + i * dx, y, cx + i * dx, y + h, 1.3, GRID);
            }
            for j in [y + 8., y + h - 8.] {
                self.line(x, j, x + w, j, 1.1, GRID);
            }
            for (u, v, t) in [
                (cx + 10., y + 17., "Q"),
                (x + w - 19., cy - 17., "I"),
                (cx - dx - 12., cy + 52., "-1"),
                (cx + dx - 6., cy + 52., "1"),
            ] {
                self.num(u, v, 20., DIM, t);
            }
        }
        self.line(cx, y, cx, y + h, 1.4, GRID);
        self.line(x, cy, x + w, cy, 1.4, rgb(0x82a99f));
        if let Some(f) = points {
            let p = self.p.with_clip_rect(self.area(x, y, w, h));
            for [a, b] in f {
                p.circle_filled(
                    self.pt(cx + a * dx, cy - b * dx),
                    if big {
                        1.65 * self.scale
                    } else {
                        (1.05 * self.scale).max(0.7)
                    },
                    color.gamma_multiply(0.81),
                );
            }
        } else {
            self.mid(cx, cy - 13., 19., DIM, "--");
        }
    }
}
