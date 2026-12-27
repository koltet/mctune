//! The five screens, laid out to Material 3: the tuner, the tuning picker with search, the editor of the user's own
//! tunings, the metronome, and settings.
//! Sizes are in dp.
use crate::metronome::BPM;
use crate::options::{Options, A4};
use crate::presets::{at, count, customs_to_text, free_name, note_name, saved, search, Custom, CUSTOM, CUSTOM_NAME, INSTRUMENTS, NOTES};
use crate::theme::{Theme, ACTIVE, CONTAINER, CONTAINER_HIGH, GOOD, GOOD_ZONE, OUTLINE, SELECTED, SURFACE, WHITE};
use crate::{App, IN_TUNE_CENTS};
use eframe::egui::{
    self, pos2, text::LayoutJob, vec2, Align, Align2, Color32, FontId, Id, Key, Painter, Pos2, Rect, Response, Sense, Shape,
    Stroke, StrokeKind, Ui, UiBuilder,
};

/// Seconds of pitch history shown under the meter.
pub const TRACE_SECS: f64 = 3.0;

pub struct Picker {
    inst: usize,
    query: String,
    typing: bool, // opened from the search bar
    fresh: bool,  // first frame
    found: Option<(String, Vec<(usize, usize)>)>, // the last search and its results
}

/// Where the user's own tunings are made.
pub struct Editor {
    old: Option<usize>, // the tuning being changed, or None for a new one
    name: String,
    notes: Vec<u8>,
}

/// The most strings a tuning can have.
const STRINGS: usize = 14;
/// How long to hold a string's button to lock it, in seconds.
const HOLD: f64 = 0.4;

enum Touch {
    Tap(u8),
    Hold(u8),
}

enum Icon {
    Search,
    Back,
    Clear,
    Expand,
    Check,
    Up,
    Down,
    Mic,
    Lock,
    Cog,
    Pencil,
    Metronome,
    Minus,
    Plus,
    Play,
    Stop,
}

/// A 24dp icon.
fn icon(p: &Painter, icon: Icon, c: Pos2, col: Color32) {
    let s = Stroke::new(2.0f32, col);
    let line = |points: &[(f32, f32)]| {
        p.add(Shape::line(points.iter().map(|&(x, y)| c + vec2(x, y)).collect(), s));
    };
    match icon {
        Icon::Search => {
            p.circle_stroke(c + vec2(-2.0, -2.0), 6.0, s);
            line(&[(2.5, 2.5), (8.0, 8.0)]);
        }
        Icon::Back => {
            line(&[(-7.0, 0.0), (8.0, 0.0)]);
            line(&[(0.5, -7.5), (-7.0, 0.0), (0.5, 7.5)]);
        }
        Icon::Clear => {
            line(&[(-6.0, -6.0), (6.0, 6.0)]);
            line(&[(6.0, -6.0), (-6.0, 6.0)]);
        }
        Icon::Expand => {
            p.add(Shape::convex_polygon(vec![c + vec2(-5.0, -2.5), c + vec2(5.0, -2.5), c + vec2(0.0, 2.5)], col, Stroke::NONE));
        }
        Icon::Check => line(&[(-7.0, 0.5), (-2.5, 5.0), (7.0, -5.0)]),
        Icon::Up => {
            line(&[(0.0, 7.0), (0.0, -6.0)]);
            line(&[(-5.5, -0.5), (0.0, -6.0), (5.5, -0.5)]);
        }
        Icon::Down => {
            line(&[(0.0, -7.0), (0.0, 6.0)]);
            line(&[(-5.5, 0.5), (0.0, 6.0), (5.5, 0.5)]);
        }
        Icon::Cog => {
            p.circle_stroke(c, 3.0, s);
            // Eight teeth, each an outer edge between two inner points.
            let teeth = (0..32).map(|i| {
                let r = if i % 4 < 2 { 10.0 } else { 7.5 };
                c + egui::Vec2::angled((i as f32 - 0.5) / 32.0 * std::f32::consts::TAU) * r
            });
            p.add(Shape::closed_line(teeth.collect(), s));
        }
        Icon::Pencil => {
            p.add(Shape::closed_line([(-8.0, 8.0), (-7.0, 3.0), (4.0, -8.0), (8.0, -4.0), (-3.0, 7.0)].map(|(x, y)| c + vec2(x, y)).to_vec(), s));
            line(&[(1.0, -5.0), (5.0, -1.0)]);
        }
        Icon::Metronome => {
            let case = [(-3.0, -9.0), (3.0, -9.0), (7.5, 9.0), (-7.5, 9.0)];
            p.add(Shape::closed_line(case.map(|(x, y)| c + vec2(x, y)).to_vec(), s));
            line(&[(-6.0, 4.0), (6.0, 4.0)]);
            line(&[(0.0, 4.0), (7.5, -7.0)]);
        }
        Icon::Minus => line(&[(-7.0, 0.0), (7.0, 0.0)]),
        Icon::Plus => {
            line(&[(-7.0, 0.0), (7.0, 0.0)]);
            line(&[(0.0, -7.0), (0.0, 7.0)]);
        }
        Icon::Play => {
            p.add(Shape::convex_polygon(vec![c + vec2(-4.5, -7.0), c + vec2(6.5, 0.0), c + vec2(-4.5, 7.0)], col, Stroke::NONE));
        }
        Icon::Stop => {
            p.rect_filled(Rect::from_center_size(c, vec2(12.0, 12.0)), 1, col);
        }
        // Smaller than the rest: it sits on a badge.
        Icon::Lock => {
            p.rect_filled(Rect::from_center_size(c + vec2(0.0, 2.0), vec2(9.0, 7.0)), 1, col);
            p.rect_stroke(Rect::from_center_size(c + vec2(0.0, -1.5), vec2(6.0, 7.0)), 3, Stroke::new(1.5f32, col), StrokeKind::Inside);
        }
        Icon::Mic => {
            p.rect_filled(Rect::from_center_size(c + vec2(0.0, -4.0), vec2(6.0, 12.0)), 3, col);
            let arc = (0..=16).map(|i| (i as f32 / 16.0 * std::f32::consts::PI).sin_cos()).map(|(sin, cos)| c + vec2(6.0 * cos, -1.0 + 6.0 * sin));
            p.add(Shape::line(arc.collect(), s));
            line(&[(0.0, 5.0), (0.0, 9.0)]);
        }
    }
}

