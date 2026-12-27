#[cfg(target_os = "android")]
mod android;
mod metronome;
mod mic;
mod options;
mod pitch;
mod presets;
mod theme;
mod tone;
mod ui;

use metronome::{Metronome, Taps};
use mic::{Mic, Target};
use options::Options;
use presets::{midi_hz, Custom};
use theme::Theme;
use tone::Tone;

use eframe::egui;
use std::collections::VecDeque;
#[cfg(target_os = "android")]
use std::sync::atomic::AtomicBool;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What the app needs from the system it runs on.
pub struct Platform {
    pub font_scale: f32,
    pub font: Option<Vec<u8>>,
    /// Whether recording is allowed; `true` also asks the user when it isn't.
    pub mic_permission: Box<dyn Fn(bool) -> bool>,
    /// Top and bottom, in pixels, of the part of the window no system bar covers.
    pub content: Box<dyn Fn() -> Option<(f32, f32)>>,
    /// Goes to the background, as Back does on the first screen.
    pub leave: Box<dyn Fn()>,
    pub auto_update: bool,
    /// Turns auto-update on or off, and returns which it now is.
    pub set_auto_update: Box<dyn Fn(bool) -> bool>,
    /// The text last saved under a name, if any, and how to save it.
    pub load: Box<dyn Fn(&str) -> Option<String>>,
    pub save: Box<dyn Fn(&str, &str)>,
    /// Keeps the screen on, or lets it turn off as usual.
    pub keep_awake: Box<dyn Fn(bool)>,
    /// Calls back whenever the app is left (false) or returned to (true), from any thread.
    pub on_front: Box<dyn Fn(OnFront)>,
}

pub type OnFront = Box<dyn Fn(bool) + Send + Sync>;

impl Default for Platform {
    fn default() -> Self {
        Self {
            font_scale: 1.0,
            font: None,
            mic_permission: Box::new(|_| true),
            content: Box::new(|| None),
            leave: Box::new(|| ()),
            auto_update: true,
            set_auto_update: Box::new(|on| on),
            load: Box::new(|_| None),
            save: Box::new(|_, _| ()),
            keep_awake: Box::new(|_| ()),
            on_front: Box::new(|_| ()),
        }
    }
}

pub fn run(options: eframe::NativeOptions, platform: Platform) -> eframe::Result {
    eframe::run_native("McTune", options, Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx, platform)))))
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: android_activity::AndroidApp) {
    // winit can't start twice in one process. Life.java ends it with the activity, but Android can also start a
    // new one before closing the old. Then this closes quietly, and the next launch works.
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Relaxed) {
        std::process::exit(0);
    }
    let platform = android::platform(&app);
    android::update(&app);
    run(eframe::NativeOptions { android_app: Some(app), ..Default::default() }, platform).unwrap();
}

/// Whether release tag `tag` ("v1.2.3") is newer than version `installed` ("1.2.3").
#[cfg(any(target_os = "android", test))]
fn newer(tag: &str, installed: &str) -> bool {
    // Each part is a u8, as in the version code cargo-apk derives from it.
    let parse = |v: &str| {
        let parts = v.split('.').map(|p| p.parse().ok()).collect::<Option<Vec<u8>>>()?;
        <[u8; 3]>::try_from(parts).ok()
    };
    tag.strip_prefix('v').and_then(parse).is_some_and(|new| parse(installed).is_some_and(|old| new > old))
}

struct App {
    platform: Platform,
    theme: Theme,
    logo: egui::TextureHandle,
    settings: bool, // on the settings screen
    clicking: bool, // on the metronome screen
    metronome: Metronome,
    taps: Taps,
    picker: Option<ui::Picker>,
    editor: Option<ui::Editor>,
    options: Options,
    own: Vec<Custom>,
    choice: (usize, usize), // instrument and tuning
    lock: Option<u8>, // listen for this note only
    holding: bool, // a string's button was held, so letting go isn't a tap
    tone: Tone,
    playing: Option<(u8, Instant)>, // the note being played, and until when it could be heard
    passed: Vec<u8>, // the strings auto-advance is done with, which may still ring
    advanced: Instant, // when it last went on
    hz: Arc<AtomicU32>, // f32 bits from the microphone's thread; 0 = no pitch
    mic: Mic,
    asked: bool,
    denied: bool,
    note: Option<u8>, // the one being heard
    cents: f32,
    in_tune: bool,
    tuned: f64, // since when it has been in tune
    trace: VecDeque<(f64, f32)>, // time and cents, oldest first
    last: Instant, // when there was last a pitch
    awake: bool,
}

