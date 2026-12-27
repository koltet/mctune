//! The metronome's clicks, played on a thread of their own that owns the audio stream, as in mic.rs. The clicks
//! are counted in samples, so they stay even however busy the UI is.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use eframe::egui;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const BPM: std::ops::RangeInclusive<u32> = 30..=250;
pub const BEATS: std::ops::RangeInclusive<u32> = 1..=12;

enum Message {
    Start,
    Stop,
    /// From the stream of this number: Android closed it, for example to switch to headphones.
    Lost(u32),
}

struct State {
    playing: bool,
    error: Option<String>,
    send: Sender<Message>,
}

/// When each beat is heard and its place in the bar, oldest first.
type Beats = Arc<Mutex<VecDeque<(Instant, u32)>>>;

#[derive(Clone)]
pub struct Metronome {
    state: Arc<Mutex<State>>,
    bpm: Arc<AtomicU32>,
    beats: Arc<AtomicU32>, // in a bar
    heard: Beats,
    ctx: egui::Context,
}

impl Metronome {
    pub fn new(ctx: egui::Context) -> Self {
        let (send, messages) = channel();
        let metronome = Self {
            state: Arc::new(Mutex::new(State { playing: false, error: None, send })),
            bpm: Arc::new(AtomicU32::new(100)),
            beats: Arc::new(AtomicU32::new(4)),
            heard: Beats::default(),
            ctx,
        };
        let worker = metronome.clone();
        std::thread::spawn(move || worker.run(messages));
        metronome
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    pub fn playing(&self) -> bool {
        self.state().playing
    }

    pub fn error(&self) -> Option<String> {
        self.state().error.clone()
    }

    pub fn start(&self) {
        let mut state = self.state();
        (state.playing, state.error) = (true, None);
        let _ = state.send.send(Message::Start);
    }

    pub fn stop(&self) {
        let mut state = self.state();
        state.error = None;
        if std::mem::take(&mut state.playing) {
            let _ = state.send.send(Message::Stop);
        }
    }

    pub fn bpm(&self) -> u32 {
        self.bpm.load(Relaxed)
    }

    /// Can change while playing.
    pub fn set_bpm(&self, bpm: u32) {
        self.bpm.store(bpm.clamp(*BPM.start(), *BPM.end()), Relaxed);
    }

    pub fn beats(&self) -> u32 {
        self.beats.load(Relaxed)
    }

    pub fn set_beats(&self, beats: u32) {
        self.beats.store(beats.clamp(*BEATS.start(), *BEATS.end()), Relaxed);
    }

    /// The place in the bar of the beat being heard, for the first half of it. Asks for a redraw when that changes.
    pub fn lit(&self) -> Option<u32> {
        if !self.playing() {
            return None;
        }
        let now = Instant::now();
        let mut heard = self.heard.lock().unwrap();
        while heard.get(1).is_some_and(|&(at, _)| at <= now) {
            heard.pop_front();
        }
        let flash = Duration::from_secs_f32(30.0 / self.bpm() as f32);
        let mut lit = None;
        for &(at, beat) in heard.iter().take(2) {
            if at > now {
                self.ctx.request_repaint_after(at - now);
            } else if now < at + flash {
                lit = Some(beat);
                self.ctx.request_repaint_after(at + flash - now);
            }
        }
        lit
    }

    fn run(&self, messages: Receiver<Message>) {
        let mut stream = None;
        let mut number = 0;
        for message in messages {
            match message {
                Message::Lost(from) if from != number || stream.is_none() => continue,
                Message::Start | Message::Lost(_) => {}
                Message::Stop => {
                    stream = None;
                    continue;
                }
            }
            drop(stream.take()); // before the queue is cleared, as it still adds to it
            self.heard.lock().unwrap().clear();
            number += 1;
            match speaker(|device, config| self.open(device, config, number)) {
                Ok(opened) => stream = Some(opened),
                Err(e) => {
                    let mut state = self.state();
                    // Unless told to stop meanwhile.
                    if state.playing {
                        (state.playing, state.error) = (false, Some(e.to_string()));
                    }
                    self.ctx.request_repaint();
                }
            }
        }
    }

    fn open(&self, device: &cpal::Device, config: &cpal::StreamConfig, number: u32) -> Result<cpal::Stream, Box<dyn std::error::Error>> {
        let rate = config.sample_rate.0 as f32;
        let channels = config.channels as usize;
        let mut clicks = Clicks::new(rate);
        let (shared, lost) = (self.clone(), self.state().send.clone());
        let stream = device.build_output_stream(
            config,
            move |data: &mut [f32], info: &cpal::OutputCallbackInfo| {
                let time = info.timestamp();
                let delay = time.playback.duration_since(&time.callback).unwrap_or_default();
                let (bpm, beats) = (shared.bpm(), shared.beats());
                for (i, frame) in data.chunks_mut(channels).enumerate() {
                    let (sample, beat) = clicks.next(bpm, beats);
                    frame.fill(sample);
                    if let Some(beat) = beat {
                        let delay = delay + Duration::from_secs_f32(i as f32 / rate);
                        shared.heard.lock().unwrap().push_back((Instant::now() + delay, beat));
                        shared.ctx.request_repaint_after(delay);
                    }
                }
            },
            move |e| {
                eprintln!("audio error: {e}");
                let _ = lost.send(Message::Lost(number));
            },
            None,
        )?;
        stream.play()?;
        Ok(stream)
    }
}

/// Opens the speaker with `open`.
pub fn speaker(open: impl Fn(&cpal::Device, &cpal::StreamConfig) -> Result<cpal::Stream, Box<dyn std::error::Error>>) -> Result<cpal::Stream, Box<dyn std::error::Error>> {
    let device = cpal::default_host().default_output_device().ok_or("No speaker found")?;
    if cfg!(target_os = "android") {
        // As for the microphone, finding cpal's default takes dozens of calls into Java.
        let config = cpal::StreamConfig { channels: 1, sample_rate: cpal::SampleRate(48000), buffer_size: cpal::BufferSize::Default };
        if let Ok(stream) = open(&device, &config) {
            return Ok(stream);
        }
    }
    open(&device, &device.default_output_config()?.into())
}

/// Makes the sound, one sample at a time.
struct Clicks {
    rate: f32,
    phase: f64, // of the way to the next beat
    next: u32,  // the next beat's place in the bar
    since: f32, // seconds since the last beat
    accent: bool,
}

impl Clicks {
    fn new(rate: f32) -> Self {
        Self { rate, phase: 1.0, next: 0, since: f32::MAX, accent: false }
    }

