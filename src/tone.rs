//! Plays a string's note to tune to by ear, on a thread of its own that owns the audio stream, as in metronome.rs.
use crate::metronome::speaker;
use cpal::traits::{DeviceTrait, StreamTrait};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

/// How long a note sounds.
pub const LENGTH: Duration = Duration::from_millis(2500);

#[derive(Clone)]
pub struct Tone(Sender<Option<f32>>);

impl Tone {
    pub fn new() -> Self {
        let (send, notes) = channel();
        std::thread::spawn(move || run(notes));
        Self(send)
    }

    /// Plays a note of `hz`, instead of any still sounding.
    pub fn play(&self, hz: f32) {
        let _ = self.0.send(Some(hz));
    }

    pub fn stop(&self) {
        let _ = self.0.send(None);
    }
}

fn run(notes: Receiver<Option<f32>>) {
    let mut stream = None;
    loop {
        let note = if stream.is_some() { notes.recv_timeout(LENGTH + Duration::from_millis(500)) } else { notes.recv().map_err(|_| RecvTimeoutError::Disconnected) };
        if note == Err(RecvTimeoutError::Disconnected) {
            return;
        }
        let Some(hz) = notes.try_iter().last().unwrap_or(note.unwrap_or(None)) else {
            stream = None;
            continue;
        };
        drop(stream.take());
        match speaker(|device, config| open(device, config, hz)) {
            Ok(opened) => stream = Some(opened),
            Err(e) => eprintln!("can't play a note: {e}"),
        }
    }
}

fn open(device: &cpal::Device, config: &cpal::StreamConfig, hz: f32) -> Result<cpal::Stream, Box<dyn std::error::Error>> {
    let channels = config.channels as usize;
    let mut sound = pluck(hz, config.sample_rate.0 as f32).into_iter();
    let stream = device.build_output_stream(
        config,
        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
            for frame in data.chunks_mut(channels) {
                frame.fill(sound.next().unwrap_or(0.0));
            }
        },
        |e| eprintln!("audio error: {e}"),
        None,
    )?;
    stream.play()?;
    Ok(stream)
}

/// Something like a plucked string. Its overtones let even low notes be heard on a phone's small speaker.
fn pluck(hz: f32, rate: f32) -> Vec<f32> {
    let length = LENGTH.as_secs_f32();
    let overtones = (1..=10).map(|k| k as f32).take_while(|k| k * hz < 0.45 * rate);
    let total: f32 = overtones.clone().map(|k| 1.0 / k).sum();
    (0..(length * rate) as usize)
        .map(|i| {
            let t = i as f32 / rate;
            // Phase in f64, or it would drift out of tune.
            let turns = i as f64 * hz as f64 / rate as f64;
            let sum: f32 = overtones.clone().map(|k| ((turns * k as f64).fract() as f32 * std::f32::consts::TAU).sin() * (-t * (0.6 + 0.4 * k)).exp() / k).sum();
            let ends = (t / 0.005).min((length - t) / 0.1).min(1.0); // no pops
            0.9 * ends * sum / total
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::Listener;

    #[test]
    fn is_in_tune() {
        for hz in [30.87, 82.41, 110.0, 329.63, 659.26] {
            let sound = pluck(hz, 48000.0);
            assert!(sound.iter().all(|s| s.abs() < 1.0));
            assert!(sound[0].abs() < 0.01 && sound[sound.len() - 1].abs() < 0.01);
            let mut ears = Listener::new(48000.0, (hz * 0.7, hz * 1.4), &[hz], true);
            let n = ears.window();
            let heard = (0..40).filter_map(|i| ears.hear(&sound[i * 1024..i * 1024 + n])).last().unwrap();
            assert!((1200.0 * (heard / hz).log2()).abs() < 0.5, "{hz} heard as {heard}");
        }
    }
}