/// The launcher icon: logo.png at 144 x 144 as raw RGB, as egui has no PNG decoder.
pub fn logo(ctx: &egui::Context) -> egui::TextureHandle {
    let image = egui::ColorImage::from_rgb([144, 144], include_bytes!("../assets/logo-144.rgb"));
    ctx.load_texture("logo", image, egui::TextureOptions::LINEAR)
}

/// How far down to move a line of text so its capitals, not the font's line box, are centred: fonts
/// leave different amounts of room above and below the letters.
fn centring(p: &Painter, font: &FontId) -> f32 {
    let h = p.layout_no_wrap("H".into(), font.clone(), WHITE);
    h.size().y / 2.0 - h.mesh_bounds.center().y
}

/// A line of text already laid out in `font`, centred vertically on `left`.
fn words(p: &Painter, left: Pos2, words: std::sync::Arc<egui::Galley>, font: FontId) {
    p.galley(left + vec2(0.0, centring(p, &font) - words.size().y / 2.0), words, WHITE);
}

/// One line of text, cut short with "…" past `width`.
fn text(p: &Painter, at: Pos2, align: Align2, s: &str, font: FontId, width: f32) -> Rect {
    let down = if align.y() == Align::Center { centring(p, &font) } else { 0.0 };
    let mut job = LayoutJob::simple_singleline(s.into(), font, WHITE);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    let galley = p.layout_job(job);
    let rect = align.anchor_size(at + vec2(0.0, down), galley.size());
    p.galley(rect.min, galley, WHITE);
    rect
}

/// A tappable surface that lightens while pressed.
fn surface(ui: &Ui, rect: Rect, id: impl std::hash::Hash, radius: u8, fill: Color32) -> Response {
    sensing(ui, rect, id, radius, fill, Sense::click())
}

fn sensing(ui: &Ui, rect: Rect, id: impl std::hash::Hash, radius: u8, fill: Color32, sense: Sense) -> Response {
    let tap = ui.interact(rect, ui.id().with(id), sense);
    ui.painter().rect_filled(rect, radius, fill);
    if tap.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, radius, WHITE.gamma_multiply(0.12));
    }
    tap
}

/// A round button with an icon.
fn button(ui: &Ui, at: Pos2, id: impl std::hash::Hash, sign: Icon) -> Response {
    let tap = surface(ui, Rect::from_center_size(at, vec2(48.0, 48.0)), id, 24, Color32::TRANSPARENT);
    icon(ui.painter(), sign, at, WHITE);
    tap
}

/// A button that counts up or down, and keeps going while held. How many steps to take now.
fn steps(ui: &Ui, at: Pos2, id: impl std::hash::Hash, sign: Icon) -> u32 {
    // Egui soon lets go of what only senses clicks.
    let tap = sensing(ui, Rect::from_center_size(at, vec2(48.0, 48.0)), id, 24, Color32::TRANSPARENT, Sense::click_and_drag());
    icon(ui.painter(), sign, at, WHITE);
    if tap.clicked() {
        return 1;
    }
    if !tap.is_pointer_button_down_on() {
        return 0;
    }
    // Egui no longer counts a press this long as a click.
    let (slow, fast) = (ui.ctx().options(|o| o.input_options.max_click_duration), 0.08);
    let (held, dt) = ui.input(|i| (i.pointer.press_start_time().map_or(0.0, |start| i.time - start), i.stable_dt as f64));
    ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64((slow - held).max(0.0)));
    let count = |held: f64| ((held - slow) / fast).ceil().max(0.0) as u32;
    count(held) - count(held - dt)
}

/// A list row: headline, supporting text, and an icon at the end.
fn row_text(p: &Painter, t: &Theme, rect: Rect, headline: &str, supporting: &str, end: Option<Icon>) {
    let width = rect.width() - 32.0 - if end.is_some() { 32.0 } else { 0.0 };
    let (x, y) = (rect.left() + 16.0, rect.center().y);
    let half = t.font(11.0).size; // of the distance between the two lines
    text(p, pos2(x, y - half), Align2::LEFT_CENTER, headline, t.font(16.0), width);
    text(p, pos2(x, y + half), Align2::LEFT_CENTER, supporting, t.font(14.0), width);
    if let Some(end) = end {
        icon(p, end, pos2(rect.right() - 28.0, y), WHITE);
    }
}

/// A list row with a switch at the end; true when tapped.
fn switch(ui: &Ui, t: &Theme, row: Rect, headline: &str, supporting: &str, on: bool) -> bool {
    let p = ui.painter();
    let tapped = surface(ui, row, headline, 12, CONTAINER).clicked();
    let switch = Rect::from_center_size(pos2(row.right() - 42.0, row.center().y), vec2(52.0, 32.0));
    row_text(p, t, row.with_max_x(switch.left()), headline, supporting, None);
    p.rect(switch, 16, if on { ACTIVE } else { CONTAINER_HIGH }, Stroke::new(2.0f32, ACTIVE), StrokeKind::Inside);
    let (x, radius) = if on { (switch.right() - 16.0, 12.0) } else { (switch.left() + 16.0, 8.0) };
    p.circle_filled(pos2(x, switch.center().y), radius, WHITE);
    tapped
}

