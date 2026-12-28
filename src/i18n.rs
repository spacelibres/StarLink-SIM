//! All catalogs are local. English source labels are stable lookup keys.
use crate::paint::{BG, Canvas, DIM, FG, GRID, MINT, PANEL};
use eframe::egui::*;
use std::{collections::BTreeMap, sync::LazyLock};
pub struct Language {
    pub tag: &'static str,
    pub short: &'static str,
    pub name: &'static str,
    source: &'static str,
}
pub const LANGS: [Language; 23] = [
    Language {
        tag: "zh-CN",
        short: "简中",
        name: "简体中文",
        source: include_str!("../locales/zh-CN.json"),
    },
    Language {
        tag: "en",
        short: "EN",
        name: "English",
        source: include_str!("../locales/en.json"),
    },
    Language {
        tag: "es",
        short: "ES",
        name: "Español",
        source: include_str!("../locales/es.json"),
    },
    Language {
        tag: "zh-TW",
        short: "繁中",
        name: "繁體中文",
        source: include_str!("../locales/zh-TW.json"),
    },
    Language {
        tag: "ja",
        short: "JA",
        name: "日本語",
        source: include_str!("../locales/ja.json"),
    },
    Language {
        tag: "ko",
        short: "KO",
        name: "한국어",
        source: include_str!("../locales/ko.json"),
    },
    Language {
        tag: "pt",
        short: "PT",
        name: "Português",
        source: include_str!("../locales/pt.json"),
    },
    Language {
        tag: "fr",
        short: "FR",
        name: "Français",
        source: include_str!("../locales/fr.json"),
    },
    Language {
        tag: "de",
        short: "DE",
        name: "Deutsch",
        source: include_str!("../locales/de.json"),
    },
    Language {
        tag: "it",
        short: "IT",
        name: "Italiano",
        source: include_str!("../locales/it.json"),
    },
    Language {
        tag: "ru",
        short: "RU",
        name: "Русский",
        source: include_str!("../locales/ru.json"),
    },
    Language {
        tag: "ar",
        short: "AR",
        name: "العربية",
        source: include_str!("../locales/ar.json"),
    },
    Language {
        tag: "hi",
        short: "HI",
        name: "हिन्दी",
        source: include_str!("../locales/hi.json"),
    },
    Language {
        tag: "id",
        short: "ID",
        name: "Bahasa Indonesia",
        source: include_str!("../locales/id.json"),
    },
    Language {
        tag: "vi",
        short: "VI",
        name: "Tiếng Việt",
        source: include_str!("../locales/vi.json"),
    },
    Language {
        tag: "th",
        short: "TH",
        name: "ไทย",
        source: include_str!("../locales/th.json"),
    },
    Language {
        tag: "tr",
        short: "TR",
        name: "Türkçe",
        source: include_str!("../locales/tr.json"),
    },
    Language {
        tag: "nl",
        short: "NL",
        name: "Nederlands",
        source: include_str!("../locales/nl.json"),
    },
    Language {
        tag: "pl",
        short: "PL",
        name: "Polski",
        source: include_str!("../locales/pl.json"),
    },
    Language {
        tag: "fa",
        short: "FA",
        name: "فارسی",
        source: include_str!("../locales/fa.json"),
    },
    Language {
        tag: "uk",
        short: "UK",
        name: "Українська",
        source: include_str!("../locales/uk.json"),
    },
    Language {
        tag: "he",
        short: "HE",
        name: "עברית",
        source: include_str!("../locales/he.json"),
    },
    Language {
        tag: "ms",
        short: "MS",
        name: "Bahasa Melayu",
        source: include_str!("../locales/ms.json"),
    },
];
static STRINGS: LazyLock<Vec<BTreeMap<String, String>>> = LazyLock::new(|| {
    LANGS
        .iter()
        .map(|l| serde_json::from_str(l.source).expect("validated UI catalog"))
        .collect()
});
pub fn resolve(s: &str) -> Option<usize> {
    let normalized = s.replace('_', "-").to_ascii_lowercase();
    let code = normalized.split(['.', '@']).next()?;
    let base = code.split('-').next()?;
    if base == "zh"
        && code
            .split('-')
            .any(|s| matches!(s, "tw" | "hk" | "hant" | "mo"))
    {
        return Some(3);
    }
    if base == "zh" {
        return Some(0);
    }
    LANGS.iter().position(|l| l.tag == base)
}
pub fn text(lang: usize, key: &'static str) -> &'static str {
    STRINGS[lang].get(key).map_or(key, String::as_str)
}
pub fn next(current: usize, cjk: bool) -> usize {
    let mut idx = (current + 1) % LANGS.len();
    while !cjk && matches!(idx, 0 | 3 | 4) {
        idx = (idx + 1) % LANGS.len()
    }
    idx
}
pub fn menu(ui: &Ui, d: &Canvas, logo: &TextureHandle) -> Option<usize> {
    d.block(0., 0., 1920., 1080., BG);
    for dy in [0., 19.] {
        let arc = (0..=96)
            .map(|i| {
                let x = i as f32 * 20.;
                d.pt(x, 12. + 0.00016 * (x - 1400.).powi(2) + dy)
            })
            .collect();
        d.trace(arc, 1.3, Color32::from_rgb(20, 70, 60));
    }
    let size = 72. * d.scale;
    d.p.image(
        logo.id(),
        Rect::from_center_size(d.pt(224., 110.), Vec2::splat(size)),
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        Color32::WHITE,
    );
    d.txt(284., 110., 42., MINT, "StarLink-SIM");
    d.num(1310., 110., 24., DIM, "L  /  F2      Esc  ×");
    let mut selected = None;
    for (i, l) in LANGS.iter().enumerate() {
        let x = 190. + (i % 4) as f32 * 395.;
        let y = 196. + (i / 4) as f32 * 136.;
        let r = ui
            .interact(
                d.area(x, y, 364., 110.),
                Id::unique(("locale", i)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand);
        d.block(x, y, 364., 110., if r.hovered() { GRID } else { PANEL });
        if i == d.lang {
            d.block(x, y, 6., 110., MINT)
        }
        d.txt(x + 30., y + 40., 30., FG, l.name);
        d.num(x + 30., y + 82., 21., MINT, l.tag);
        if r.clicked() {
            selected = Some(i)
        }
    }
    selected
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_parity() {
        let screens = [
            include_str!("main.rs"),
            include_str!("display.rs"),
            include_str!("atlas.rs"),
            include_str!("shield.rs"),
        ];
        let keys = screens
            .iter()
            .flat_map(|s| s.split(".tr(").skip(1))
            .map(|s| {
                s.trim_start()
                    .strip_prefix('"')
                    .unwrap()
                    .split('"')
                    .next()
                    .unwrap()
            })
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(keys.len(), 256);
        for (i, l) in LANGS.iter().enumerate() {
            assert_eq!(resolve(l.tag), Some(i));
            let catalog = &STRINGS[i];
            assert_eq!(
                catalog
                    .keys()
                    .map(String::as_str)
                    .collect::<std::collections::BTreeSet<_>>(),
                keys
            );
            assert!(
                catalog
                    .values()
                    .all(|s| !s.trim().is_empty() && !s.contains(['�', '{', '}']))
            );
            assert!(include_str!("../README.md").contains(&format!("`{}`", l.tag)));
        }
        assert_eq!(resolve("zh_Hant_HK"), Some(3));
        assert_eq!(resolve("pt-BR"), Some(6));
        assert_eq!(resolve("xx"), None);
        assert_eq!(next(22, true), 0);
    }
}
