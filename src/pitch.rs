//! YIN pitch detection with the difference function computed via FFT (O(n log n)).
use rustfft::{num_complex::Complex32, Fft, FftPlanner};
use std::sync::Arc;

pub struct Detector {
    sr: f32,
    n: usize,
    min_lag: usize,
    max_lag: usize,
    fft: Arc<dyn Fft<f32>>,
    ifft: Arc<dyn Fft<f32>>,
    a: Vec<Complex32>,
    scratch: Vec<Complex32>,
    d: Vec<f32>,
    cm: Vec<f32>,
    hann: Vec<f32>,
    level: f32,
    strings: Vec<f32>,
}

impl Detector {
    /// Window holds at least 4 periods of `min_hz`, so low bass strings resolve cleanly, and at least
    /// 0.15 s, so neighbouring sounds a few Hz away do too.
    pub fn new(sr: f32, min_hz: f32, max_hz: f32, strings: &[f32]) -> Self {
        let n = (4.0 * sr / min_hz).max(0.15 * sr) as usize;
        let n = n.next_power_of_two();
        let mut planner = FftPlanner::new();
        let fft = planner.plan_fft_forward(n);
        let ifft = planner.plan_fft_inverse(n);
        let scratch_len = fft.get_inplace_scratch_len().max(ifft.get_inplace_scratch_len());
        Self {
            sr,
            n,
            min_lag: ((sr / max_hz) as usize).max(2),
            max_lag: ((sr / min_hz) as usize).min(n / 2 - 2),
            fft,
            ifft,
            a: vec![Complex32::default(); n],
            scratch: vec![Complex32::default(); scratch_len],
            d: vec![0.0; n / 2],
            cm: vec![0.0; n / 2],
            hann: (0..n - n / 4).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * (i as f32 + 0.5) / (n - n / 4) as f32).cos()).collect(),
            level: 0.0,
            strings: strings.to_vec(),
        }
    }

    /// Samples `detect` expects.
    pub fn window(&self) -> usize {
        self.n
    }

    /// Loudness (RMS) of the last window given to `detect`.
    pub fn level(&self) -> f32 {
        self.level
    }

    /// Fundamental in Hz, or None for silence / unpitched sound. `x.len()` must equal `window()`.
    /// Allocation-free, so it is safe to call from the audio callback.
    pub fn detect(&mut self, x: &[f32]) -> Option<f32> {
        let (n, h) = (self.n, self.n / 2);
        assert_eq!(x.len(), n);
        self.level = (x.iter().map(|v| v * v).sum::<f32>() / n as f32).sqrt();
        if self.level < 1e-3 {
            return None; // below about -60 dBFS RMS
        }

        // Both real signals share one complex FFT, then conj(A)*B is split out by symmetry.
        // Cross term r(t) = sum_{j<h} x[j] x[j+t]: no circular wrap since j+t < n.
        for i in 0..n {
            self.a[i] = Complex32::new(if i < h { x[i] } else { 0.0 }, x[i]);
        }
        self.fft.process_with_scratch(&mut self.a, &mut self.scratch);
        for k in 0..=h {
            let m = (n - k) % n;
            let (zk, zm) = (self.a[k], self.a[m]);
            let p = (zk.conj() + zm) * (zk - zm.conj()) * Complex32::new(0.0, -0.25);
            self.a[k] = p;
            self.a[m] = p.conj();
        }
        self.ifft.process_with_scratch(&mut self.a, &mut self.scratch);

        // d(t) = sum (x[j] - x[j+t])^2 = e0 + et - 2 r(t), et slid in f64 to avoid drift.
        let e0: f64 = x[..h].iter().map(|&v| (v * v) as f64).sum();
        let mut et = e0;
        let inv_n = 1.0 / n as f64;
        let last = self.max_lag + 1;
        for t in 1..=last {
            et += (x[t + h - 1] * x[t + h - 1]) as f64 - (x[t - 1] * x[t - 1]) as f64;
            self.d[t] = (e0 + et - 2.0 * self.a[t].re as f64 * inv_n).max(0.0) as f32;
        }

        // Cumulative mean normalised difference: near 0 at the period and its multiples.
        const THRESHOLD: f32 = 0.15;
        let mut sum = 0.0f32;
        for t in 1..=last {
            sum += self.d[t];
            self.cm[t] = if sum > 0.0 { self.d[t] * t as f32 / sum } else { 1.0 };
        }
        let best = self.cm[self.min_lag..=self.max_lag].iter().copied().fold(f32::MAX, f32::min);
        if best >= THRESHOLD {
            return None;
        }
        // The period is the first dip about as deep as the deepest one: a fixed threshold can miss it and
        // land on a multiple. Take the dip's lowest point, as overtones put ripples on its way down.
        let limit = best + 0.1;
        let mut t = self.min_lag;
        let t = loop {
            t += self.cm[t..=self.max_lag].iter().position(|&v| v < limit)?;
            let end = t + self.cm[t..=self.max_lag].iter().position(|&v| v >= limit).unwrap_or(self.max_lag + 1 - t);
            let low = (t..end).min_by(|&a, &b| self.cm[a].total_cmp(&self.cm[b]))?;
            // At the edge of the range it is only the side of a dip that lies outside.
            if low > self.min_lag && low < self.max_lag {
                break low;
            }
            if end > self.max_lag {
                return None;
            }
            t = end;
        };

        // Parabolic interpolation on the raw difference for sub-sample period.
        let (s0, s1, s2) = (self.d[t - 1], self.d[t], self.d[t + 1]);
        let denom = s0 - 2.0 * s1 + s2;
        let shift = if denom.abs() > f32::EPSILON { 0.5 * (s0 - s2) / denom } else { 0.0 };
        let hz = self.sr / (t as f32 + shift.clamp(-1.0, 1.0));

        // A loud overtone or background sound can still put that a 2nd or 3rd harmonic off. Of the pitches
        // it could be, take the lowest whose own overtones are really there.
        let range = self.sr / self.max_lag as f32..=self.sr / self.min_lag as f32;
        for ratio in [1.0 / 3.0, 0.5, 1.0, 2.0, 3.0] {
            if range.contains(&(hz * ratio)) {
                let partials = self.partials(x, hz * ratio);
                // Easier to believe for a pitch near one of the strings.
                let near = self.strings.iter().any(|s| (hz * ratio / s - 1.0).abs() < 0.03);
                if is_fundamental(&partials, if near { 0.08 } else { 0.4 }) {
                    return Some(fundamental(&partials, hz * ratio));
                }
            }
        }
        Some(hz)
    }

    /// Strength and exact frequency of the first partials of `hz`, from how far each one's phase moves
    /// between two overlapping stretches of `x`.
    fn partials(&self, x: &[f32], hz: f32) -> [Partial; PARTIALS] {
        let hop = self.n / 4;
        let mut near = hz;
        std::array::from_fn(|i| {
            let k = (i + 1) as f32;
            let step = std::f32::consts::TAU * near * k / self.sr;
            if step > 3.0 {
                return Partial::default();
            }
            let turn = Complex32::from_polar(1.0, -step);
            let (mut a, mut b, mut phase) = (Complex32::default(), Complex32::default(), Complex32::new(1.0, 0.0));
            for (j, &w) in self.hann.iter().enumerate() {
                a += phase * (w * x[j]);
                b += phase * (w * x[j + hop]);
                phase *= turn;
            }
            let moved = (b * a.conj() * Complex32::from_polar(1.0, -step * hop as f32)).arg();
            let partial = Partial { level: a.norm() + b.norm(), hz: near + moved / hop as f32 * self.sr / std::f32::consts::TAU / k };
            if i == 0 && (partial.hz / hz - 1.0).abs() < 0.01 {
                near = partial.hz; // aims the higher ones better
            }
            partial
        })
    }
}