/// How far off still counts as in tune, once there.
const IN_TUNE_CENTS: f32 = 5.0;
/// How long a string must be in tune before auto-advance goes on to the next.
const ADVANCE_SECS: f64 = 1.0;
/// How long the strings before may ring on after that.
const RINGING: Duration = Duration::from_secs(4);
/// How long the screen stays on after the last note or click: both hands are on the instrument, not the phone.
const AWAKE: Duration = Duration::from_secs(60);

impl App {
    fn new(ctx: &egui::Context, mut platform: Platform) -> Self {
        let theme = Theme::new(platform.font_scale);
        theme.apply(ctx, platform.font.take());
        let options = (platform.load)("options").map_or(Options::default(), |text| Options::from_text(&text));
        let own = (platform.load)("custom").map_or(Vec::new(), |text| presets::customs_from_text(&text));
        let choice = (platform.load)("tuning").and_then(|saved| presets::find(&own, &saved)).unwrap_or((0, 0));
        let tone = Tone::new();
        let mic = Mic::new(ctx.clone());
        let metronome = Metronome::new(ctx.clone());
        let (left, clicks, sound, waker) = (mic.clone(), metronome.clone(), tone.clone(), ctx.clone());
        (platform.on_front)(Box::new(move |front| {
            left.set_front(front);
            if !front {
                clicks.stop();
                sound.stop();
            }
            waker.request_repaint();
        }));
        Self {
            platform,
            theme,
            logo: ui::logo(ctx),
            settings: false,
            clicking: false,
            metronome,
            taps: Taps::default(),
            picker: None,
            editor: None,
            options,
            own,
            choice,
            lock: None,
            holding: false,
            tone,
            playing: None,
            passed: Vec::new(),
            advanced: Instant::now(),
            hz: Arc::default(),
            mic,
            asked: false,
            denied: false,
            note: None,
            cents: 0.0,
            in_tune: false,
            tuned: 0.0,
            trace: VecDeque::new(),
            last: Instant::now(),
            awake: false,
        }
    }

    /// The instrument's name, the tuning's name and its notes.
    fn tuning(&self) -> (&str, &str, &[u8]) {
        presets::at(&self.own, self.choice)
    }

    /// A note's frequency, by the chosen concert pitch.
    fn hz_of(&self, note: f32) -> f32 {
        midi_hz(note) * self.options.a4 as f32 / 440.0
    }

    /// Lowest and highest pitch to listen for, in Hz.
    fn range(&self) -> (f32, f32) {
        let notes = self.tuning().2.iter().map(|&m| m as f32);
        // About 5 semitones of slack either side so badly detuned strings still register.
        let all = (self.hz_of(notes.clone().fold(f32::MAX, f32::min)) * 0.75, self.hz_of(notes.fold(0.0, f32::max)) * 1.35);
        match self.lock {
            // Under an octave either way, so its octaves can't be mistaken for it.
            Some(m) => (self.hz_of(m as f32 - 7.0), self.hz_of(m as f32 + 7.0)),
            // Up to a guitar's highest frets.
            None if self.options.chromatic => (all.0.min(60.0), all.1.max(1400.0)),
            None => all,
        }
    }

    /// Switches to another tuning and remembers it for the next launch.
    fn choose(&mut self, choice: (usize, usize)) {
        self.choice = choice;
        (self.platform.save)("tuning", &presets::saved(&self.own, choice));
        self.set_lock(None);
    }

    fn set_lock(&mut self, lock: Option<u8>) {
        self.lock = lock;
        self.passed.clear();
        self.retune();
    }

    /// Saves and applies a change of options.
    fn set_options(&mut self, options: Options) {
        self.options = options;
        (self.platform.save)("options", &self.options.to_text());
        self.retune();
    }

    /// Plays a note, or stops it if it is the one playing.
    fn play(&mut self, note: u8) {
        if self.playing.take().is_some_and(|(playing, _)| playing == note) {
            self.tone.stop();
        } else {
            self.tone.play(self.hz_of(note as f32));
            self.playing = Some((note, Instant::now() + tone::LENGTH + Duration::from_millis(300)));
        }
        self.retune();
    }

