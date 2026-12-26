//! The two screens, laid out to Material 3: the tuner, and the tuning picker with search.
//! Sizes are in dp.
use crate::presets::{midi_hz, note_name, search, INSTRUMENTS};
use crate::theme::Theme;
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

/// How far down to move a line of text so its capitals, not the font's line box, are centred: fonts
/// leave different amounts of room above and below the letters.
fn centring(p: &Painter, font: &FontId) -> f32 {
    let h = p.layout_no_wrap("H".into(), font.clone(), Color32::WHITE);
    h.size().y / 2.0 - h.mesh_bounds.center().y
}

/// A line of text already laid out in `font`, centred vertically on `left`.
fn words(p: &Painter, left: Pos2, words: std::sync::Arc<egui::Galley>, font: FontId, col: Color32) {
    p.galley(left + vec2(0.0, centring(p, &font) - words.size().y / 2.0), words, col);
}

/// One line of text, cut short with "…" past `width`.
fn text(p: &Painter, at: Pos2, align: Align2, s: &str, font: FontId, col: Color32, width: f32) -> Rect {
    let down = if align.y() == Align::Center { centring(p, &font) } else { 0.0 };
    let mut job = LayoutJob::simple_singleline(s.into(), font, col);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    let galley = p.layout_job(job);
    let rect = align.anchor_size(at + vec2(0.0, down), galley.size());
    p.galley(rect.min, galley, col);
    rect
}

/// A tappable surface that darkens or lightens while pressed.
fn surface(ui: &Ui, rect: Rect, id: impl std::hash::Hash, radius: u8, fill: Color32, content: Color32) -> Response {
    let tap = ui.interact(rect, ui.id().with(id), Sense::click());
    ui.painter().rect_filled(rect, radius, fill);
    if tap.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, radius, content.gamma_multiply(0.12));
    }
    tap
}

/// A list row: headline, supporting text, and an icon at the end.
fn row_text(p: &Painter, t: &Theme, rect: Rect, headline: &str, supporting: &str, col: Color32, dim: Color32, end: Option<Icon>) {
    let width = rect.width() - 32.0 - if end.is_some() { 32.0 } else { 0.0 };
    let (x, y) = (rect.left() + 16.0, rect.center().y);
    let half = t.font(11.0).size; // of the distance between the two lines
    text(p, pos2(x, y - half), Align2::LEFT_CENTER, headline, t.font(16.0), col, width);
    text(p, pos2(x, y + half), Align2::LEFT_CENTER, supporting, t.font(14.0), dim, width);
    if let Some(end) = end {
        icon(p, end, pos2(rect.right() - 28.0, y), dim);
    }
}