impl App {
    pub fn show(&mut self, ctx: &egui::Context) {
        // Android's Back: close the editor, picker, settings or metronome, else leave the app.
        if ctx.input(|i| i.key_pressed(Key::Escape)) && self.editor.take().is_none() && self.picker.take().is_none() && !std::mem::take(&mut self.settings) {
            if self.clicking {
                self.show_metronome(false);
                ctx.request_repaint(); // to listen again
            } else {
                (self.platform.leave)();
            }
        }
        let screen = ctx.screen_rect();
        let ppp = ctx.pixels_per_point();
        // Between the status bar and the navigation bar or keyboard.
        let content = (self.platform.content)();
        if content.is_none() && cfg!(target_os = "android") {
            // Not known yet, and nothing tells the app when it is.
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let (top, bottom) = content.map_or((24.0, screen.bottom()), |(top, bottom)| (top / ppp, (bottom / ppp).min(screen.bottom())));
        let side = 16.0 + ((screen.width() - 600.0) / 2.0).max(0.0);
        let area = Rect::from_min_max(pos2(side, top + 8.0), pos2(screen.right() - side, bottom - 16.0));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(SURFACE)).show(ctx, |ui| {
            if let Some(editor) = self.editor.take() {
                self.edit(ui, area, editor);
            } else if let Some(picker) = self.picker.take() {
                self.pick(ui, area, picker);
            } else if self.settings {
                self.settings(ui, area);
            } else if self.clicking {
                self.clicks(ui, area);
            } else {
                self.tuner(ui, area);
            }
        });
    }

    fn tuner(&mut self, ui: &mut Ui, area: Rect) {
        let t = &self.theme;
        let p = ui.painter().clone();

        // The metronome and the cog either side of the search bar.
        let bar = Rect::from_min_max(area.min + vec2(52.0, 0.0), pos2(area.right() - 52.0, area.top() + 56.0));
        let metronome = Rect::from_center_size(pos2(area.left() + 20.0, bar.center().y), vec2(48.0, 48.0));
        let clicks = surface(ui, metronome, "metronome", 24, Color32::TRANSPARENT).clicked();
        icon(&p, Icon::Metronome, metronome.center(), WHITE);
        let cog = Rect::from_center_size(pos2(area.right() - 20.0, bar.center().y), vec2(48.0, 48.0));
        self.settings = surface(ui, cog, "settings", 24, Color32::TRANSPARENT).clicked();
        icon(&p, Icon::Cog, cog.center(), WHITE);
        let search = surface(ui, bar, "search", 28, CONTAINER_HIGH);
        icon(&p, Icon::Search, pos2(bar.left() + 28.0, bar.center().y), WHITE);
        text(&p, pos2(bar.left() + 56.0, bar.center().y), Align2::LEFT_CENTER, "Search tunings", t.font(16.0), bar.width() - 72.0);

        let card = Rect::from_min_size(pos2(area.left(), bar.bottom() + 12.0), vec2(area.width(), 72.0));
        let choose = surface(ui, card, "tuning", 12, CONTAINER);
        let (instrument, name, _) = self.tuning();
        row_text(&p, t, card, name, instrument, Some(Icon::Expand));

        let rest = Rect::from_min_max(pos2(area.left(), card.bottom()), area.max);
        let mut ask = false;
        let mut touch = None;
        if let Some(e) = &self.mic.error() {
            ask = message(ui, t, rest, "Can't use the microphone", e, "Try again");
        } else if self.denied {
            ask = message(
                ui,
                t,
                rest,
                "Allow the microphone",
                "McTune listens to your instrument to find its pitch. The sound never leaves your phone.\n\nIf nothing happens when you tap Allow, turn the microphone on for McTune in your phone's settings.",
                "Allow",
            );
        } else {
            touch = self.reading(ui, rest);
        }

        if ask {
            self.mic.clear_error();
            self.asked = false; // asks again on the next frame
        }
        if search.clicked() || choose.clicked() {
            self.picker = Some(Picker { inst: self.choice.0, query: String::new(), typing: search.clicked(), fresh: true, found: None });
        }
        match touch {
            Some(Touch::Tap(note)) => self.play(note),
            Some(Touch::Hold(note)) => {
                self.holding = true;
                self.set_lock(Some(note).filter(|_| self.lock != Some(note)));
            }
            None => {}
        }
        if !ui.input(|i| i.pointer.any_down()) {
            self.holding = false;
        }
        if clicks {
            self.show_metronome(true);
        }
        if ask || touch.is_some() || !self.tuning_now() {
            ui.ctx().request_repaint();
        }
    }

    /// The note, how far off it is, the meter with its trace, and the strings. Returns the string touched, if any.
    fn reading(&self, ui: &Ui, rest: Rect) -> Option<Touch> {
        let t = &self.theme;
        let p = ui.painter();
        let notes = self.tuning().2;
        let playing_note = self.playing.map(|p| p.0);
        let now = ui.input(|i| i.time);
        let playing = if self.in_tune { GOOD } else { ACTIVE };

        // Strings along the bottom, centred, in as few rows as keep the circles readable.
        let pitch_for = |rows: usize| (rest.width() + 8.0) / notes.len().div_ceil(rows) as f32;
        let rows = (1..notes.len()).find(|&rows| pitch_for(rows) >= 42.0).unwrap_or(1);
        let per_row = notes.len().div_ceil(rows);
        let pitch = pitch_for(rows).min(56.0);
        let radius = pitch / 2.0 - 4.0;
        let strings_top = rest.bottom() - rows as f32 * pitch + 8.0;
        let mut touch = None;
        for (r, row) in notes.chunks(per_row).enumerate() {
            let left = rest.center().x - (row.len() as f32 * pitch - 8.0) / 2.0 + radius;
            for (i, &m) in row.iter().enumerate() {
                let c = pos2(left + i as f32 * pitch, strings_top + radius + r as f32 * pitch);
                let on = playing_note.or(self.note) == Some(m); // paired strings light up together
                let locked = self.lock == Some(m);
                let fill = if on {
                    playing
                } else if locked {
                    SELECTED
                } else {
                    CONTAINER_HIGH
                };
                let circle = Rect::from_center_size(c, egui::Vec2::splat(radius * 2.0));
                let press = surface(ui, circle, ("string", r, i), radius as u8, fill);
                if !self.holding && press.is_pointer_button_down_on() {
                    let held = ui.input(|i| i.pointer.press_start_time().map_or(0.0, |start| i.time - start));
                    if held >= HOLD {
                        touch = Some(Touch::Hold(m));
                    } else {
                        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(HOLD - held));
                    }
                } else if !self.holding && press.clicked() {
                    touch = Some(Touch::Tap(m));
                }
                if locked {
                    let badge = c + egui::Vec2::splat(radius * 0.75) * vec2(1.0, -1.0);
                    p.circle(badge, 9.0, WHITE, Stroke::new(2.0f32, SURFACE));
                    icon(p, Icon::Lock, badge, SURFACE);
                }
                text(p, c, Align2::CENTER_CENTER, &note_name(m), t.font(14.0), pitch - 8.0);
            }
        }

