#[cfg(target_os = "android")]
mod android;
mod pitch;
mod presets;
mod theme;
mod ui;

pub use pitch::{Detector, Steady};
use presets::{midi_hz, Tuning, INSTRUMENTS};
use theme::Theme;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use eframe::egui;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};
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
}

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
        }
    }
}

pub fn run(options: eframe::NativeOptions, platform: Platform) -> eframe::Result {
    eframe::run_native("McTune", options, Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx, platform)))))
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: android_activity::AndroidApp) {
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
    picker: Option<ui::Picker>,
    inst: usize,
    tun: usize,
    lock: Option<u8>, // listen for this note only
    hz: Arc<AtomicU32>, // f32 bits from the audio thread; 0 = no pitch
    stream: Option<cpal::Stream>,
    lost: Arc<OnceLock<Instant>>, // when the system closed the stream
    error: Option<String>,
    asked: bool,
    denied: bool,
    string: Option<usize>,
    cents: f32,
    in_tune: bool,
    trace: VecDeque<(f64, f32)>, // time and cents, oldest first
    last: Instant,
}

/// How far off still counts as in tune, once there.
const IN_TUNE_CENTS: f32 = 5.0;

impl App {
    fn new(ctx: &egui::Context, mut platform: Platform) -> Self {
        let theme = Theme::new(platform.font_scale);
        theme.apply(ctx, platform.font.take());
        Self {
            platform,
            theme,
            logo: ui::logo(ctx),
            settings: false,
            picker: None,
            inst: 0,
            tun: 0,
            lock: None,
            hz: Arc::default(),
            stream: None,
            lost: Arc::default(),
            error: None,
            asked: false,
            denied: false,
            string: None,
            cents: 0.0,
            in_tune: false,
            trace: VecDeque::new(),
            last: Instant::now(),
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

    /// Starts listening afresh after a change of tuning or lock.
    fn retune(&mut self) {
        self.stream = None; // restarted next frame with a window sized for the new range
        self.string = None;
        self.in_tune = false;
        self.trace.clear();
        self.hz = Default::default(); // a new one, as the old stream may still have a reading to deliver
    }

    /// Releases the mic when backgrounded; reopens it (after permission) when back.
    fn listen(&mut self, ctx: &egui::Context) {
        if let Some(at) = self.lost.get() {
            // As when headphones are plugged in. Give the system a moment to finish.
            let wait = Duration::from_millis(500).saturating_sub(at.elapsed());
            if wait.is_zero() {
                self.stream = None;
                self.lost = Default::default(); // a new one, as the old stream may report again
            } else {
                ctx.request_repaint_after(wait);
            }
        }
        if !ctx.input(|i| i.focused) {
            self.stream = None;
            self.hz = Default::default();
        } else if self.stream.is_none() && self.error.is_none() {
            self.denied = !(self.platform.mic_permission)(!self.asked);
            if self.denied {
                self.asked = true;
                ctx.request_repaint_after(Duration::from_millis(500));
            } else {
                let strings = self.tuning().notes.iter().map(|&m| midi_hz(m as f32)).collect();
                match start_stream(self.range(), strings, self.hz.clone(), self.lost.clone(), ctx.clone()) {
                    Ok(s) => self.stream = Some(s),
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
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
        if self.string.is_some() {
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

fn start_stream((lo, hi): (f32, f32), strings: Vec<f32>, out: Arc<AtomicU32>, lost: Arc<OnceLock<Instant>>, ctx: egui::Context) -> Result<cpal::Stream, Box<dyn std::error::Error>> {
    let device = cpal::default_host().default_input_device().ok_or("No microphone found")?;
    let config: cpal::StreamConfig = device.default_input_config()?.into();
    let channels = config.channels as usize;
    let sr = config.sample_rate.0 as f32;
    let hop = 1024; // about 47 readings a second
    let waker = ctx.clone();
    let (send, blocks) = std::sync::mpsc::channel::<Vec<f32>>();
    // Not in the audio callback, which must return at once or sound is lost. Ends when the stream is dropped.
    std::thread::spawn(move || {
        let mut det = Detector::new(sr, lo, hi, &strings);
        let mut steady = Steady::default();
        let mut heard = vec![0.0f32; det.window()];
        let mut had = false;
        while let Ok(block) = blocks.recv() {
            // On a busy phone, catch up by skipping readings, not sound.
            for block in std::iter::once(block).chain(blocks.try_iter()) {
                heard.rotate_left(hop);
                let at = heard.len() - hop;
                heard[at..].copy_from_slice(&block);
            }
            let hz = det.detect(&heard);
            let hz = steady.push(hz, det.level(), det.plucked());
            out.store(hz.unwrap_or(0.0).to_bits(), Relaxed);
            if hz.is_some() || had {
                ctx.request_repaint();
            }
            had = hz.is_some();
        }
    });
    let on_error = move |e| {
        eprintln!("audio error: {e}");
        let _ = lost.set(Instant::now());
        waker.request_repaint();
    };
    let mut block = Vec::with_capacity(hop);
    let stream = device.build_input_stream(
        &config,
        move |data: &[f32], _: &cpal::InputCallbackInfo| {
            for frame in data.chunks(channels) {
                block.push(frame[0]);
                if block.len() == hop {
                    let _ = send.send(std::mem::replace(&mut block, Vec::with_capacity(hop)));
                }
            }
        },
        on_error,
        None,
    )?;
    stream.play()?;
    Ok(stream)
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.listen(ctx);
        self.track(ctx);
        self.show(ctx);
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