impl App {
    pub fn show(&mut self, ctx: &egui::Context) {
        // Android's Back: close the picker, else leave the app.
        if ctx.input(|i| i.key_pressed(Key::Escape)) && self.picker.take().is_none() {
            (self.platform.leave)();
        }
        let screen = ctx.screen_rect();
        let ppp = ctx.pixels_per_point();
        // Between the status bar and the navigation bar or keyboard.
        let (top, bottom) = (self.platform.content)().map_or((24.0, screen.bottom()), |(top, bottom)| (top / ppp, (bottom / ppp).min(screen.bottom())));
        let side = 16.0 + ((screen.width() - 600.0) / 2.0).max(0.0);
        let area = Rect::from_min_max(pos2(side, top + 8.0), pos2(screen.right() - side, bottom - 16.0));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(self.theme.surface)).show(ctx, |ui| {
            if let Some(picker) = self.picker.take() {
                self.pick(ui, area, picker);
            } else {
                self.tuner(ui, area);
            }
        });
    }

    fn tuner(&mut self, ui: &mut Ui, area: Rect) {
        let t = &self.theme;
        let p = ui.painter().clone();

        let bar = Rect::from_min_size(area.min, vec2(area.width(), 56.0));
        let search = surface(ui, bar, "search", 28, t.surface_container_high, t.on_surface);
        icon(&p, Icon::Search, pos2(bar.left() + 28.0, bar.center().y), t.on_surface_variant);
        text(&p, pos2(bar.left() + 56.0, bar.center().y), Align2::LEFT_CENTER, "Search tunings", t.font(16.0), t.on_surface_variant, bar.width() - 72.0);

        let card = Rect::from_min_size(bar.left_bottom() + vec2(0.0, 12.0), vec2(area.width(), 72.0));
        let choose = surface(ui, card, "tuning", 12, t.surface_container, t.on_surface);
        row_text(&p, t, card, self.tuning().name, INSTRUMENTS[self.inst].name, t.on_surface, t.on_surface_variant, Some(Icon::Expand));

        let rest = Rect::from_min_max(pos2(area.left(), card.bottom()), area.max);
        let mut ask = false;
        let mut tapped = None;
        if let Some(e) = &self.error {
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
            tapped = self.reading(ui, rest);
        }

        if ask {
            self.error = None;
            self.asked = false; // asks again on the next frame
        }
        if search.clicked() || choose.clicked() {
            self.picker = Some(Picker { inst: self.inst, query: String::new(), typing: search.clicked(), fresh: true });
        }
        if tapped.is_some() {
            self.lock = tapped.filter(|_| tapped != self.lock);
            self.retune();
        }
        if ask || tapped.is_some() || self.picker.is_some() {
            ui.ctx().request_repaint();
        }
    }

    /// The note, how far off it is, the meter with its trace, and the strings. Returns a tapped string's note.
    fn reading(&self, ui: &Ui, rest: Rect) -> Option<u8> {
        let t = &self.theme;
        let p = ui.painter();
        let notes = self.tuning().notes;
        let now = ui.input(|i| i.time);
        let (accent, on_accent) = if self.in_tune { (t.good, t.on_good) } else { (t.primary, t.on_primary) };

        // Strings along the bottom, centred, in as few rows as keep the circles readable.
        let pitch_for = |rows: usize| (rest.width() + 8.0) / notes.len().div_ceil(rows) as f32;
        let rows = (1..notes.len()).find(|&rows| pitch_for(rows) >= 42.0).unwrap_or(1);
        let per_row = notes.len().div_ceil(rows);
        let pitch = pitch_for(rows).min(56.0);
        let radius = pitch / 2.0 - 4.0;
        let strings_top = rest.bottom() - rows as f32 * pitch + 8.0;
        let mut tapped = None;
        let caption = match self.lock {
            Some(m) => format!("Locked to {}. Tap it again to unlock.", note_name(m)),
            None => "Tap a note to lock onto it".into(),
        };
        text(p, pos2(rest.center().x, strings_top - 10.0), Align2::CENTER_BOTTOM, &caption, t.font(12.0), t.on_surface_variant, rest.width());
        for (r, row) in notes.chunks(per_row).enumerate() {
            let left = rest.center().x - (row.len() as f32 * pitch - 8.0) / 2.0 + radius;
            for (i, &m) in row.iter().enumerate() {
                let c = pos2(left + i as f32 * pitch, strings_top + radius + r as f32 * pitch);
                let on = self.string.is_some_and(|s| notes[s] == m); // paired strings light up together
                let locked = self.lock == Some(m);
                let (fill, col) = if on {
                    (accent, on_accent)
                } else if locked {
                    (t.secondary_container, t.on_secondary_container)
                } else {
                    (t.surface_container_high, t.on_surface_variant)
                };
                let circle = Rect::from_center_size(c, egui::Vec2::splat(radius * 2.0));
                if surface(ui, circle, ("string", r, i), radius as u8, fill, col).clicked() {
                    tapped = Some(m);
                }
                if locked {
                    let badge = c + egui::Vec2::splat(radius * 0.75) * vec2(1.0, -1.0);
                    p.circle(badge, 9.0, t.on_surface, Stroke::new(2.0f32, t.surface));
                    icon(p, Icon::Lock, badge, t.surface);
                }
                text(p, c, Align2::CENTER_CENTER, &note_name(m), t.font(14.0), col, pitch - 8.0);
            }
        }

        let mid = Rect::from_min_max(pos2(rest.left(), rest.top() + 16.0), pos2(rest.right(), strings_top - 36.0));
        let x = mid.center().x;
        // The note, with a small octave number.
        let big = (mid.height() * 0.22).clamp(48.0, 112.0);
        let name = self.string.map(|i| notes[i]).or(self.lock).map_or("–".into(), note_name);
        let (letter, octave) = name.split_at(name.find(|c: char| c.is_ascii_digit()).unwrap_or(name.len()));
        let col = if self.string.is_some() { accent } else { t.on_surface_variant };
        let letter = p.layout_no_wrap(letter.into(), FontId::proportional(big), col);
        let octave = p.layout_no_wrap(octave.into(), FontId::proportional(big * 0.4), col);
        let left = x - (letter.size().x + octave.size().x) / 2.0;
        let mut y = mid.top() + letter.size().y;
        p.galley(pos2(left + letter.size().x, y - octave.size().y - big * 0.08), octave, col);
        p.galley(pos2(left, mid.top()), letter, col);

        // What to do about it, in words and a symbol as well as colour.
        let play = self.lock.map_or("Play a string".into(), |m| format!("Play {}", note_name(m)));
        let (hint, sign, fill, col) = match self.string {
            None => (play.as_str(), None, t.surface_container_high, t.on_surface_variant),
            Some(_) if self.in_tune => ("In tune", Some(Icon::Check), t.good_container, t.on_good_container),
            Some(_) if self.cents < 0.0 => ("Tune up", Some(Icon::Up), t.primary_container, t.on_primary_container),
            Some(_) => ("Tune down", Some(Icon::Down), t.primary_container, t.on_primary_container),
        };
        let label = p.layout_no_wrap(hint.into(), t.font(16.0), col);
        let lead = if sign.is_some() { 32.0 } else { 0.0 };
        let pill = Rect::from_center_size(pos2(x, y + 24.0), vec2(label.size().x + lead + 40.0, 40.0));
        p.rect_filled(pill, 20, fill);
        if let Some(sign) = sign {
            icon(p, sign, pos2(pill.left() + 28.0, pill.center().y), col);
        }
        words(p, pos2(pill.left() + 20.0 + lead, pill.center().y), label, t.font(16.0), col);
        y += 44.0 + 24.0;

        let small = |at, align, s: &str| text(p, at, align, s, t.font(14.0), t.on_surface_variant, mid.width());
        small(pos2(mid.left(), y), Align2::LEFT_TOP, "Flat");
        small(pos2(mid.right(), y), Align2::RIGHT_TOP, "Sharp");
        if let Some(i) = self.string {
            let hz = midi_hz(notes[i] as f32 + self.cents / 100.0);
            small(pos2(x, y), Align2::CENTER_TOP, &format!("{:+.0} cents  ·  {hz:.1} Hz", self.cents));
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
        let handle = self.string.map(|_| x_of(self.cents));
        // Everything on the track leaves a gap around the handle.
        let track = |a: f32, b: f32, col| match handle {
            Some(h) => {
                bar(a, b.min(h - 8.0), col);
                bar(a.max(h + 8.0), b, col);
            }
            None => bar(a, b, col),
        };
        track(mid.left(), mid.right(), t.surface_container_high);
        if let Some(h) = handle.filter(|_| !self.in_tune) {
            track(h.min(x), h.max(x), t.primary);
        }
        track(x_of(-IN_TUNE_CENTS), x_of(IN_TUNE_CENTS), if self.in_tune { t.good } else { t.good_container });
        if let Some(h) = handle {
            p.rect_filled(Rect::from_center_size(pos2(h, cy), vec2(4.0, 44.0)), 2, accent);
        }

        // Recent pitch scrolls down from the handle and fades: straight down the middle is steady and in tune.
        let (top, height) = (cy + 30.0, mid.bottom() - cy - 30.0);
        if height > 24.0 {
            p.vline(x, top..=top + height, Stroke::new(1.0f32, t.outline_variant));
            let at = |time: f64, c: f32| pos2(x_of(c), top + ((now - time) / TRACE_SECS) as f32 * height);
            for (&(t0, c0), &(t1, c1)) in self.trace.iter().zip(self.trace.iter().skip(1)) {
                if t1 - t0 < 0.15 {
                    let col = if c1.abs() < IN_TUNE_CENTS { t.good } else { t.primary };
                    let fade = 1.0 - ((now - t1) / TRACE_SECS) as f32;
                    p.line_segment([at(t0, c0), at(t1, c1)], Stroke::new(3.0f32, col.gamma_multiply(fade)));
                }
            }
        }
        tapped
    }

    fn pick(&mut self, ui: &mut Ui, area: Rect, mut picker: Picker) {
        let t = &self.theme;
        let p = ui.painter().clone();
        let screen = ui.max_rect();
        let mut picked = None;

        let bar = Rect::from_min_size(area.min, vec2(area.width(), 56.0));
        p.rect_filled(bar, 28, t.surface_container_high);
        let button = |x: f32| Rect::from_center_size(pos2(x, bar.center().y), vec2(48.0, 48.0));
        let back = button(bar.left() + 28.0);
        let mut close = surface(ui, back, "back", 24, Color32::TRANSPARENT, t.on_surface).clicked();
        icon(&p, Icon::Back, back.center(), t.on_surface);
        let field = Rect::from_min_max(pos2(bar.left() + 56.0, bar.top()), pos2(bar.right() - 56.0, bar.bottom()));
        let edit = egui::TextEdit::singleline(&mut picker.query)
            .id(Id::new("query"))
            .frame(false)
            .margin(egui::Margin::ZERO)
            .font(t.font(16.0))
            .text_color(t.on_surface)
            .hint_text(egui::RichText::new("Search tunings").color(t.on_surface_variant))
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
            let clear = button(bar.right() - 28.0);
            if surface(ui, clear, "clear", 24, Color32::TRANSPARENT, t.on_surface).clicked() {
                picker.query.clear();
                edit.request_focus();
            }
            icon(&p, Icon::Clear, clear.center(), t.on_surface_variant);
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
                for (i, ins) in INSTRUMENTS.iter().enumerate() {
                    let on = i == picker.inst;
                    let col = if on { t.on_secondary_container } else { t.on_surface_variant };
                    let label = ui.painter().layout_no_wrap(ins.name.into(), t.font(14.0), col);
                    let lead = if on { 24.0 } else { 0.0 };
                    // A 32dp chip in a 48dp touch target.
                    let (target, tap) = ui.allocate_exact_size(vec2(label.size().x + lead + 40.0, 48.0), Sense::click());
                    let chip = Rect::from_center_size(target.center() - vec2(4.0, 0.0), vec2(target.width() - 8.0, 32.0));
                    if on {
                        ui.painter().rect_filled(chip, 8, t.secondary_container);
                        icon(ui.painter(), Icon::Check, pos2(chip.left() + 18.0, chip.center().y), col);
                        if picker.fresh {
                            tap.scroll_to_me(Some(Align::Center));
                        }
                    } else {
                        ui.painter().rect_stroke(chip, 8, Stroke::new(1.0f32, t.outline_variant), StrokeKind::Inside);
                    }
                    if tap.is_pointer_button_down_on() {
                        ui.painter().rect_filled(chip, 8, col.gamma_multiply(0.12));
                    }
                    words(ui.painter(), pos2(chip.left() + 16.0 + lead, chip.center().y), label, t.font(14.0), col);
                    if tap.clicked() {
                        picker.inst = i;
                    }
                }
                ui.add_space(area.left());
            });
        }

        let found = if searching {
            search(&picker.query)
        } else {
            (0..INSTRUMENTS[picker.inst].tunings.len()).map(|j| (picker.inst, j)).collect()
        };
        if entered && searching {
            picked = found.first().copied();
        }
        if found.is_empty() {
            text(&p, pos2(area.center().x, top + 40.0), Align2::CENTER_CENTER, "No tunings found", t.font(16.0), t.on_surface_variant, area.width());
        }
        let list = Rect::from_min_max(pos2(area.left() - 16.0, top), pos2(area.right() + 16.0, area.bottom() + 16.0));
        let mut list = ui.new_child(UiBuilder::new().max_rect(list));
        egui::ScrollArea::vertical().id_salt((picker.inst, &picker.query)).auto_shrink(false).show_rows(&mut list, 72.0, found.len(), |ui, rows| {
            for &at in &found[rows] {
                let (ins, tuning) = (&INSTRUMENTS[at.0], &INSTRUMENTS[at.0].tunings[at.1]);
                let (rect, tap) = ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::click());
                let on = at == (self.inst, self.tun);
                let (col, dim) = if on { (t.on_secondary_container, t.on_secondary_container) } else { (t.on_surface, t.on_surface_variant) };
                if on {
                    ui.painter().rect_filled(rect, 0, t.secondary_container);
                }
                if tap.is_pointer_button_down_on() {
                    ui.painter().rect_filled(rect, 0, col.gamma_multiply(0.12));
                }
                let notes = tuning.notes.iter().map(|&m| note_name(m)).collect::<Vec<_>>().join(" ");
                let supporting = if searching { format!("{}  ·  {notes}", ins.name) } else { notes };
                row_text(ui.painter(), t, rect, tuning.name, &supporting, col, dim, on.then_some(Icon::Check));
                if tap.clicked() {
                    picked = Some(at);
                }
            }
        });

        if let Some(at) = picked {
            if at != (self.inst, self.tun) {
                (self.inst, self.tun) = at;
                self.lock = None;
                self.retune();
            }
            close = true;
        }
        if close {
            ui.ctx().request_repaint();
        } else {
            picker.fresh = false;
            self.picker = Some(picker);
        }
    }
}