        let mid = Rect::from_min_max(pos2(rest.left(), rest.top() + 16.0), pos2(rest.right(), strings_top - 16.0));
        let x = mid.center().x;
        // The note, with a small octave number.
        let big = (mid.height() * 0.22).clamp(48.0, 112.0);
        let name = playing_note.or(self.note).or(self.lock).map_or("–".into(), note_name);
        let (letter, octave) = name.split_at(name.find(|c: char| c.is_ascii_digit()).unwrap_or(name.len()));
        let letter = p.layout_no_wrap(letter.into(), FontId::proportional(big), WHITE);
        let octave = p.layout_no_wrap(octave.into(), FontId::proportional(big * 0.4), WHITE);
        let left = x - (letter.size().x + octave.size().x) / 2.0;
        let mut y = mid.top() + letter.size().y;
        p.galley(pos2(left + letter.size().x, y - octave.size().y - big * 0.08), octave, WHITE);
        p.galley(pos2(left, mid.top()), letter, WHITE);

        // What to do about it, in words and a symbol as well as colour.
        if playing_note.or(self.note).is_some() {
            let (hint, sign, fill) = if playing_note.is_some() {
                ("Playing", Icon::Play, ACTIVE)
            } else if self.in_tune {
                ("In tune", Icon::Check, GOOD_ZONE)
            } else if self.cents < 0.0 {
                ("Tune up", Icon::Up, ACTIVE)
            } else {
                ("Tune down", Icon::Down, ACTIVE)
            };
            let label = p.layout_no_wrap(hint.into(), t.font(16.0), WHITE);
            let pill = Rect::from_center_size(pos2(x, y + 24.0), vec2(label.size().x + 72.0, 40.0));
            p.rect_filled(pill, 20, fill);
            icon(p, sign, pos2(pill.left() + 28.0, pill.center().y), WHITE);
            words(p, pos2(pill.left() + 52.0, pill.center().y), label, t.font(16.0));
        }
        y += 44.0 + 24.0;

        let small = |at, align, s: &str| text(p, at, align, s, t.font(14.0), mid.width());
        small(pos2(mid.left(), y), Align2::LEFT_TOP, "Flat");
        small(pos2(mid.right(), y), Align2::RIGHT_TOP, "Sharp");
        if let Some(note) = playing_note {
            small(pos2(x, y), Align2::CENTER_TOP, &format!("{:.1} Hz", self.hz_of(note as f32)));
        } else if let Some(note) = self.note {
            let hz = self.hz_of(note as f32 + self.cents / 100.0);
            let cents = self.cents.round() + 0.0; // never "-0"
            small(pos2(x, y), Align2::CENTER_TOP, &format!("{cents:+.0} cents  ·  {hz:.1} Hz"));
        }
        y += 28.0;

        // Meter, ±50 cents, built like a Material slider: thick rounded track, slim tall handle.
        let cy = y + 22.0;
        let half = mid.width() / 2.0 - 8.0;
        let x_of = |c: f32| x + c.clamp(-50.0, 50.0) / 50.0 * half;
        let bar = |a: f32, b: f32, col| {
            if b > a {
                p.rect_filled(Rect::from_x_y_ranges(a..=b, cy - 8.0..=cy + 8.0), 4, col);
            }
        };
        let handle = self.note.map(|_| x_of(self.cents));
        // Everything on the track leaves a gap around the handle.
        let track = |a: f32, b: f32, col| match handle {
            Some(h) => {
                bar(a, b.min(h - 8.0), col);
                bar(a.max(h + 8.0), b, col);
            }
            None => bar(a, b, col),
        };
        track(mid.left(), mid.right(), CONTAINER_HIGH);
        if let Some(h) = handle.filter(|_| !self.in_tune) {
            track(h.min(x), h.max(x), ACTIVE);
        }
        track(x_of(-IN_TUNE_CENTS), x_of(IN_TUNE_CENTS), if self.in_tune { GOOD } else { GOOD_ZONE });
        if let Some(h) = handle {
            p.rect_filled(Rect::from_center_size(pos2(h, cy), vec2(4.0, 44.0)), 2, WHITE);
        }