const PARTIALS: usize = 6;

#[derive(Clone, Copy, Default)]
struct Partial {
    level: f32,
    hz: f32, // divided by its number, so all agree on an ideal string
}

/// Keeps the partials that are loud enough and where a string's would be.
fn real(partials: &[Partial; PARTIALS]) -> [bool; PARTIALS] {
    let loudest = partials.iter().fold(0.0, |m: f32, p| m.max(p.level));
    // Each is judged against the loudest one's frequency; 0.9 % is 15 cents.
    let hz = partials.iter().find(|p| p.level == loudest).unwrap().hz;
    partials.map(|p| p.level > 0.04 * loudest && (p.hz / hz - 1.0).abs() < 0.009)
}

/// Whether the partials belong to their first one, rather than all being multiples of a higher note: those
/// that can't be need at least `share` of the loudest one's strength.
fn is_fundamental(partials: &[Partial; PARTIALS], share: f32) -> bool {
    let real = real(partials);
    let loudest = partials.iter().fold(0.0, |m: f32, p| m.max(p.level));
    [2, 3].iter().all(|m| (1..=PARTIALS).filter(|k| k % m != 0 && real[k - 1]).map(|k| partials[k - 1].level).sum::<f32>() > share * loudest)
}

/// The first partial's frequency, from all of them: a string's stiffness makes partial k sharp in
/// proportion to k², so a line through hz against k² - 1 meets 0 at the first one.
fn fundamental(partials: &[Partial; PARTIALS], fallback: f32) -> f32 {
    let mut real = real(partials);
    loop {
        let (mut w, mut wx, mut wy, mut wxx, mut wxy) = (0.0f32, 0.0, 0.0, 0.0, 0.0);
        let points = || (0..PARTIALS).filter(|&i| real[i]).map(|i| (((i + 1) * (i + 1) - 1) as f32, partials[i].hz / fallback - 1.0, ((i + 1) as f32 * partials[i].level).powi(2)));
        for (x, y, weight) in points() {
            w += weight;
            wx += weight * x;
            wy += weight * y;
            wxx += weight * x * x;
            wxy += weight * x * y;
        }
        if w == 0.0 {
            return fallback;
        }
        let spread = w * wxx - wx * wx;
        let slope = if spread > 1e-3 * w * w { ((w * wxy - wx * wy) / spread).clamp(0.0, 1e-4) } else { 0.0 };
        let first = (wy - slope * wx) / w;
        // Drop the partial that fits worst, if badly: something else is sounding there.
        let miss = |i: usize| (partials[i].hz / fallback - 1.0 - first - slope * ((i + 1) * (i + 1) - 1) as f32).abs();
        let worst = (0..PARTIALS).filter(|&i| real[i]).max_by(|&a, &b| miss(a).total_cmp(&miss(b)));
        match worst {
            Some(i) if miss(i) > 0.0012 && real.iter().filter(|&&r| r).count() > 2 => real[i] = false,
            _ => return fallback * (1.0 + first),
        }
    }
}