    /// Starts afresh after a change of tuning, lock or options.
    fn retune(&mut self) {
        self.note = None;
        self.in_tune = false;
        self.trace.clear();
        self.hz = Default::default(); // a new one, as there may still be a reading on its way to the old
        if self.mic.listening() {
            self.mic.listen(self.target());
        }
    }

    fn target(&self) -> Target {
        // In chromatic mode it could be any note.
        let notes = if self.options.chromatic && self.lock.is_none() { &[] } else { self.tuning().2 };
        let strings = notes.iter().map(|&m| self.hz_of(m as f32)).collect();
        Target { range: self.range(), strings, focus: self.options.focus, hz: self.hz.clone() }
    }

    /// Opens the metronome or goes back to the tuner, which would hear the clicks. So only one of them runs.
    fn show_metronome(&mut self, show: bool) {
        self.clicking = show;
        if show {
            self.mic.stop();
            self.retune();
        } else {
            self.metronome.stop();
        }
    }

    /// Releases the mic when another window has the focus; reopens it (after permission) when back.
    fn listen(&mut self, ctx: &egui::Context) {
        if self.clicking {
            // show_metronome released it.
        } else if !ctx.input(|i| i.focused) {
            self.mic.stop();
            self.hz = Default::default();
        } else if !self.mic.listening() && self.mic.error().is_none() {
            self.denied = !(self.platform.mic_permission)(!self.asked);
            if self.denied {
                self.asked = true;
                ctx.request_repaint_after(Duration::from_millis(500));
            } else {
                self.hz = Default::default();
                self.mic.listen(self.target());
            }
        }
    }

    /// Whether the tuner itself is on screen.
    fn tuning_now(&self) -> bool {
        self.picker.is_none() && self.editor.is_none() && !self.settings && !self.clicking
    }

    /// Keeps the screen on while there are notes or clicks, and for a while after.
    fn stay_awake(&mut self, ctx: &egui::Context) {
        if self.metronome.playing() {
            self.last = Instant::now();
        }
        let left = AWAKE.saturating_sub(self.last.elapsed());
        if self.awake == left.is_zero() {
            self.awake = !self.awake;
            (self.platform.keep_awake)(self.awake);
        }
        if self.awake {
            ctx.request_repaint_after(left);
        }
    }

    /// Whether `m` is one of the strings just tuned, still ringing, rather than the locked one.
    fn still_ringing(&self, m: f32) -> bool {
        let Some(lock) = self.lock.filter(|_| self.advanced.elapsed() < RINGING) else { return false };
        // Lower strings can be heard by their 2nd and 3rd harmonics.
        self.passed.iter().flat_map(|&note| [0, 12, 19].map(|up| note + up)).any(|note| {
            let off = (m - note as f32).abs();
            off < 0.5 && off < (m - lock as f32).abs()
        })
    }

    /// Goes on to the string after `note`, or unlocks after the last.
    fn advance(&mut self, note: u8) {
        let next = presets::after(self.tuning().2, note);
        if next.is_some() || self.lock.is_some() {
            self.passed.push(note);
            self.advanced = Instant::now();
            self.lock = next;
            self.retune();
        }
    }

    /// Moves the needle and its trace towards the latest pitch.
    fn track(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if let Some((_, until)) = self.playing {
            // The microphone hears the note too.
            let left = until.saturating_duration_since(Instant::now());
            self.last = Instant::now();
            if left.is_zero() {
                self.playing = None;
                self.retune();
            } else {
                ctx.request_repaint_after(left);
            }
            return;
        }
        let hz = f32::from_bits(self.hz.load(Relaxed));
        let heard = (hz > 0.0).then(|| 69.0 + 12.0 * (hz / self.options.a4 as f32).log2()).filter(|&m| !self.still_ringing(m));
        if let Some(m) = heard {
            let note = self.lock.unwrap_or_else(|| closest(m, self.tuning().2, self.options.chromatic, self.note));
            let c = (m - note as f32) * 100.0;
            // Glide while on the same string; jump when the string changes.
            if self.note == Some(note) {
                let dt = ctx.input(|i| i.stable_dt).min(0.1);
                self.cents = glide(self.cents, c, dt);
            } else {
                self.cents = c;
                self.trace.clear();
            }
            self.note = Some(note);
            // Easier to stay in tune than to get there, so the colour doesn't flicker at the edge.
            let was = self.in_tune;
            self.in_tune = self.cents.abs() < if was { IN_TUNE_CENTS } else { 3.0 };
            if !was || self.trace.is_empty() {
                self.tuned = now;
            }
            self.trace.push_back((now, self.cents));
            self.last = Instant::now();
            if self.options.advance && self.in_tune && now - self.tuned > ADVANCE_SECS && self.tuning_now() {
                self.advance(note);
            }
        } else if self.last.elapsed() > Duration::from_secs(2) {
            self.note = None;
            self.in_tune = false;
            self.trace.clear();
        }
        while self.trace.front().is_some_and(|&(t, _)| now - t > ui::TRACE_SECS) {
            self.trace.pop_front();
        }
        if self.note.is_some() && self.tuning_now() {
            ctx.request_repaint(); // animate; when nothing is playing, the next pitch wakes us
        }
    }
}