        // Recent pitch scrolls down from the handle and fades: straight down the middle is steady and in tune.
        let (top, height) = (cy + 30.0, mid.bottom() - cy - 30.0);
        if height > 24.0 {
            p.vline(x, top..=top + height, Stroke::new(1.0f32, OUTLINE));
            let at = |time: f64, c: f32| pos2(x_of(c), top + ((now - time) / TRACE_SECS) as f32 * height);
            for (&(t0, c0), &(t1, c1)) in self.trace.iter().zip(self.trace.iter().skip(1)) {
                if t1 - t0 < 0.15 {
                    let col = if c1.abs() < IN_TUNE_CENTS { GOOD } else { WHITE };
                    let fade = 1.0 - ((now - t1) / TRACE_SECS) as f32;
                    p.line_segment([at(t0, c0), at(t1, c1)], Stroke::new(3.0f32, col.gamma_multiply(fade)));
                }
            }
        }
        touch
    }

    /// The metronome: the beats of the bar, the tempo, and start and stop.
    fn clicks(&mut self, ui: &Ui, area: Rect) {
        let t = &self.theme;
        let p = ui.painter();
        let m = &self.metronome;
        let (bpm, beats, playing) = (m.bpm(), m.beats(), m.playing());
        let button = |at: Pos2, id: &str, sign: Icon| {
            let tapped = surface(ui, Rect::from_center_size(at, vec2(48.0, 48.0)), id, 24, Color32::TRANSPARENT).clicked();
            icon(p, sign, at, WHITE);
            tapped
        };

        let back = area.min + vec2(28.0, 28.0);
        let close = button(back, "back", Icon::Back);
        text(p, back + vec2(28.0, 0.0), Align2::LEFT_CENTER, "Metronome", t.font(22.0), area.width() - 72.0);

        // Tap and start along the bottom, with the length of the bar above them.
        let half = vec2((area.width() - 12.0) / 2.0, 56.0);
        let wide = |left: f32, id: &str, sign: Option<Icon>, name: &str, fill: Color32| {
            let rect = Rect::from_min_size(pos2(left, area.bottom() - half.y), half);
            let tap = surface(ui, rect, id, 28, fill);
            let label = p.layout_no_wrap(name.into(), t.font(16.0), WHITE);
            let lead = if sign.is_some() { 32.0 } else { 0.0 };
            let left = rect.center().x - (label.size().x + lead) / 2.0;
            if let Some(sign) = sign {
                icon(p, sign, pos2(left + 12.0, rect.center().y), WHITE);
            }
            words(p, pos2(left + lead, rect.center().y), label, t.font(16.0));
            tap
        };
        let tap = wide(area.left(), "tap", None, "Tap tempo", CONTAINER_HIGH);
        let (sign, name) = if playing { (Icon::Stop, "Stop") } else { (Icon::Play, "Start") };
        let toggle = wide(area.right() - half.x, "start", Some(sign), name, ACTIVE).clicked();

        let card = Rect::from_min_size(pos2(area.left(), area.bottom() - half.y - 84.0), vec2(area.width(), 72.0));
        p.rect_filled(card, 12, CONTAINER);
        let y = card.center().y;
        text(p, pos2(card.left() + 16.0, y), Align2::LEFT_CENTER, "Beats per bar", t.font(16.0), card.width() - 160.0);
        if button(pos2(card.right() - 116.0, y), "fewer", Icon::Minus) {
            m.set_beats(beats - 1);
        }
        text(p, pos2(card.right() - 72.0, y), Align2::CENTER_CENTER, &beats.to_string(), t.font(16.0), 40.0);
        if button(pos2(card.right() - 28.0, y), "more", Icon::Plus) {
            m.set_beats(beats + 1);
        }

        // The rest, centred in what is left: beats, tempo and slider.
        let mid = Rect::from_min_max(pos2(area.left(), area.top() + 68.0), pos2(area.right(), card.top() - 16.0));
        let big = (mid.height() * 0.3).clamp(48.0, 112.0);
        let number = p.layout_no_wrap(bpm.to_string(), FontId::proportional(big), WHITE);
        let height = 24.0 + 16.0 + number.size().y + 24.0 + 24.0 + 48.0;
        let x = mid.center().x;
        let mut y = mid.top() + ((mid.height() - height) / 2.0).max(0.0);

        // The first beat is larger, as it sounds different.
        let lit = m.lit();
        let pitch = (mid.width() / beats as f32).min(32.0);
        for i in 0..beats {
            let at = pos2(x + (i as f32 - (beats - 1) as f32 / 2.0) * pitch, y + 12.0);
            let radius = if i == 0 && beats > 1 { 10.0 } else { 7.0 };
            p.circle_filled(at, radius, if lit == Some(i) { WHITE } else { SELECTED });
        }
        y += 24.0 + 16.0;
        let size = number.size();
        p.galley(pos2(x - size.x / 2.0, y), number, WHITE);
        y += size.y;
        let error = m.error().map(|e| format!("Can't play sound: {e}"));
        text(p, pos2(x, y), Align2::CENTER_TOP, error.as_deref().unwrap_or("beats per minute"), t.font(14.0), mid.width());
        y += 24.0 + 24.0 + 24.0;

        // Built like the tuner's meter, between a step down and a step up.
        if button(pos2(mid.left() + 20.0, y), "slower", Icon::Minus) {
            m.set_bpm(bpm - 1);
        }
        if button(pos2(mid.right() - 20.0, y), "faster", Icon::Plus) {
            m.set_bpm(bpm + 1);
        }
        let slider = Rect::from_x_y_ranges(mid.left() + 56.0..=mid.right() - 56.0, y - 24.0..=y + 24.0);
        let (lo, hi) = (*BPM.start() as f32, *BPM.end() as f32);
        let drag = ui.interact(slider, ui.id().with("tempo"), Sense::click_and_drag());
        if let Some(at) = drag.interact_pointer_pos() {
            m.set_bpm(egui::remap_clamp(at.x, slider.x_range(), lo..=hi).round() as u32);
        }
        let handle = egui::remap_clamp(m.bpm() as f32, lo..=hi, slider.x_range());
        for (a, b, col) in [(slider.left(), handle - 8.0, ACTIVE), (handle + 8.0, slider.right(), CONTAINER_HIGH)] {
            if b > a {
                p.rect_filled(Rect::from_x_y_ranges(a..=b, y - 8.0..=y + 8.0), 4, col);
            }
        }
        p.rect_filled(Rect::from_center_size(pos2(handle, y), vec2(4.0, 44.0)), 2, WHITE);

        // On the press, not the release: that is where the beat is.
        if tap.is_pointer_button_down_on() && ui.input(|i| i.pointer.any_pressed()) {
            if let Some(bpm) = self.taps.tap(ui.input(|i| i.time)) {
                m.set_bpm(bpm);
            }
        }
        if toggle && playing {
            m.stop();
        } else if toggle {
            m.start();
        }
        if (m.bpm(), m.beats(), m.playing()) != (bpm, beats, playing) || close {
            ui.ctx().request_repaint();
        }
        if close {
            self.show_metronome(false);
        }
    }

    fn settings(&mut self, ui: &Ui, area: Rect) {
        let t = &self.theme;
        let p = ui.painter();

        let back = Rect::from_center_size(area.min + vec2(28.0, 28.0), vec2(48.0, 48.0));
        let close = surface(ui, back, "back", 24, Color32::TRANSPARENT).clicked();
        icon(p, Icon::Back, back.center(), WHITE);
        text(p, back.center() + vec2(28.0, 0.0), Align2::LEFT_CENTER, "Settings", t.font(22.0), area.width() - 104.0);
        let logo = Rect::from_center_size(pos2(area.right() - 20.0, back.center().y), vec2(40.0, 40.0));
        egui::Image::new((self.logo.id(), logo.size())).corner_radius(20).paint_at(ui, logo);

        let row = |i: usize| Rect::from_min_size(area.min + vec2(0.0, 68.0 + 80.0 * i as f32), vec2(area.width(), 72.0));
        let old = &self.options;
        let mut new = Options {
            focus: old.focus ^ switch(ui, t, row(0), "Ignore other sounds", "Filters out talking and noise", old.focus),
            chromatic: old.chromatic ^ switch(ui, t, row(1), "Chromatic mode", "Shows any note, not just the strings", old.chromatic),
            advance: old.advance ^ switch(ui, t, row(2), "Auto-advance", "Locks the next string once one is in tune", old.advance),
            a4: old.a4,
        };
        p.rect_filled(row(3), 12, CONTAINER);
        let (right, y) = (row(3).right(), row(3).center().y);
        row_text(p, t, row(3).with_max_x(right - 156.0), "Concert pitch", "A4 in Hz", None);
        text(p, pos2(right - 76.0, y), Align2::CENTER_CENTER, &old.a4.to_string(), t.font(16.0), 48.0);
        new.a4 = (new.a4 - steps(ui, pos2(right - 128.0, y), "lower", Icon::Minus)).max(*A4.start());
        new.a4 = (new.a4 + steps(ui, pos2(right - 28.0, y), "higher", Icon::Plus)).min(*A4.end());
        let update = switch(ui, t, row(4), "Auto-update", "Installs new versions", self.platform.auto_update);
        p.rect_filled(row(5), 12, CONTAINER);
        row_text(p, t, row(5), "Version", env!("CARGO_PKG_VERSION"), None);

        let changed = new != self.options;
        if changed {
            self.set_options(new);
        }
        if update {
            self.platform.auto_update = (self.platform.set_auto_update)(!self.platform.auto_update);
        }
        if close {
            self.settings = false;
        }
        if changed || update || close {
            ui.ctx().request_repaint();
        }
    }

    /// Makes or changes one of the user's own tunings.
    fn edit(&mut self, ui: &mut Ui, area: Rect, mut editor: Editor) {
        let t = &self.theme;
        let p = ui.painter().clone();
        let back = area.min + vec2(28.0, 28.0);
        let mut close = button(ui, back, "back", Icon::Back).clicked();
        let title = if editor.old.is_some() { "Edit tuning" } else { "New tuning" };
        text(&p, back + vec2(28.0, 0.0), Align2::LEFT_CENTER, title, t.font(22.0), area.width() - 72.0);

        let field = Rect::from_min_size(area.min + vec2(0.0, 68.0), vec2(area.width(), 56.0));
        p.rect_filled(field, 12, CONTAINER_HIGH);
        let edit = egui::TextEdit::singleline(&mut editor.name)
            .id(Id::new("name"))
            .frame(false)
            .margin(egui::Margin::ZERO)
            .char_limit(40)
            .font(t.font(16.0))
            .text_color(WHITE)
            .hint_text(egui::RichText::new("Name").color(WHITE))
            .vertical_align(Align::Center);
        if ui.put(field.shrink2(vec2(16.0, 0.0)).translate(vec2(0.0, centring(&p, &t.font(16.0)))), edit).clicked() {
            // Back may have hidden the keyboard while the field kept its focus.
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::IMEAllowed(true));
        }

        // Delete, if there is something to delete, and Save along the bottom.
        let wide = |left: f32, right: f32, name: &str, fill: Color32| {
            let rect = Rect::from_min_max(pos2(left, area.bottom() - 56.0), pos2(right, area.bottom()));
            let tapped = surface(ui, rect, name, 28, fill).clicked();
            text(&p, rect.center(), Align2::CENTER_CENTER, name, t.font(16.0), rect.width());
            tapped
        };
        let half = area.center().x;
        let delete = editor.old.is_some() && wide(area.left(), half - 6.0, "Delete", CONTAINER_HIGH);
        let save = wide(if editor.old.is_some() { half + 6.0 } else { area.left() }, area.right(), "Save", ACTIVE);

        let list = Rect::from_min_max(pos2(area.left(), field.bottom() + 12.0), pos2(area.right(), area.bottom() - 68.0));
        let mut list = ui.new_child(UiBuilder::new().max_rect(list));
        let mut play = None;
        let mut remove = None;
        egui::ScrollArea::vertical().id_salt("strings").auto_shrink(false).show(&mut list, |ui| {
            let only = editor.notes.len() == 1;
            let row = |ui: &mut Ui| {
                let rect = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::hover()).0;
                rect.with_max_y(rect.top() + 56.0)
            };
            for (i, note) in editor.notes.iter_mut().enumerate() {
                let rect = row(ui);
                ui.painter().rect_filled(rect, 12, CONTAINER);
                let (right, y) = (rect.right(), rect.center().y);
                if button(ui, pos2(rect.left() + 28.0, y), ("play", i), Icon::Play).clicked() {
                    play = Some(*note);
                }
                text(ui.painter(), pos2(rect.left() + 60.0, y), Align2::LEFT_CENTER, &format!("String {}", i + 1), t.font(16.0), right - rect.left() - 244.0);
                let down = steps(ui, pos2(right - 180.0, y), ("lower", i), Icon::Minus);
                text(ui.painter(), pos2(right - 130.0, y), Align2::CENTER_CENTER, &note_name(*note), t.font(16.0), 48.0);
                let up = steps(ui, pos2(right - 80.0, y), ("higher", i), Icon::Plus);
                *note = (*note as i32 + up as i32 - down as i32).clamp(*NOTES.start() as i32, *NOTES.end() as i32) as u8;
                if !only && button(ui, pos2(right - 28.0, y), ("remove", i), Icon::Clear).clicked() {
                    remove = Some(i);
                }
            }
            if editor.notes.len() < STRINGS {
                let rect = row(ui);
                let add = surface(ui, rect, "add", 12, CONTAINER_HIGH).clicked();
                icon(ui.painter(), Icon::Plus, pos2(rect.left() + 28.0, rect.center().y), WHITE);
                text(ui.painter(), pos2(rect.left() + 60.0, rect.center().y), Align2::LEFT_CENTER, "Add string", t.font(16.0), rect.width() - 76.0);
                if add {
                    // A fourth up, as on most instruments.
                    editor.notes.push(editor.notes.last().map_or(40, |n| (n + 5).min(*NOTES.end())));
                    ui.scroll_to_cursor(None);
                }
            }
        });
        if let Some(i) = remove {
            editor.notes.remove(i);
        }
        if let Some(note) = play {
            self.play(note);
        }

        if save || delete {
            // The current tuning may be another of these, which must stay the current one.
            let current = saved(&self.own, self.choice);
            let old = editor.old.map(|i| self.own.remove(i));
            let was_current = old.is_some_and(|old| current == format!("{CUSTOM_NAME}\n{}", old.name));
            let changed = save.then(|| {
                let new = Custom { name: free_name(&editor.name, &self.own), notes: std::mem::take(&mut editor.notes) };
                let i = editor.old.unwrap_or(self.own.len());
                self.own.insert(i, new);
                (CUSTOM, i)
            });
            (self.platform.save)("custom", &customs_to_text(&self.own));
            // A new or changed tuning is there to be used.
            let choice = changed.or(if was_current { None } else { crate::presets::find(&self.own, &current) });
            self.choose(choice.unwrap_or((0, 0)));
            if save {
                self.picker = None;
            }
            close = true;
        }
        if !close {
            self.editor = Some(editor);
        }
        if close || remove.is_some() {
            ui.ctx().request_repaint();
        }
    }

    fn pick(&mut self, ui: &mut Ui, area: Rect, mut picker: Picker) {
        let t = &self.theme;
        let p = ui.painter().clone();
        let screen = ui.max_rect();
        let mut picked = None;

        let bar = Rect::from_min_size(area.min, vec2(area.width(), 56.0));
        p.rect_filled(bar, 28, CONTAINER_HIGH);
        let mut close = button(ui, pos2(bar.left() + 28.0, bar.center().y), "back", Icon::Back).clicked();
        let field = Rect::from_min_max(pos2(bar.left() + 56.0, bar.top()), pos2(bar.right() - 56.0, bar.bottom()));
        let edit = egui::TextEdit::singleline(&mut picker.query)
            .id(Id::new("query"))
            .frame(false)
            .margin(egui::Margin::ZERO)
            .font(t.font(16.0))
            .text_color(WHITE)
            .hint_text(egui::RichText::new("Search tunings").color(WHITE))
            .vertical_align(Align::Center);
        let edit = ui.put(field.translate(vec2(0.0, centring(&p, &t.font(16.0)))), edit);
        if picker.fresh && picker.typing {
            edit.request_focus();
        }
        if edit.clicked() {
            // Back may have hidden the keyboard while the field kept its focus.
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::IMEAllowed(true));
        }
        let entered = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if !picker.query.is_empty() {
            if button(ui, pos2(bar.right() - 28.0, bar.center().y), "clear", Icon::Clear).clicked() {
                picker.query.clear();
                edit.request_focus();
            }
        }

        // Without a search: one instrument at a time, picked with chips.
        let searching = !picker.query.trim().is_empty();
        let mut top = bar.bottom() + 8.0;
        if !searching {
            let strip = Rect::from_min_max(pos2(screen.left(), top), pos2(screen.right(), top + 48.0));
            top = strip.bottom() + 8.0;
            let mut strip = ui.new_child(UiBuilder::new().max_rect(strip).layout(egui::Layout::left_to_right(Align::Center)));
            egui::ScrollArea::horizontal().id_salt("instruments").show(&mut strip, |ui| {
                ui.add_space(area.left());
                // The user's own first, if there are any or not: this is where they are made.
                for i in std::iter::once(CUSTOM).chain(0..CUSTOM) {
                    let name = INSTRUMENTS.get(i).map_or(CUSTOM_NAME, |ins| ins.name);
                    let on = i == picker.inst;
                    let label = ui.painter().layout_no_wrap(name.into(), t.font(14.0), WHITE);
                    let lead = if on { 24.0 } else { 0.0 };
                    // A 32dp chip in a 48dp touch target.
                    let (target, tap) = ui.allocate_exact_size(vec2(label.size().x + lead + 40.0, 48.0), Sense::click());
                    let chip = Rect::from_center_size(target.center() - vec2(4.0, 0.0), vec2(target.width() - 8.0, 32.0));
                    if on {
                        ui.painter().rect_filled(chip, 8, SELECTED);
                        icon(ui.painter(), Icon::Check, pos2(chip.left() + 18.0, chip.center().y), WHITE);
                        if picker.fresh {
                            tap.scroll_to_me(Some(Align::Center));
                        }
                    } else {
                        ui.painter().rect_stroke(chip, 8, Stroke::new(1.0f32, OUTLINE), StrokeKind::Inside);
                    }
                    if tap.is_pointer_button_down_on() {
                        ui.painter().rect_filled(chip, 8, WHITE.gamma_multiply(0.12));
                    }
                    words(ui.painter(), pos2(chip.left() + 16.0 + lead, chip.center().y), label, t.font(14.0));
                    if tap.clicked() {
                        picker.inst = i;
                    }
                }
                ui.add_space(area.left());
            });
        }

        let found = if searching {
            // Not on every frame: it goes through every tuning's notes.
            match picker.found.take() {
                Some((query, found)) if query == picker.query => found,
                _ => search(&self.own, &picker.query),
            }
        } else {
            (0..count(&self.own, picker.inst)).map(|j| (picker.inst, j)).collect()
        };
        if entered && searching {
            picked = found.first().copied();
        }
        if found.is_empty() && searching {
            text(&p, pos2(area.center().x, top + 40.0), Align2::CENTER_CENTER, "No tunings found", t.font(16.0), area.width());
        }
        let list = Rect::from_min_max(pos2(area.left() - 16.0, top), pos2(area.right() + 16.0, area.bottom() + 16.0));
        let mut list = ui.new_child(UiBuilder::new().max_rect(list));
        let mut edit = None;
        if !searching && picker.inst == CUSTOM {
            let (rect, tap) = list.allocate_exact_size(vec2(list.available_width(), 72.0), Sense::click());
            if tap.is_pointer_button_down_on() {
                p.rect_filled(rect, 0, WHITE.gamma_multiply(0.12));
            }
            row_text(&p, t, rect, "New tuning", "Starts as a copy of the current one", Some(Icon::Plus));
            if tap.clicked() {
                edit = Some(Editor { old: None, name: String::new(), notes: self.tuning().2.to_vec() });
            }
        }
        egui::ScrollArea::vertical().id_salt((picker.inst, &picker.query)).auto_shrink(false).show_rows(&mut list, 72.0, found.len(), |ui, rows| {
            for &choice in &found[rows] {
                let (instrument, name, notes) = at(&self.own, choice);
                let (rect, tap) = ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::click());
                let on = choice == self.choice;
                if on {
                    ui.painter().rect_filled(rect, 0, SELECTED);
                }
                if tap.is_pointer_button_down_on() {
                    ui.painter().rect_filled(rect, 0, WHITE.gamma_multiply(0.12));
                }
                let copy = notes;
                let notes = notes.iter().map(|&m| note_name(m)).collect::<Vec<_>>().join(" ");
                let supporting = if searching { format!("{instrument}  ·  {notes}") } else { notes };
                if choice.0 == CUSTOM {
                    row_text(ui.painter(), t, rect.with_max_x(rect.right() - 48.0), name, &supporting, on.then_some(Icon::Check));
                    if button(ui, pos2(rect.right() - 28.0, rect.center().y), ("edit", choice.1), Icon::Pencil).clicked() {
                        edit = Some(Editor { old: Some(choice.1), name: name.into(), notes: copy.to_vec() });
                    }
                } else {
                    row_text(ui.painter(), t, rect, name, &supporting, on.then_some(Icon::Check));
                }
                if tap.clicked() {
                    picked = Some(choice);
                }
            }
        });

        if let Some(choice) = picked {
            if choice != self.choice {
                self.choose(choice);
            }
            close = true;
        }
        if close || edit.is_some() {
            ui.ctx().request_repaint();
        }
        self.editor = edit;
        if !close {
            picker.fresh = false;
            picker.found = searching.then(|| (picker.query.clone(), found));
            self.picker = Some(picker);
        }
    }
}