    /// The next sample, and the beat's place in the bar if one starts here.
    fn next(&mut self, bpm: u32, beats: u32) -> (f32, Option<u32>) {
        let mut beat = None;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            let place = if self.next < beats { self.next } else { 0 }; // the bar may have become shorter
            self.next = place + 1;
            self.since = 0.0;
            self.accent = place == 0 && beats > 1;
            beat = Some(place);
        }
        self.phase += bpm as f64 / 60.0 / self.rate as f64;
        let sample = click(self.since, self.accent);
        self.since += 1.0 / self.rate;
        (sample, beat)
    }
}

/// A short, fading beep, higher on the first beat of a bar. Phone speakers are loudest around these pitches.
fn click(t: f32, accent: bool) -> f32 {
    if t > 0.08 {
        return 0.0;
    }
    let hz = if accent { 2000.0 } else { 1300.0 };
    let attack = (t / 0.001).min(1.0); // no pop
    0.8 * attack * (-t / 0.012).exp() * (std::f32::consts::TAU * hz * t).sin()
}

/// Works out a tempo from taps.
#[derive(Default)]
pub struct Taps(Vec<f64>);

impl Taps {
    /// A tap at `now` seconds; the tempo, from the second tap on.
    pub fn tap(&mut self, now: f64) -> Option<u32> {
        // A pause longer than the slowest beat starts a new count.
        if self.0.last().is_some_and(|last| now - last > 60.0 / *BPM.start() as f64 + 0.5) {
            self.0.clear();
        }
        self.0.push(now);
        if self.0.len() > 6 {
            self.0.remove(0);
        }
        let beats = self.0.len() - 1;
        (beats > 0 && now > self.0[0]).then(|| (60.0 * beats as f64 / (now - self.0[0])).round() as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The samples at which beats start, and their places in the bar.
    fn beats(clicks: &mut Clicks, samples: usize, bpm: u32, bar: u32) -> Vec<(usize, u32)> {
        (0..samples).filter_map(|i| clicks.next(bpm, bar).1.map(|beat| (i, beat))).collect()
    }

    #[test]
    fn keeps_time() {
        for bpm in [30, 97, 120, 250] {
            let found = beats(&mut Clicks::new(48000.0), 48000 * 60, bpm, 4);
            assert!(found.len().abs_diff(bpm as usize) <= 1, "{bpm}: {}", found.len());
            for (i, &(at, beat)) in found.iter().enumerate() {
                let exact = i as f64 * 48000.0 * 60.0 / bpm as f64;
                assert!((at as f64 - exact).abs() <= 2.0, "{bpm}: beat {i} at {at}, not {exact}");
                assert_eq!(beat, i as u32 % 4);
            }
        }
    }

    #[test]
    fn a_shorter_bar_starts_over() {
        let mut clicks = Clicks::new(48000.0);
        beats(&mut clicks, 24000 * 5, 120, 6);
        let places: Vec<u32> = beats(&mut clicks, 24000 * 4, 120, 3).iter().map(|b| b.1).collect();
        assert_eq!(places, [0, 1, 2, 0]);
    }

    #[test]
    fn clicks_are_clean() {
        for accent in [false, true] {
            let sound: Vec<f32> = (0..4800).map(|i| click(i as f32 / 48000.0, accent)).collect();
            let peak = sound.iter().fold(0.0f32, |a, s| a.max(s.abs()));
            assert!(peak > 0.5 && peak < 1.0, "{peak}");
            assert_eq!(sound[0], 0.0);
            assert!(sound[3700].abs() < 0.01); // faded out before it is cut off
        }
    }

    #[test]
    fn tapping_sets_the_tempo() {
        let mut taps = Taps::default();
        assert_eq!(taps.tap(10.0), None);
        assert_eq!(taps.tap(10.5), Some(120));
        assert_eq!(taps.tap(11.02), Some(118));
        assert_eq!(taps.tap(20.0), None);
        assert_eq!(taps.tap(21.0), Some(60));
    }
}
