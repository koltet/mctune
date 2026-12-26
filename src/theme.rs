//! Material 3 colours and type.
use eframe::egui::{self, Color32, FontId};

const TONES: [f32; 13] = [100.0, 99.0, 95.0, 90.0, 80.0, 70.0, 60.0, 50.0, 40.0, 30.0, 20.0, 10.0, 0.0];

const fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// McTune's red: accent 1, accent 2, neutral 1 and neutral 2, each at the tones in `TONES`.
const RED: [[u32; 13]; 4] = [
    [0xFFFFFF, 0xFFFBFF, 0xFFEDEA, 0xFFDAD4, 0xFFB4A8, 0xFF8A78, 0xFF5540, 0xEB0000, 0xC00100, 0x930100, 0x690100, 0x410000, 0],
    [0xFFFFFF, 0xFFFBFF, 0xFFEDEA, 0xFFDAD4, 0xF5B8AE, 0xD8968B, 0xBA7A70, 0x9C6157, 0x8F4A40, 0x73332B, 0x561E17, 0x3A0A06, 0],
    [0xFFFFFF, 0xFFFBFF, 0xFFEDEA, 0xF5DDDA, 0xD8C2BE, 0xBCA7A3, 0xA08C89, 0x857370, 0x6C5A58, 0x573D39, 0x402622, 0x291412, 0],
    [0xFFFFFF, 0xFFFBFF, 0xFFEDEA, 0xFBDBD6, 0xDEBFBA, 0xC2A49F, 0xA68A85, 0x8B716D, 0x725854, 0x59413D, 0x412B28, 0x2A1714, 0],
];

/// The Material 3 colour roles the app uses, under their Material names.
pub struct Theme {
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub on_primary_container: Color32,
    pub secondary_container: Color32,
    pub on_secondary_container: Color32,
    pub surface: Color32,
    pub surface_container: Color32,
    pub surface_container_high: Color32,
    pub on_surface: Color32,
    pub on_surface_variant: Color32,
    pub outline_variant: Color32,
    /// Custom colours for "in tune": Material has no role for success.
    pub good: Color32,
    pub on_good: Color32,
    pub good_container: Color32,
    pub on_good_container: Color32,
    font_scale: f32,
}

impl Theme {
    pub fn new(dark: bool, font_scale: f32) -> Self {
        // Tones between the listed ones are blended.
        let tone = |ramp: usize, tone: f32| {
            let i = TONES.iter().position(|&t| t <= tone).unwrap().max(1);
            let part = (TONES[i - 1] - tone) / (TONES[i - 1] - TONES[i]);
            rgb(RED[ramp][i - 1]).lerp_to_gamma(rgb(RED[ramp][i]), part)
        };
        let pick = |ramp, on_dark, on_light| tone(ramp, if dark { on_dark } else { on_light });
        let green = |on_dark, on_light| rgb(if dark { on_dark } else { on_light });
        Self {
            // 60, not Material's 80, which is pink.
            primary: pick(0, 60.0, 40.0),
            on_primary: pick(0, 10.0, 100.0),
            primary_container: pick(0, 30.0, 90.0),
            on_primary_container: pick(0, 90.0, 10.0),
            secondary_container: pick(1, 30.0, 90.0),
            on_secondary_container: pick(1, 90.0, 10.0),
            surface: pick(2, 6.0, 98.0),
            surface_container: pick(2, 12.0, 94.0),
            surface_container_high: pick(2, 17.0, 92.0),
            on_surface: pick(2, 90.0, 10.0),
            on_surface_variant: pick(3, 80.0, 30.0),
            outline_variant: pick(3, 30.0, 80.0),
            good: green(0x9CD67D, 0x386A20),
            on_good: green(0x0F3900, 0xFFFFFF),
            good_container: green(0x205107, 0xB7F397),
            on_good_container: green(0xB7F397, 0x042100),
            // Above 1.3 the fixed-height rows would clip.
            font_scale: font_scale.clamp(0.85, 1.3),
        }
    }

    /// A size in sp: follows the user's text size setting.
    pub fn font(&self, sp: f32) -> FontId {
        FontId::proportional(sp * self.font_scale)
    }

    /// `font` is the phone's Roboto. The bundled fallback is Carlito cut to U+20-7E, U+A0-FF, U+2013,
    /// U+2014 and U+2026 with pyftsubset.
    pub fn apply(&self, ctx: &egui::Context, dark: bool, font: Option<Vec<u8>>) {
        let data = match font {
            Some(bytes) => egui::FontData::from_owned(bytes),
            None => egui::FontData::from_static(include_bytes!("../assets/Carlito-Regular-latin.ttf")),
        };
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("ui".into(), data.into());
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts.families.insert(family, vec!["ui".into()]);
        }
        ctx.set_fonts(fonts);
        ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
        ctx.all_styles_mut(|s| {
            s.visuals.panel_fill = self.surface;
            s.visuals.selection.bg_fill = self.primary.gamma_multiply(0.4);
            s.visuals.selection.stroke.color = self.on_surface;
            s.visuals.text_cursor.stroke = egui::Stroke::new(2.0f32, self.primary);
            s.interaction.selectable_labels = false;
            s.spacing.item_spacing = egui::Vec2::ZERO;
        });
    }
}

#[test]
fn readable_in_light_and_dark() {
    // WCAG contrast; Material asks for 4.5 for text.
    let light = |c: Color32| {
        let f = |v: u8| ((v as f32 / 255.0 + 0.055) / 1.055).powf(2.4);
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b()) + 0.05
    };
    for dark in [false, true] {
        let t = Theme::new(dark, 1.0);
        for (a, b) in [
            (t.on_surface, t.surface_container_high),
            (t.on_surface_variant, t.surface_container_high),
            (t.on_primary, t.primary),
            (t.primary, t.surface),
            (t.on_primary_container, t.primary_container),
            (t.on_secondary_container, t.secondary_container),
            (t.good, t.surface),
            (t.on_good, t.good),
            (t.on_good_container, t.good_container),
        ] {
            let (a, b) = (light(a), light(b));
            assert!(a.max(b) / a.min(b) >= 4.5, "dark {dark}: {a} on {b}");
        }
    }
}

#[test]
fn bundled_font_covers_the_ui() {
    let ctx = egui::Context::default();
    let theme = Theme::new(true, 1.0);
    theme.apply(&ctx, true, None);
    let text: String = (' '..='~').chain("–·…ãó".chars()).collect();
    let _ = ctx.run(Default::default(), |ctx| {
        let missing: String = text.chars().filter(|&c| !ctx.fonts(|f| f.has_glyph(&theme.font(16.0), c))).collect();
        assert_eq!(missing, "?"); // egui's stand-in for missing glyphs, so it always reports itself missing
    });
}
