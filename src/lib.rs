#[cfg(target_os = "android")]
mod android;
mod metronome;
mod mic;
mod pitch;
mod presets;
mod theme;
mod ui;

use presets::{midi_hz, Tuning, INSTRUMENTS};
use metronome::{Metronome, Taps};
use mic::{Mic, Target};
use theme::Theme;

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
    /// Whether to ignore sounds that aren't strings, and how to save that.
    pub focus: bool,
    pub save_focus: Box<dyn Fn(bool)>,
    /// The instrument and tuning last saved, if any, and how to save them.
    pub tuning: Option<String>,
    pub save_tuning: Box<dyn Fn(&str)>,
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
            focus: true,
            save_focus: Box::new(|_| ()),
            tuning: None,
            save_tuning: Box::new(|_| ()),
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
    inst: usize,
    tun: usize,
    lock: Option<u8>, // listen for this note only
    hz: Arc<AtomicU32>, // f32 bits from the microphone's thread; 0 = no pitch
    mic: Mic,
    asked: bool,
    denied: bool,
    string: Option<usize>,
    cents: f32,
    in_tune: bool,
    trace: VecDeque<(f64, f32)>, // time and cents, oldest first
    last: Instant, // when there was last a pitch
    awake: bool,
}

/// How far off still counts as in tune, once there.
const IN_TUNE_CENTS: f32 = 5.0;
/// How long the screen stays on after the last note or click: both hands are on the instrument, not the phone.
const AWAKE: Duration = Duration::from_secs(60);

impl App {
    fn new(ctx: &egui::Context, mut platform: Platform) -> Self {
        let theme = Theme::new(platform.font_scale);
        theme.apply(ctx, platform.font.take());
        let (inst, tun) = platform.tuning.take().and_then(|saved| presets::find(&saved)).unwrap_or((0, 0));
        let mic = Mic::new(ctx.clone());
        let metronome = Metronome::new(ctx.clone());
        let (left, clicks, waker) = (mic.clone(), metronome.clone(), ctx.clone());
        (platform.on_front)(Box::new(move |front| {
            left.set_front(front);
            if !front {
                clicks.stop();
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
            inst,
            tun,
            lock: None,
            hz: Arc::default(),
            mic,
            asked: false,
            denied: false,
            string: None,
            cents: 0.0,
            in_tune: false,
            trace: VecDeque::new(),
            last: Instant::now(),
            awake: false,
        }
    }

    fn tuning(&self) -> &'static Tuning {
        &INSTRUMENTS[self.inst].tunings[self.tun]
    }

    /// Lowest and highest pitch to listen for, in Hz.
    fn range(&self) -> (f32, f32) {
        let notes = self.tuning().notes.iter().map(|&m| m as f32);
        match self.lock {
            // Under an octave either way, so its octaves can't be mistaken for it.
            Some(m) => (midi_hz(m as f32 - 7.0), midi_hz(m as f32 + 7.0)),
            // About 5 semitones of slack either side so badly detuned strings still register.
            None => (midi_hz(notes.clone().fold(f32::MAX, f32::min)) * 0.75, midi_hz(notes.fold(0.0, f32::max)) * 1.35),
        }
    }

    /// Switches to another tuning and remembers it for the next launch.
    fn choose(&mut self, at: (usize, usize)) {
        (self.inst, self.tun) = at;
        self.lock = None;
        (self.platform.save_tuning)(&presets::saved(at));
        self.retune();
    }

    /// Starts afresh after a change of tuning, lock or focus.
    fn retune(&mut self) {
        self.string = None;
        self.in_tune = false;
        self.trace.clear();
        self.hz = Default::default(); // a new one, as there may still be a reading on its way to the old
        if self.mic.listening() {
            self.mic.listen(self.target());
        }
    }

    fn target(&self) -> Target {
        let strings = self.tuning().notes.iter().map(|&m| midi_hz(m as f32)).collect();
        Target { range: self.range(), strings, focus: self.platform.focus, hz: self.hz.clone() }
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
        self.picker.is_none() && !self.settings && !self.clicking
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

    /// Moves the needle and its trace towards the latest pitch.
    fn track(&mut self, ctx: &egui::Context) {
        let notes = self.tuning().notes;
        let hz = f32::from_bits(self.hz.load(Relaxed));
        let now = ctx.input(|i| i.time);
        if hz > 0.0 {
            let m = 69.0 + 12.0 * (hz / 440.0).log2();
            let off = |i: usize| (m - notes[i] as f32).abs();
            let mut i = (0..notes.len()).min_by(|&a, &b| off(a).total_cmp(&off(b))).unwrap();
            // Midway between two strings, stay on the current one instead of flickering.
            if let Some(old) = self.string.filter(|&old| off(old) < off(i) + 0.5) {
                i = old;
            }
            if let Some(locked) = self.lock.and_then(|m| notes.iter().position(|&n| n == m)) {
                i = locked;
            }
            let c = (m - notes[i] as f32) * 100.0;
            // Glide while on the same string; jump when the string changes.
            if self.string == Some(i) {
                let dt = ctx.input(|i| i.stable_dt).min(0.1);
                self.cents = glide(self.cents, c, dt);
            } else {
                self.cents = c;
                self.trace.clear();
            }
            self.string = Some(i);
            // Easier to stay in tune than to get there, so the colour doesn't flicker at the edge.
            self.in_tune = self.cents.abs() < if self.in_tune { IN_TUNE_CENTS } else { 3.0 };
            self.trace.push_back((now, self.cents));
            self.last = Instant::now();
        } else if self.last.elapsed() > Duration::from_secs(2) {
            self.string = None;
            self.in_tune = false;
            self.trace.clear();
        }
        while self.trace.front().is_some_and(|&(t, _)| now - t > ui::TRACE_SECS) {
            self.trace.pop_front();
        }
        if self.string.is_some() && self.tuning_now() {
            ctx.request_repaint(); // animate; when nothing is playing, the next pitch wakes us
        }
    }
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
    #[test]
    fn newer() {
        for tag in ["v0.2.1", "v0.10.0", "v1.0.0"] {
            assert!(super::newer(tag, "0.2.0"), "{tag}");
        }
        // Without a release, GitHub's redirect ends in "releases".
        for tag in ["v0.2.0", "v0.1.9", "0.3.0", "v0.3", "v0.3.0-beta", "v0.3.0.1", "v0.256.0", "releases", ""] {
            assert!(!super::newer(tag, "0.2.0"), "{tag}");
        }
        assert!(!super::newer(concat!("v", env!("CARGO_PKG_VERSION")), env!("CARGO_PKG_VERSION")));
    }
}