/// Fills `rect` with an explanation and one button; true when the button is tapped.
fn message(ui: &Ui, t: &Theme, rect: Rect, title: &str, body: &str, action: &str) -> bool {
    let p = ui.painter();
    let centred = |s: &str, sp: f32| {
        let mut job = LayoutJob::simple(s.into(), t.font(sp), WHITE, (rect.width() - 32.0).min(360.0));
        job.halign = Align::Center;
        p.layout_job(job)
    };
    let (title, body) = (centred(title, 24.0), centred(body, 14.0));
    let height = 80.0 + 24.0 + title.size().y + 16.0 + body.size().y + 24.0 + 48.0;
    let (x, mut y) = (rect.center().x, rect.center().y - height / 2.0);
    p.circle_filled(pos2(x, y + 40.0), 40.0, SELECTED);
    icon(p, Icon::Mic, pos2(x, y + 40.0), WHITE);
    y += 104.0;
    for (galley, gap) in [(title, 16.0), (body, 24.0)] {
        let height = galley.size().y;
        p.galley(pos2(x, y), galley, WHITE);
        y += height + gap;
    }
    let label = p.layout_no_wrap(action.into(), t.font(14.0), WHITE);
    let button = Rect::from_center_size(pos2(x, y + 24.0), vec2(label.size().x + 48.0, 48.0));
    let tapped = surface(ui, button, "action", 24, ACTIVE).clicked();
    words(p, pos2(button.left() + 24.0, button.center().y), label, t.font(14.0));
    tapped
}
