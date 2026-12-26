//! McTune's colours and type: neutral greys with white text, whatever the phone's own theme.
use eframe::egui::{self, Color32, FontId};

/// Every text and icon, and the needle.
pub const WHITE: Color32 = Color32::WHITE;
pub const SURFACE: Color32 = Color32::from_gray(0x12); // also windowBackground in res/values*/styles.xml
pub const CONTAINER: Color32 = Color32::from_gray(0x1E);
pub const CONTAINER_HIGH: Color32 = Color32::from_gray(0x2B);
/// The current choice in a list, and a locked string.
pub const SELECTED: Color32 = Color32::from_gray(0x47);
/// Buttons, and the string being played.
pub const ACTIVE: Color32 = Color32::from_gray(0x70);
pub const OUTLINE: Color32 = Color32::from_gray(0x47);
/// The one colour: "in tune", and its zone on the meter.
pub const GOOD: Color32 = Color32::from_rgb(0x2E, 0x7D, 0x32);
pub const GOOD_ZONE: Color32 = Color32::from_rgb(0x1B, 0x4D, 0x1E);

pub struct Theme {
    font_scale: f32,
}

impl Theme {
    pub fn new(font_scale: f32) -> Self {
        // Above 1.3 the fixed-height rows would clip.
        Self { font_scale: font_scale.clamp(0.85, 1.3) }
    }

    /// A size in sp: follows the user's text size setting.
    pub fn font(&self, sp: f32) -> FontId {
        FontId::proportional(sp * self.font_scale)
    }

    /// `font` is the phone's Roboto. The bundled fallback is Carlito cut to U+20-7E, U+A0-FF, U+2013,
    /// U+2014 and U+2026 with pyftsubset.
    pub fn apply(&self, ctx: &egui::Context, font: Option<Vec<u8>>) {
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
        ctx.set_theme(egui::Theme::Dark);
        ctx.all_styles_mut(|s| {
            s.visuals.panel_fill = SURFACE;
            s.visuals.selection.bg_fill = ACTIVE;
            s.visuals.selection.stroke.color = WHITE;
            s.visuals.text_cursor.stroke = egui::Stroke::new(2.0f32, WHITE);
            s.interaction.selectable_labels = false;
            s.spacing.item_spacing = egui::Vec2::ZERO;
        });
    }
}

#[test]
fn white_text_is_readable() {
    // WCAG contrast; Material asks for 4.5 for text.
    let light = |c: Color32| {
        let f = |v: u8| ((v as f32 / 255.0 + 0.055) / 1.055).powf(2.4);
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b()) + 0.05
    };
    for fill in [SURFACE, CONTAINER, CONTAINER_HIGH, SELECTED, ACTIVE, GOOD, GOOD_ZONE] {
        assert!(light(WHITE) / light(fill) >= 4.5, "{fill:?}");
    }
}

#[test]
fn bundled_font_covers_the_ui() {
    let ctx = egui::Context::default();
    let theme = Theme::new(1.0);
    theme.apply(&ctx, None);
    let text: String = (' '..='~').chain("–·…ãó".chars()).collect();
    let _ = ctx.run(Default::default(), |ctx| {
        let missing: String = text.chars().filter(|&c| !ctx.fonts(|f| f.has_glyph(&theme.font(16.0), c))).collect();
        assert_eq!(missing, "?"); // egui's stand-in for missing glyphs, so it always reports itself missing
    });
}
