//! Listens to the microphone and works out its pitch, on a thread of its own that owns the audio stream.
//! Opening and closing a stream can take a noticeable moment, which the UI must not wait for.
use crate::pitch::{Detector, Steady};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use eframe::egui;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Samples between readings: about 47 readings a second.
const HOP: usize = 1024;
/// What Android gives the system to finish, say, switching to headphones before the stream is reopened.
const REOPEN: Duration = Duration::from_millis(500);

/// What to listen for.
pub struct Target {
    pub range: (f32, f32), // Hz
    pub strings: Vec<f32>, // Hz
    pub hz: Arc<AtomicU32>, // where readings go, as f32 bits; 0 = no pitch
}

enum Message {
    Listen(Target),
    Stop,
    /// From the stream of this number, as an old one may still have something to say.
    Sound(u32, Vec<f32>),
    Lost(u32),
}

struct State {
    front: bool, // the app is in front, so it may listen
    listening: bool,
    error: Option<String>,
    send: Sender<Message>,
}

#[derive(Clone)]
pub struct Mic {
    state: Arc<Mutex<State>>,
    /// Whether readings are on screen, and so worth a redraw.
    pub shown: Arc<AtomicBool>,
}

impl Mic {
    pub fn new(ctx: egui::Context) -> Self {
        let (send, messages) = channel();
        let state = State { front: true, listening: false, error: None, send: send.clone() };
        let mic = Self { state: Arc::new(Mutex::new(state)), shown: Arc::new(AtomicBool::new(true)) };
        let worker = mic.clone();
        std::thread::spawn(move || worker.run(messages, send, ctx));
        mic
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    pub fn listening(&self) -> bool {
        self.state().listening
    }

    pub fn error(&self) -> Option<String> {
        self.state().error.clone()
    }

    pub fn clear_error(&self) {
        self.state().error = None;
    }

    /// Starts listening, or changes what for without a gap in the sound.
    pub fn listen(&self, target: Target) {
        let mut state = self.state();
        if state.front {
            state.listening = true;
            let _ = state.send.send(Message::Listen(target));
        }
    }

    /// Releases the microphone. An error is forgotten, so coming back tries again.
    pub fn stop(&self) {
        let mut state = self.state();
        state.error = None;
        if std::mem::take(&mut state.listening) {
            let _ = state.send.send(Message::Stop);
        }
    }

    /// Whether the app is in front. Leaving releases the microphone, though the UI no longer runs by then.
    pub fn set_front(&self, front: bool) {
        self.state().front = front;
        if !front {
            self.stop();
        }
    }

    fn run(&self, messages: Receiver<Message>, send: Sender<Message>, ctx: egui::Context) {
        let mut stream: Option<(cpal::Stream, f32)> = None; // and its sample rate
        let mut number = 0;
        let mut reopen: Option<Instant> = None;
        let mut target: Option<Target> = None;
        let mut ears: Option<(Detector, Steady)> = None;
        let mut heard: Vec<f32> = Vec::new(); // the latest sound, at least a window of it
        let mut had = false;
        loop {
            let first = match reopen {
                Some(at) => messages.recv_timeout(at.saturating_duration_since(Instant::now())),
                None => messages.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            let first = match first {
                Ok(message) => Some(message),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            // On a busy phone, catch up by skipping readings, not sound.
            let mut fresh = false;
            for message in first.into_iter().chain(messages.try_iter()) {
                match message {
                    Message::Listen(new) => {
                        target = Some(new);
                        ears = None; // made below, for the new range
                        fresh = stream.is_some(); // what was just played counts for the new target too
                    }
                    Message::Stop => (stream, target, ears, reopen, fresh) = (None, None, None, None, false),
                    Message::Sound(from, block) if from == number && !heard.is_empty() => {
                        heard.rotate_left(HOP);
                        let at = heard.len() - HOP;
                        heard[at..].copy_from_slice(&block);
                        fresh = true;
                    }
                    Message::Lost(from) if from == number && stream.is_some() => {
                        reopen = Some(Instant::now() + REOPEN);
                    }
                    Message::Sound(..) | Message::Lost(_) => {}
                }
            }
            if reopen.is_some_and(|at| at <= Instant::now()) {
                (stream, ears, reopen) = (None, None, None);
            }
            let Some(wanted) = &target else {
                had = false;
                continue;
            };
            if stream.is_none() {
                number += 1;
                heard.clear();
                fresh = false;
                match open(number, &send) {
                    Ok(opened) => stream = Some(opened),
                    Err(e) => {
                        wanted.hz.store(0, Relaxed);
                        target = None;
                        let mut state = self.state();
                        // Unless told to stop meanwhile.
                        if state.listening {
                            (state.listening, state.error) = (false, Some(e.to_string()));
                        }
                        ctx.request_repaint(); // to show the error
                        continue;
                    }
                }
            }
            let rate = stream.as_ref().unwrap().1;
            let (detector, steady) = ears.get_or_insert_with(|| {
                let (lo, hi) = wanted.range;
                (Detector::new(rate, lo, hi, &wanted.strings), Steady::default())
            });
            let window = detector.window();
            if heard.len() < window {
                heard.splice(0..0, vec![0.0; window - heard.len()]);
            }
            if !fresh {
                continue;
            }
            let hz = detector.detect(&heard[heard.len() - window..]);
            let hz = steady.push(hz, detector.level(), detector.plucked());
            wanted.hz.store(hz.unwrap_or(0.0).to_bits(), Relaxed);
            if (hz.is_some() || had) && self.shown.load(Relaxed) {
                ctx.request_repaint();
            }
            had = hz.is_some();
        }
    }
}

fn open(number: u32, send: &Sender<Message>) -> Result<(cpal::Stream, f32), Box<dyn std::error::Error>> {
    let device = cpal::default_host().default_input_device().ok_or("No microphone found")?;
    if cfg!(target_os = "android") {
        // One channel is all that is used, and 48 kHz is what phones record at. cpal's default is stereo at
        // 44.1 kHz, which Android has to convert to, and finding that default takes dozens of calls into Java.
        let config = cpal::StreamConfig { channels: 1, sample_rate: cpal::SampleRate(48000), buffer_size: cpal::BufferSize::Default };
        if let Ok(stream) = open_as(&device, &config, number, send) {
            return Ok((stream, 48000.0));
        }
    }
    let config: cpal::StreamConfig = device.default_input_config()?.into();
    Ok((open_as(&device, &config, number, send)?, config.sample_rate.0 as f32))
}

fn open_as(device: &cpal::Device, config: &cpal::StreamConfig, number: u32, send: &Sender<Message>) -> Result<cpal::Stream, Box<dyn std::error::Error>> {
    let channels = config.channels as usize;
    let (sound, lost) = (send.clone(), send.clone());
    let mut block = Vec::with_capacity(HOP);
    let stream = device.build_input_stream(
        config,
        move |data: &[f32], _: &cpal::InputCallbackInfo| {
            for frame in data.chunks(channels) {
                block.push(frame[0]);
                if block.len() == HOP {
                    let _ = sound.send(Message::Sound(number, std::mem::replace(&mut block, Vec::with_capacity(HOP))));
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