/// The note `m` is nearest to: any, or one of `notes`. Midway between two, it stays the `old` one instead of flickering.
fn closest(m: f32, notes: &[u8], any: bool, old: Option<u8>) -> u8 {
    let off = |note: u8| (m - note as f32).abs();
    let (note, slack) = if any { (m.round().clamp(0.0, 127.0) as u8, 0.2) } else { (notes.iter().copied().min_by(|&a, &b| off(a).total_cmp(&off(b))).unwrap(), 0.5) };
    old.filter(|&old| off(old) < off(note) + slack && (any || notes.contains(&old))).unwrap_or(note)
}

/// Moves the needle towards `target`, equally fast at any frame rate: quickly when it is far off,
/// slowly when it is close, so small wobbles in the reading barely show.
fn glide(from: f32, target: f32, dt: f32) -> f32 {
    let far = ((target - from).abs() / 10.0).min(1.0);
    from + (target - from) * (1.0 - (-dt / (0.35 - 0.25 * far)).exp())
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.listen(ctx);
        self.track(ctx);
        self.stay_awake(ctx);
        self.show(ctx);
        self.mic.shown.store(self.tuning_now(), Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closest_note() {
        let guitar = [40, 45, 50, 55, 59, 64];
        assert_eq!(closest(47.4, &guitar, false, None), 45);
        assert_eq!(closest(47.6, &guitar, false, Some(45)), 45); // no flickering
        assert_eq!(closest(48.0, &guitar, false, Some(45)), 50);
        assert_eq!(closest(47.4, &guitar, true, None), 47);
        assert_eq!(closest(47.55, &guitar, true, Some(47)), 47);
        assert_eq!(closest(47.8, &guitar, true, Some(47)), 48);
    }

    #[test]
    fn auto_advance_goes_through_the_strings() {
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx, Platform::default());
        app.options.advance = true;
        let play = |app: &mut App, hz: f32, from: f64| {
            for i in 0..90 {
                app.hz.store(hz.to_bits(), Relaxed);
                let input = egui::RawInput { time: Some(from + i as f64 / 60.0), ..Default::default() };
                let _ = ctx.run(input, |ctx| app.track(ctx));
            }
        };
        play(&mut app, 82.0, 0.0); // 9 cents flat
        assert_eq!(app.lock, None);
        play(&mut app, 82.41, 10.0);
        assert_eq!((app.lock, app.note), (Some(45), None)); // E2 still rings, but A2 is next
        play(&mut app, 164.8, 15.0);
        assert_eq!(app.note, None); // so does its overtone
        for (hz, next) in [(110.0, Some(50)), (146.83, Some(55)), (196.0, Some(59)), (246.94, Some(64)), (329.63, None)] {
            play(&mut app, hz, 20.0 + hz as f64);
            assert_eq!(app.lock, next);
        }
    }

    #[test]
    fn newer() {
        for tag in ["v0.2.1", "v0.10.0", "v1.0.0"] {
            assert!(crate::newer(tag, "0.2.0"), "{tag}");
        }
        // Without a release, GitHub's redirect ends in "releases".
        for tag in ["v0.2.0", "v0.1.9", "0.3.0", "v0.3", "v0.3.0-beta", "v0.3.0.1", "v0.256.0", "releases", ""] {
            assert!(!crate::newer(tag, "0.2.0"), "{tag}");
        }
        assert!(!crate::newer(concat!("v", env!("CARGO_PKG_VERSION")), env!("CARGO_PKG_VERSION")));
    }
}