/// Fills `rect` with an explanation and one button; true when the button is tapped.
fn message(ui: &Ui, t: &Theme, rect: Rect, title: &str, body: &str, action: &str) -> bool {
    let p = ui.painter();
    let centred = |s: &str, sp: f32, col| {
        let mut job = LayoutJob::simple(s.into(), t.font(sp), col, (rect.width() - 32.0).min(360.0));
        job.halign = Align::Center;
        p.layout_job(job)
    };
    let (title, body) = (centred(title, 24.0, t.on_surface), centred(body, 14.0, t.on_surface_variant));
    let height = 80.0 + 24.0 + title.size().y + 16.0 + body.size().y + 24.0 + 48.0;
    let (x, mut y) = (rect.center().x, rect.center().y - height / 2.0);
    p.circle_filled(pos2(x, y + 40.0), 40.0, t.secondary_container);
    icon(p, Icon::Mic, pos2(x, y + 40.0), t.on_secondary_container);
    y += 104.0;
    for (galley, gap, col) in [(title, 16.0, t.on_surface), (body, 24.0, t.on_surface_variant)] {
        let height = galley.size().y;
        p.galley(pos2(x, y), galley, col);
        y += height + gap;
    }
    let label = p.layout_no_wrap(action.into(), t.font(14.0), t.on_primary);
    let button = Rect::from_center_size(pos2(x, y + 24.0), vec2(label.size().x + 48.0, 48.0));
    let tapped = surface(ui, button, "action", 24, t.primary, t.on_primary).clicked();
    words(p, pos2(button.left() + 24.0, button.center().y), label, t.font(14.0), t.on_primary);
    tapped
}
