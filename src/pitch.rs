//! YIN pitch detection with the difference function computed via FFT (O(n log n)).
//!
//! Several strings ringing at once have no common period for YIN to find. So each pluck is noticed by the rise
//! of new peaks in the spectrum (as in Böck and Widmer's SuperFlux), the spectrum from just before it is
//! subtracted, and the period of what remains, the new string, is found by autocorrelation, corrected for the
//! window (Boersma) and taking the first of the highest peaks (McLeod and Wyvill).
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};
use rustfft::{num_complex::Complex32, Fft, FftPlanner};
use std::collections::VecDeque;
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
    wide: Arc<dyn RealToComplex<f32>>, // twice the window, so its autocorrelation doesn't wrap round
    back: Arc<dyn ComplexToReal<f32>>,
    signal: Vec<f32>,
    b: Vec<Complex32>,
    long: Vec<f32>,              // Hann, over the whole window
    long_acf: Vec<f32>,          // its autocorrelation
    spectra: VecDeque<Vec<f32>>, // power spectra of the last readings, newest first
    before: Vec<f32>,            // the one from just before the last pluck
    around: Vec<f32>,            // the loudest of it near each frequency
    since: usize,                // readings since that pluck
    last: Option<f32>,
}

/// Readings a pluck takes to fill enough of the window. The spectrum from before it is a few readings older.
const SETTLE: usize = 3;
const HISTORY: usize = 7;
/// Decaying strings can still beat upwards, so this much of the old power is taken off.
const OVER: f32 = 1.5;