/// Turns raw readings into a steady one: decides which note was plucked, then takes the median of its
/// last few readings.
///
/// As a string fades, hum and other strings can take over the reading. But a new note needs a new pluck, so
/// until the sound gets louder again, the note with the most (and loudest) readings stays.
#[derive(Default)]
pub struct Steady {
    recent: [f32; 9],
    len: usize,
    misses: usize,
    notes: [(f32, f32); 4], // latest Hz and total loudness of each note heard since the pluck
    quietest: f32,          // since the pluck
}

impl Steady {
    /// Readings (about 1.5 s) without the plucked note after which any note is accepted again.
    const FORGET: usize = 70;

    /// Adds a reading and its loudness, and returns the steadied pitch, or None until there is one.
    pub fn push(&mut self, hz: Option<f32>, level: f32) -> Option<f32> {
        if level > 1.5 * self.quietest || self.misses > Self::FORGET {
            self.notes = Default::default();
            self.quietest = level;
        }
        self.quietest = self.quietest.min(level);

        let hz = hz.filter(|&hz| {
            // 5 % is most of a semitone: the same note, perhaps being tuned.
            let same = |note: f32| (hz / note - 1.0).abs() < 0.05;
            let i = self.notes.iter().position(|n| same(n.0)).unwrap_or_else(|| {
                let least = (0..self.notes.len()).min_by(|&a, &b| self.notes[a].1.total_cmp(&self.notes[b].1)).unwrap();
                self.notes[least] = (hz, 0.0);
                least
            });
            self.notes[i].0 = hz;
            self.notes[i].1 += level;
            self.notes.iter().all(|n| n.1 <= self.notes[i].1)
        });

        if let Some(hz) = hz {
            if self.len > 0 && (hz / self.recent[0] - 1.0).abs() > 0.05 {
                self.len = 0; // another note: don't mix the two
            }
            self.recent.rotate_right(1);
            self.recent[0] = hz;
            self.len = (self.len + 1).min(self.recent.len());
            self.misses = 0;
        } else {
            self.misses += 1;
            if self.misses > 3 {
                self.len = 0;
            }
        }
        if self.len < 3 {
            return None;
        }
        let mut sorted = self.recent;
        let sorted = &mut sorted[..self.len];
        sorted.sort_unstable_by(f32::total_cmp);
        Some(sorted[self.len / 2])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steady_ignores_strays_and_short_gaps() {
        let mut s = Steady::default();
        assert_eq!([110.0, 110.0].map(|hz| s.push(Some(hz), 1.0)), [None, None]);
        assert_eq!(s.push(Some(110.0), 1.0), Some(110.0));
        assert_eq!(s.push(Some(220.0), 1.0), Some(110.0));
        assert_eq!(s.push(Some(110.0), 1.0), Some(110.0));
        assert_eq!([None; 3].map(|hz| s.push(hz, 1.0)), [Some(110.0); 3]);
        assert_eq!(s.push(None, 1.0), None); // the note has ended
        assert_eq!(s.push(Some(146.8), 1.0), None); // and the next one starts afresh
    }

    fn cents(a: f32, b: f32) -> f32 {
        1200.0 * (a / b).log2()
    }

    /// Plucked-string-like: 8 harmonics at 1/k, exponential decay, a little noise.
    fn string(sr: f32, f: f32, n: usize, seed: &mut u32) -> Vec<f32> {
        (0..n)
            .map(|i| {
                let t = i as f32 / sr;
                let tone: f32 = (1..=8)
                    .map(|k| (std::f32::consts::TAU * f * k as f32 * t).sin() / k as f32)
                    .sum();
                *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = (*seed >> 8) as f32 / (1 << 24) as f32 - 0.5;
                0.3 * tone * (-t * 1.5).exp() + 0.01 * noise
            })
            .collect()
    }

    #[test]
    fn accurate_across_bass_and_guitar_range() {
        let mut seed = 1;
        for sr in [44100.0, 48000.0] {
            // B0 (5-string bass) .. E5 (violin), plus off-pitch values
            for f in [30.87, 41.2, 55.0, 73.42, 82.41, 98.0, 146.83, 196.0, 246.94, 329.63, 440.0, 659.25, 100.3, 211.7] {
                let mut det = Detector::new(sr, f * 0.75, f * 1.35, &[]);
                let x = string(sr, f, det.window(), &mut seed);
                let got = det.detect(&x).unwrap_or_else(|| panic!("no pitch for {f} Hz @ {sr}"));
                assert!(cents(got, f).abs() < 0.5, "{f} Hz @ {sr}: got {got} ({:+.2} cents)", cents(got, f));
            }
        }
    }

    #[test]
    fn no_octave_error_with_wide_range() {
        let mut seed = 7;
        for f in [41.2, 82.41, 110.0, 329.63] {
            let mut det = Detector::new(48000.0, 25.0, 1400.0, &[]);
            let x = string(48000.0, f, det.window(), &mut seed);
            let got = det.detect(&x).unwrap();
            assert!(cents(got, f).abs() < 1.0, "{f}: got {got}");
        }
    }

    #[test]
    fn light_hum_causes_no_octave_jumps() {
        // Standard guitar's range. As B3 and E4 fade, hum once made them read an octave or more low.
        let sr = 48000.0;
        for f in [246.94, 329.63] {
            for pluck in 1..=6 {
                let mut seed = pluck * 7919;
                let mut x = string(sr, f, sr as usize * 2, &mut seed);
                for (i, v) in x.iter_mut().enumerate() {
                    let hum = |h: f32| (std::f32::consts::TAU * h * i as f32 / sr + pluck as f32 * 0.7 + h).sin();
                    *v += 0.004 * [100.0, 150.0, 200.0, 250.0].map(hum).iter().sum::<f32>();
                }
                let mut det = Detector::new(sr, 82.41 * 0.75, 329.63 * 1.35, &[82.41, 110.0, 146.83, 196.0, 246.94, 329.63]);
                let mut steady = Steady::default();
                let n = det.window();
                for start in (0..x.len() - n).step_by(1024) {
                    if let Some(got) = {
                        let hz = det.detect(&x[start..start + n]);
                        steady.push(hz, det.level())
                    } {
                        assert!(cents(got, f).abs() < 100.0, "{f} Hz read as {got}, {start} samples into pluck {pluck}");
                    }
                }
            }
        }
    }

    #[test]
    fn exact_despite_stiffness_and_a_loud_overtone() {
        // Overtone k of a stiff string is sharp by about k², and phones' mics make the 2nd louder than the 1st.
        let sr = 48000.0;
        for f in [82.41f32, 110.0, 146.83, 246.94] {
            let mut det = Detector::new(sr, 82.41 * 0.75, 329.63 * 1.35, &[f]);
            let partial = |k: f32| (f * k * (1.0 + 5e-5 * (k * k - 1.0)), if k == 2.0 { 0.3 } else { 0.06 });
            let x: Vec<f32> = (0..det.window())
                .map(|i| (1..=8).map(|k| partial(k as f32)).map(|(hz, a)| a * (std::f32::consts::TAU * hz * i as f32 / sr).sin()).sum())
                .collect();
            let got = det.detect(&x).unwrap();
            assert!(cents(got, f).abs() < 0.5, "{f} Hz read as {got}");
        }
    }

    #[test]
    fn a_new_note_needs_a_new_pluck() {
        let mut s = Steady::default();
        let mut play = |hz: f32, level: f32, times: usize| (0..times).map(|_| s.push(Some(hz), level)).last().unwrap();
        assert_eq!(play(247.0, 0.3, 30), Some(247.0));
        assert_ne!(play(100.0, 0.05, 40), Some(100.0)); // hum, once the string has faded
        assert_eq!(play(196.0, 0.3, 5), Some(196.0));
    }

    #[test]
    fn silence_and_noise_give_none() {
        let mut det = Detector::new(48000.0, 60.0, 450.0, &[]);
        assert_eq!(det.detect(&vec![0.0; det.window()]), None);
        let mut s = 3u32;
        let noise: Vec<f32> = (0..det.window())
            .map(|_| {
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                (s >> 8) as f32 / (1 << 24) as f32 - 0.5
            })
            .collect();
        assert_eq!(det.detect(&noise), None);
    }
}