impl Detector {
    /// Window holds at least 4 periods of `min_hz`, so low bass strings resolve cleanly, and at least
    /// 0.15 s, so neighbouring sounds a few Hz away do too.
    pub fn new(sr: f32, min_hz: f32, max_hz: f32, strings: &[f32]) -> Self {
        let n = (4.0 * sr / min_hz).max(0.15 * sr) as usize;
        let n = n.next_power_of_two();
        let mut planner = FftPlanner::new();
        let fft = planner.plan_fft_forward(n);
        let ifft = planner.plan_fft_inverse(n);
        let mut planner = RealFftPlanner::new();
        let (wide, back) = (planner.plan_fft_forward(2 * n), planner.plan_fft_inverse(2 * n));
        let scratch_len = [fft.get_inplace_scratch_len(), ifft.get_inplace_scratch_len(), wide.get_scratch_len(), back.get_scratch_len()].into_iter().max().unwrap();
        let mut scratch = vec![Complex32::default(); scratch_len];
        let hann = |len: usize| (0..len).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * (i as f32 + 0.5) / len as f32).cos()).collect::<Vec<f32>>();
        let long = hann(n);
        let mut signal = vec![0.0; 2 * n];
        signal[..n].copy_from_slice(&long);
        let mut b = wide.make_output_vec();
        wide.process_with_scratch(&mut signal, &mut b, &mut scratch).unwrap();
        b.iter_mut().for_each(|v| *v = v.norm_sqr().into());
        back.process_with_scratch(&mut b, &mut signal, &mut scratch).unwrap();
        let long_acf = signal[..n / 2].iter().map(|v| v / signal[0]).collect();
        Self {
            sr,
            n,
            min_lag: ((sr / max_hz) as usize).max(2),
            max_lag: ((sr / min_hz) as usize).min(n / 2 - 2),
            fft,
            ifft,
            a: vec![Complex32::default(); n],
            scratch,
            d: vec![0.0; n / 2],
            cm: vec![0.0; n / 2],
            hann: hann(n - n / 4),
            level: 0.0,
            strings: strings.to_vec(),
            wide,
            back,
            signal,
            b,
            long,
            long_acf,
            spectra: VecDeque::with_capacity(HISTORY),
            before: vec![0.0; n + 1],
            around: vec![0.0; n + 1],
            since: usize::MAX / 2,
            last: None,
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

    /// Whether a new pluck showed up in the last window given to `detect`.
    pub fn plucked(&self) -> bool {
        self.since == 0
    }

    /// Fundamental in Hz of the last string plucked, or None for silence / unpitched sound. `x.len()` must equal
    /// `window()`, and successive windows must overlap for plucks to be noticed.
    pub fn detect(&mut self, x: &[f32]) -> Option<f32> {
        assert_eq!(x.len(), self.n);
        self.level = (x.iter().map(|v| v * v).sum::<f32>() / self.n as f32).sqrt();
        self.watch_for_pluck(x);
        if self.level < 1e-3 {
            self.last = None;
            return None; // below about -60 dBFS RMS
        }
        let hz = match self.added_period() {
            Some(hz) => Some(self.settle(x, hz, true)),
            None if self.since < SETTLE => return None, // too early to tell the new string from the old ones
            None => self.common_pitch(x).or_else(|| self.still(x)),
        };
        self.last = hz;
        hz
    }

    /// Updates the spectra, and starts afresh from the one before if many of the peaks are new.
    fn watch_for_pluck(&mut self, x: &[f32]) {
        let n = self.n;
        for (s, (&x, &w)) in self.signal.iter_mut().zip(x.iter().zip(&self.long)) {
            *s = x * w;
        }
        self.signal[n..].fill(0.0);
        self.wide.process_with_scratch(&mut self.signal, &mut self.b, &mut self.scratch).unwrap();
        let mut now = if self.spectra.len() == HISTORY { self.spectra.pop_back().unwrap() } else { vec![0.0; n + 1] };
        for (p, v) in now.iter_mut().zip(&self.b) {
            *p = v.norm_sqr();
        }
        self.since += 1;
        if let Some(old) = self.spectra.get(2) {
            let top = (6000.0 / self.sr * n as f32) as usize; // 3 kHz
            let floor = 1e-4 * now[4..top].iter().copied().fold(0.0, f32::max);
            let (mut risen, mut all) = (0.0, 0.0);
            for k in (4..top).filter(|&k| now[k] > floor && now[k] >= now[k - 1] && now[k] >= now[k + 1]) {
                // The loudest nearby, so that vibrato doesn't count.
                let was = old[k - 3..=k + 3].iter().copied().fold(0.0, f32::max).sqrt();
                risen += (now[k].sqrt() - 1.2 * was).max(0.0);
                all += now[k].sqrt();
            }
            if risen > 0.2 * all && self.since > 8 {
                self.since = 0;
                self.before.copy_from_slice(self.spectra.back().unwrap());
                for (k, around) in self.around.iter_mut().enumerate() {
                    *around = self.before[k.saturating_sub(2)..=(k + 2).min(n)].iter().copied().fold(0.0, f32::max);
                }
            }
        }
        self.spectra.push_front(now);
    }

    /// Frequency, by autocorrelation, of what the last pluck added, if that is clear and still loud enough.
    fn added_period(&mut self) -> Option<f32> {
        let now = &self.spectra[0];
        let (mut all, mut new) = (0.0, 0.0);
        for ((b, &now), &was) in self.b.iter_mut().zip(now).zip(&self.around) {
            let p = (now - OVER * was).max(0.0);
            all += now;
            new += p;
            *b = p.into();
        }
        if new <= 0.1 * all {
            return None;
        }
        self.back.process_with_scratch(&mut self.b, &mut self.signal, &mut self.scratch).unwrap();
        for t in 1..=self.max_lag + 1 {
            self.d[t] = self.signal[t] / self.signal[0] / self.long_acf[t];
        }
        let d = &self.d;
        let peaks = || (self.min_lag..=self.max_lag).filter(|&t| d[t] > d[t - 1] && d[t] >= d[t + 1]);
        let best = peaks().map(|t| d[t]).fold(0.0, f32::max);
        if best < 0.7 {
            return None;
        }
        let t = peaks().find(|&t| d[t] > 0.9 * best)?;
        let (a, b, c) = (d[t - 1], d[t], d[t + 1]);
        Some(self.sr / (t as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)))
    }

    /// The last reading's note, followed by its partials alone, if they still make up much of the sound.
    fn still(&self, x: &[f32]) -> Option<f32> {
        let last = self.last?;
        let partials = self.partials(x, last);
        let real = real(&partials);
        // A partial of amplitude 1 has a level of half the length of `hann`: a quarter from each of two stretches.
        let amplitude = |p: &Partial| 2.0 * p.level / self.hann.len() as f32;
        let power: f32 = partials.iter().zip(real).filter(|(_, real)| *real).map(|(p, _)| amplitude(p).powi(2) / 2.0).sum();
        let hz = fundamental(&partials, last);
        let enough = real.iter().filter(|&&r| r).count() >= 3 && power > 0.3 * self.level.powi(2);
        (enough && (hz / last - 1.0).abs() < 0.01).then_some(hz)
    }

    /// Fundamental by YIN of everything that sounds.
    fn common_pitch(&mut self, x: &[f32]) -> Option<f32> {
        let (n, h) = (self.n, self.n / 2);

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

        Some(self.settle(x, hz, false))
    }

    /// The exact pitch near `hz`. If `added`, only what the last pluck added counts.
    fn settle(&self, x: &[f32], hz: f32, added: bool) -> f32 {
        // A loud overtone or background sound can still put that a 2nd or 3rd harmonic off. Of the pitches
        // it could be, take the lowest whose own overtones are really there.
        let range = self.sr / self.max_lag as f32..=self.sr / self.min_lag as f32;
        for ratio in [1.0 / 3.0, 0.5, 1.0, 2.0, 3.0] {
            if range.contains(&(hz * ratio)) {
                let mut partials = self.partials(x, hz * ratio);
                if added {
                    for (i, p) in partials.iter_mut().enumerate() {
                        p.level *= self.share_added(hz * ratio * (i + 1) as f32);
                    }
                }
                // Easier to believe for a pitch near one of the strings.
                let near = self.strings.iter().any(|s| (hz * ratio / s - 1.0).abs() < 0.03);
                // The autocorrelation's peak is never above the pitch, so 1 is the last one to try there.
                if is_fundamental(&partials, if near { 0.08 } else { 0.4 }) || added && ratio == 1.0 {
                    return fundamental(&partials, hz * ratio);
                }
            }
        }
        hz
    }

    /// How much of the amplitude around `hz` came with the last pluck, from 0 to 1.
    fn share_added(&self, hz: f32) -> f32 {
        let k = (hz * 2.0 * self.n as f32 / self.sr).round() as usize;
        if k < 2 || k + 2 > self.n {
            return 1.0;
        }
        let sum = |spectrum: &[f32]| spectrum[k - 2..=k + 2].iter().sum::<f32>();
        (1.0 - OVER * sum(&self.before) / sum(&self.spectra[0]).max(f32::MIN_POSITIVE)).max(0.0).sqrt()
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
            let (a, b) = self.correlate(x, step);
            let moved = (b * a.conj() * Complex32::from_polar(1.0, -step * hop as f32)).arg();
            let partial = Partial { level: a.norm() + b.norm(), hz: near + moved / hop as f32 * self.sr / std::f32::consts::TAU / k };
            if i == 0 && (partial.hz / hz - 1.0).abs() < 0.01 {
                near = partial.hz; // aims the higher ones better
            }
            partial
        })
    }

    /// `x`, from its start and from a quarter of the window later, against a tone turning by `step` a sample.
    fn correlate(&self, x: &[f32], step: f32) -> (Complex32, Complex32) {
        // Eight samples at a time, in plain arrays, which the compiler turns into SIMD.
        const L: usize = 8;
        let mut phase = [[0.0f32; L]; 2];
        for i in 0..L {
            (phase[1][i], phase[0][i]) = (-step * i as f32).sin_cos();
        }
        let (sin, cos) = (-step * L as f32).sin_cos();
        let mut sums = [[0.0f32; L]; 4];
        let x2 = &x[self.n / 4..];
        for ((w, x), x2) in self.hann.chunks_exact(L).zip(x.chunks_exact(L)).zip(x2.chunks_exact(L)) {
            for i in 0..L {
                let (re, im) = (phase[0][i], phase[1][i]);
                let (a, b) = (w[i] * x[i], w[i] * x2[i]);
                sums[0][i] += re * a;
                sums[1][i] += im * a;
                sums[2][i] += re * b;
                sums[3][i] += im * b;
                phase[0][i] = re * cos - im * sin;
                phase[1][i] = re * sin + im * cos;
            }
        }
        let [a_re, a_im, b_re, b_im] = sums.map(|s| s.iter().sum());
        (Complex32::new(a_re, a_im), Complex32::new(b_re, b_im))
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
/// until there is a pluck or the sound gets louder, the note with the most (and loudest) readings stays.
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

    /// Adds a reading, its loudness and whether it is the first of a new pluck, and returns the steadied pitch,
    /// or None until there is one.
    pub fn push(&mut self, hz: Option<f32>, level: f32, plucked: bool) -> Option<f32> {
        if plucked && self.misses <= 3 {
            self.misses = 0; // keep showing the old note until the new one is clear
        }
        if plucked || level > 1.5 * self.quietest || self.misses > Self::FORGET {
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
        assert_eq!([110.0, 110.0].map(|hz| s.push(Some(hz), 1.0, false)), [None, None]);
        assert_eq!(s.push(Some(110.0), 1.0, false), Some(110.0));
        assert_eq!(s.push(Some(220.0), 1.0, false), Some(110.0));
        assert_eq!(s.push(Some(110.0), 1.0, false), Some(110.0));
        assert_eq!([None; 3].map(|hz| s.push(hz, 1.0, false)), [Some(110.0); 3]);
        assert_eq!(s.push(None, 1.0, false), None); // the note has ended
        assert_eq!(s.push(Some(146.8), 1.0, false), None); // and the next one starts afresh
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
                        steady.push(hz, det.level(), det.plucked())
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
        let mut play = |hz: f32, level: f32, times: usize| (0..times).map(|_| s.push(Some(hz), level, false)).last().unwrap();
        assert_eq!(play(247.0, 0.3, 30), Some(247.0));
        assert_ne!(play(100.0, 0.05, 40), Some(100.0)); // hum, once the string has faded
        assert_eq!(play(196.0, 0.3, 5), Some(196.0));
    }

    #[test]
    fn follows_the_string_plucked_last() {
        // All keep ringing, some are plucked softly, and E4 is the 4th harmonic of E2 and the 3rd of A2.
        let sr = 48000.0;
        let strings = [82.41, 110.0, 146.83, 196.0, 246.94, 329.63];
        let plucks = [(110.0, 1.0), (146.83, 0.4), (82.41, 1.0), (329.63, 0.7), (196.0, 0.4), (246.94, 0.6)];
        let mut x = vec![0.0; sr as usize * 9];
        for (i, &(f, loud)) in plucks.iter().enumerate() {
            let at = sr as usize * 3 / 2 * i;
            let len = x.len() - at;
            for (v, s) in x[at..].iter_mut().zip(string(sr, f, len, &mut (i as u32 + 1))) {
                *v += 0.3 * loud * s;
            }
        }
        let mut det = Detector::new(sr, 82.41 * 0.75, 329.63 * 1.35, &strings);
        let mut steady = Steady::default();
        let n = det.window();
        for start in (0..x.len() - n).step_by(1024) {
            let hz = det.detect(&x[start..start + n]);
            let got = steady.push(hz, det.level(), det.plucked());
            let (i, since) = ((start + n) / (sr as usize * 3 / 2), (start + n) % (sr as usize * 3 / 2));
            if since > sr as usize / 4 {
                let f = plucks[i].0;
                assert!(got.is_some_and(|got| cents(got, f).abs() < 10.0), "{f} Hz read as {got:?} {since} samples after its pluck");
            }
        }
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
