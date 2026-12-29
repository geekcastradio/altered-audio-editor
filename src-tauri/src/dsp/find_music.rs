// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (c) The GeekCast Radio Network, LLC.
// This file is part of Altered Audio Editor.

//! Find Music: where a recording has music in it, also under somebody talking.
//!
//! It is plain arithmetic, with no model. Two things tell music from speech:
//! - Notes hold. A played or sung note stays at one pitch for a while, so in a picture of the
//!   spectrum it is a level line. A voice glides all the time. For each stretch of a few seconds it
//!   counts how often each pitch stands out from its neighbours; pitches that stand out much more
//!   often than those beside them are held notes. (The measure is the "continuous frequency
//!   activation" of Seyerlehner, Pohle, Schedl and Widmer, 2007, written here from its description.)
//! - A beat repeats. For drums with no notes it looks for a steady pulse and its repeats.
//!
//! A steady hum is a level line too, so pitches that are there nearly all of the time at nearly the
//! same level are left out.

use realfft::RealFftPlanner;

const WINDOW: usize = 1024;
const HOP: usize = 256;
/// About the rate the work is done at: notes and beats show well below 5 kHz.
const TARGET: f64 = 11_500.0;
/// The bins looked at, about 55 Hz to 4.5 kHz.
const FIRST: usize = 5;
const LAST: usize = 400;
const BINS: usize = LAST - FIRST;
const WORDS: usize = BINS.div_ceil(64);
/// How far a bin has to stand out from the average of its neighbours, in dB.
const STANDS_OUT: f32 = 6.0;
/// Quieter than about -70 dBFS in one bin is noise or nothing (a full-scale tone reads 48).
const QUIET: f32 = -22.0;
/// Frames in the stretch each reading looks at (about 4.5 seconds), and between readings.
const BLOCK: usize = 200;
const STEP: usize = 20;
/// Frames the beat is looked for in, about 8 seconds.
const BEAT: usize = 344;
/// Readings the result is smoothed over, about 6 seconds.
const SMOOTH: usize = 13;
const SHORTEST: f64 = 4.0;

/// How sure it has to be. More finds quieter music and more things that are not music.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sense {
    Careful,
    Normal,
    Thorough,
}

impl Sense {
    fn limit(self) -> f32 {
        match self {
            Sense::Careful => 1.9,
            Sense::Normal => 1.7,
            Sense::Thorough => 1.55,
        }
    }
}

/// A stretch with music in it, in seconds from the start of what was read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Found {
    pub start: f64,
    pub end: f64,
    /// 1.5 is a guess, 2 is likely, 2.5 and more is plain.
    pub strength: f32,
}

/// Takes a recording a piece at a time, so a long show does not have to fit in memory.
pub struct Finder {
    /// Samples skipped for each one kept, and the filter before that.
    every: usize,
    taps: Vec<f32>,
    raw: Vec<f32>,
    rate: f64,
    kept: Vec<f32>,
    fft: std::sync::Arc<dyn realfft::RealToComplex<f32>>,
    hann: Vec<f32>,
    /// For each frame, which bins stand out.
    marks: Vec<[u64; WORDS]>,
    /// For each bin, how often it stood out at each level (2 dB wide, from `QUIET`).
    levels: Vec<[u32; 64]>,
    before: Vec<f32>,
    onsets: Vec<f32>,
}

impl Finder {
    pub fn new(rate: u32) -> Self {
        let every = ((f64::from(rate) / TARGET).round() as usize).max(1);
        let half = every * 12;
        let taps: Vec<f32> = (0..=half * 2)
            .map(|i| {
                let x = i as f64 - half as f64;
                let cut = 0.45 / every as f64;
                let sinc = if x == 0.0 {
                    2.0 * cut
                } else {
                    (std::f64::consts::TAU * cut * x).sin() / (std::f64::consts::PI * x)
                };
                let w = 0.5 + 0.5 * (std::f64::consts::PI * x / (half as f64 + 1.0)).cos();
                (sinc * w) as f32
            })
            .collect();
        let hann = (0..WINDOW)
            .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / WINDOW as f32).cos())
            .collect();
        Self {
            every,
            raw: vec![0.0; half],
            taps,
            rate: f64::from(rate) / every as f64,
            kept: Vec::new(),
            fft: RealFftPlanner::<f32>::new().plan_fft_forward(WINDOW),
            hann,
            marks: Vec::new(),
            levels: vec![[0; 64]; BINS],
            before: Vec::new(),
            onsets: Vec::new(),
        }
    }

    pub fn push(&mut self, mono: &[f32]) {
        if self.every == 1 {
            self.kept.extend_from_slice(mono);
        } else {
            self.raw.extend_from_slice(mono);
            let mut at = 0;
            while at + self.taps.len() <= self.raw.len() {
                let part = &self.raw[at..at + self.taps.len()];
                self.kept
                    .push(part.iter().zip(&self.taps).map(|(a, b)| a * b).sum());
                at += self.every;
            }
            self.raw.drain(..at);
        }
        self.frames();
    }

    fn frames(&mut self) {
        let mut at = 0;
        let mut out = self.fft.make_output_vec();
        let mut buf = vec![0.0f32; WINDOW];
        while at + WINDOW <= self.kept.len() {
            for ((b, x), w) in buf.iter_mut().zip(&self.kept[at..]).zip(&self.hann) {
                *b = x * w;
            }
            at += HOP;
            if self.fft.process(&mut buf, &mut out).is_err() {
                continue;
            }
            let db: Vec<f32> = out
                .iter()
                .map(|c| 20.0 * (c.norm() + 1e-6).log10())
                .collect();
            self.frame(&db);
        }
        self.kept.drain(..at);
    }

    fn frame(&mut self, db: &[f32]) {
        let mut marks = [0u64; WORDS];
        // The average of the 21 bins around each one, kept up as it goes.
        let around = |k: usize| -> f32 {
            let (a, b) = (k.saturating_sub(10), (k + 11).min(db.len()));
            db[a..b].iter().sum::<f32>() / (b - a) as f32
        };
        for n in 0..BINS {
            let k = n + FIRST;
            if db[k] > QUIET && db[k] - around(k) > STANDS_OUT {
                marks[n / 64] |= 1 << (n % 64);
                let level = ((db[k] - QUIET) / 2.0) as usize;
                self.levels[n][level.min(63)] += 1;
            }
        }
        self.marks.push(marks);
        let rise = |a: &f32, b: &f32| (a - b).max(0.0);
        let on = if self.before.is_empty() {
            0.0
        } else {
            let now = db[2..370].iter().zip(&self.before[2..370]);
            now.map(|(a, b)| rise(a, b)).sum::<f32>() / 368.0
        };
        self.onsets.push(on);
        self.before = db.to_vec();
    }

    /// Bins that are there nearly all the time and hardly change in level: a hum, not a note.
    fn steady(&self) -> [u64; WORDS] {
        let mut out = [0u64; WORDS];
        let frames = self.marks.len();
        if (frames * HOP) as f64 / self.rate < 8.0 {
            return out;
        }
        for (n, levels) in self.levels.iter().enumerate() {
            let there: u32 = levels.iter().sum();
            if (there as f32) < 0.85 * frames as f32 {
                continue;
            }
            // Half of the time within one step (2 dB) of its usual level.
            let usual = (0..64).max_by_key(|i| levels[*i]).unwrap_or(0);
            let near: u32 = levels[usual.saturating_sub(1)..(usual + 2).min(64)]
                .iter()
                .sum();
            if near * 2 >= there {
                for m in n.saturating_sub(3)..(n + 4).min(BINS) {
                    out[m / 64] |= 1 << (m % 64);
                }
            }
        }
        out
    }

    /// How much like held notes the frames `from..to` are, 0 to 5.
    fn held(&self, from: usize, to: usize, steady: &[u64; WORDS]) -> f32 {
        let mut often = [0.0f32; BINS];
        for m in &self.marks[from..to] {
            for (w, bits) in m.iter().enumerate() {
                let mut bits = bits & !steady[w];
                while bits != 0 {
                    let n = w * 64 + bits.trailing_zeros() as usize;
                    often[n] += 1.0;
                    bits &= bits - 1;
                }
            }
        }
        let all = (to - from).max(1) as f32;
        // How far each peak rises above the lower of the dips beside it. The five best count.
        let mut best = [0.0f32; 5];
        for k in 1..BINS - 1 {
            if often[k] < often[k - 1] || often[k] <= often[k + 1] {
                continue;
            }
            let mut l = k;
            while l > 0 && often[l - 1] <= often[l] {
                l -= 1;
            }
            let mut r = k;
            while r < BINS - 1 && often[r + 1] <= often[r] {
                r += 1;
            }
            let tall = (often[k] - often[l].min(often[r])) / all;
            if tall > best[0] {
                best[0] = tall;
                best.sort_by(f32::total_cmp);
            }
        }
        best.iter().sum()
    }

    /// How steady a pulse there is around frame `at`, 0 to 1.
    fn pulse(&self, at: usize) -> f32 {
        let part =
            &self.onsets[at.saturating_sub(BEAT / 2)..(at + BEAT / 2).min(self.onsets.len())];
        if part.len() < 200 {
            return 0.0;
        }
        // Without its slow drift.
        let flat: Vec<f32> = (0..part.len())
            .map(|i| {
                let a = &part[i.saturating_sub(21)..(i + 22).min(part.len())];
                part[i] - a.iter().sum::<f32>() / a.len() as f32
            })
            .collect();
        let mean = flat.iter().sum::<f32>() / flat.len() as f32;
        let like = |lag: usize| -> f32 {
            let b = &flat[lag..];
            flat.iter()
                .zip(b)
                .map(|(x, y)| (x - mean) * (y - mean))
                .sum()
        };
        let own = like(0) + 1e-9;
        let all: Vec<f32> = (0..148.min(flat.len())).map(|l| like(l) / own).collect();
        let near = |a: usize, b: usize| all[a..b].iter().copied().fold(f32::MIN, f32::max);
        (11..48)
            .filter(|l| 3 * l + 4 < all.len())
            .map(|l| {
                near(l - 1, l + 2)
                    .min(near(2 * l - 2, 2 * l + 3))
                    .min(near(3 * l - 3, 3 * l + 4))
            })
            .fold(0.0, f32::max)
    }

    /// The readings, one for each `STEP` frames, before smoothing.
    fn readings(&self) -> Vec<f32> {
        let n = self.marks.len();
        let steady = self.steady();
        (0..=n.saturating_sub(BLOCK / 2))
            .step_by(STEP)
            .map(|a| {
                let middle = (a + BLOCK / 4).min(n);
                // Always a whole stretch, also at the ends: a shorter one reads too high.
                let from = middle
                    .saturating_sub(BLOCK / 2)
                    .min(n.saturating_sub(BLOCK));
                let held = self.held(from, (from + BLOCK).min(n), &steady);
                let pulse = self.pulse(middle);
                if pulse >= 0.2 {
                    held.max(1.0 + 4.0 * pulse)
                } else {
                    held
                }
            })
            .collect()
    }

    /// Where the music is.
    pub fn finish(self, sense: Sense) -> Vec<Found> {
        // Less than this is no stretch to judge.
        if self.marks.len() < BLOCK / 2 {
            return Vec::new();
        }
        let raw = self.readings();
        let last = raw.len() - 1;
        let half = SMOOTH / 2;
        let smooth: Vec<f32> = (0..raw.len())
            .map(|i| {
                let at = |k: usize| raw[(i + k).saturating_sub(half).min(last)];
                let mut w: Vec<f32> = (0..SMOOTH).map(at).collect();
                w.sort_by(f32::total_cmp);
                w[half]
            })
            .collect();
        let frame = HOP as f64 / self.rate;
        let whole = (self.marks.len() * HOP + WINDOW - HOP) as f64 / self.rate;
        let (on, off) = (sense.limit(), sense.limit() - 0.25);
        let mut out: Vec<Found> = Vec::new();
        let mut i = 0;
        while i < smooth.len() {
            if smooth[i] < on {
                i += 1;
                continue;
            }
            let (mut a, mut b) = (i, i);
            while a > 0 && smooth[a - 1] >= off {
                a -= 1;
            }
            while b < last && smooth[b + 1] >= off {
                b += 1;
            }
            let mut inside = raw[a..=b].to_vec();
            inside.sort_by(f32::total_cmp);
            let time = |r: usize, add: usize| (r * STEP + add) as f64 * frame;
            let found = Found {
                start: if a == 0 { 0.0 } else { time(a, BLOCK / 4) },
                end: if b == last {
                    whole
                } else {
                    time(b, BLOCK / 4).min(whole)
                },
                strength: inside[inside.len() / 2],
            };
            match out.last_mut() {
                // A gap shorter than a reading can tell is no gap.
                Some(l) if found.start - l.end < 2.0 => {
                    l.end = found.end;
                    l.strength = l.strength.max(found.strength);
                }
                _ => out.push(found),
            }
            i = b + 1;
        }
        out.retain(|f| f.end - f.start >= SHORTEST);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 44_100;

    struct Dice(u32);
    impl Dice {
        fn next(&mut self) -> f32 {
            self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (self.0 >> 8) as f32 / 8_388_608.0 - 1.0
        }
    }

    /// Something like a voice: syllables with a pitch that glides, and hiss between them.
    fn talk(seconds: usize) -> Vec<f32> {
        let mut d = Dice(7);
        let mut out = Vec::new();
        while out.len() < seconds * RATE as usize {
            // Every phrase sits at its own height, and every syllable glides and has its own vowel.
            let base = 150.0 * (1.0 + 0.35 * d.next());
            for _ in 0..5 {
                let long = (RATE as f32 * (0.14 + 0.06 * (d.next() + 1.0))) as usize;
                let (from, to) = (base * (1.0 + 0.3 * d.next()), base * (1.0 + 0.3 * d.next()));
                let vowel = 700.0 + 400.0 * d.next();
                let mut phase = 0.0f32;
                for i in 0..long {
                    let t = i as f32 / long as f32;
                    let pitch = from + (to - from) * t;
                    phase += std::f32::consts::TAU * pitch / RATE as f32;
                    let voice: f32 = (1..24)
                        .map(|h| {
                            let far = (pitch * h as f32 - vowel) / 500.0;
                            (phase * h as f32).sin() / (1.0 + far * far)
                        })
                        .sum();
                    out.push(voice * 0.06 * (std::f32::consts::PI * t).sin());
                }
                for _ in 0..long / 2 {
                    out.push(d.next() * 0.02);
                }
            }
            for _ in 0..RATE / 3 {
                out.push(d.next() * 0.002);
            }
        }
        out.truncate(seconds * RATE as usize);
        out
    }

    /// Chords that change every two seconds.
    fn chords(seconds: usize) -> Vec<f32> {
        let sets = [
            [220.0, 277.2, 329.6],
            [196.0, 246.9, 293.7],
            [174.6, 220.0, 261.6],
        ];
        (0..seconds * RATE as usize)
            .map(|i| {
                let t = i as f32 / RATE as f32;
                let set = sets[(t / 2.0) as usize % 3];
                let note = |f: f32| {
                    (1..5)
                        .map(|h| (std::f32::consts::TAU * f * h as f32 * t).sin() / h as f32)
                        .sum::<f32>()
                };
                set.iter().map(|f| note(*f)).sum::<f32>() * 0.08
            })
            .collect()
    }

    fn look(x: &[f32], sense: Sense) -> Vec<Found> {
        let mut f = Finder::new(RATE);
        // In uneven pieces, as it is read.
        for p in x.chunks(70_001) {
            f.push(p);
        }
        f.finish(sense)
    }

    #[test]
    fn talk_alone_has_no_music() {
        assert_eq!(look(&talk(40), Sense::Normal), Vec::new());
    }

    #[test]
    fn music_under_talk_is_found_where_it_is() {
        let mut x = talk(60);
        let m = chords(20);
        for (i, v) in m.iter().enumerate() {
            x[20 * RATE as usize + i] += v * 0.3;
        }
        let got = look(&x, Sense::Normal);
        assert_eq!(got.len(), 1, "{got:?}");
        assert!((got[0].start - 20.0).abs() < 3.0, "{got:?}");
        // It would rather go on too long than leave quiet music out at the end.
        assert!((37.0..50.0).contains(&got[0].end), "{got:?}");
    }

    #[test]
    fn a_beat_with_no_notes_is_found() {
        let mut d = Dice(3);
        let x: Vec<f32> = (0..20 * RATE as usize)
            .map(|i| {
                let into = (i % (RATE as usize / 2)) as f32 / RATE as f32;
                d.next() * 0.4 * (-into * 30.0).exp()
            })
            .collect();
        assert_eq!(look(&x, Sense::Normal).len(), 1);
    }

    #[test]
    fn hum_silence_and_short_bits_are_no_music() {
        let mut x = talk(40);
        for (i, v) in x.iter_mut().enumerate() {
            let t = i as f32 / RATE as f32;
            for h in [1.0, 2.0, 3.0] {
                *v += (std::f32::consts::TAU * 60.0 * h * t).sin() * 0.01 / h;
            }
        }
        assert_eq!(look(&x, Sense::Careful), Vec::new());
        assert_eq!(
            look(&vec![0.0; 20 * RATE as usize], Sense::Thorough),
            Vec::new()
        );
        assert_eq!(look(&chords(1), Sense::Thorough), Vec::new());
        assert_eq!(look(&[], Sense::Thorough), Vec::new());
    }

    /// A check by hand: `FIND_MUSIC=file.wav cargo test --release real_file -- --ignored --nocapture`.
    #[ignore = "reads a file named in FIND_MUSIC"]
    #[test]
    fn real_file() {
        for name in std::env::var("FIND_MUSIC").unwrap().split(',') {
            let mut w = hound::WavReader::open(name).unwrap();
            let s = w.spec();
            let all: Vec<f32> = w
                .samples::<i16>()
                .map(|v| f32::from(v.unwrap()) / 32768.0)
                .collect();
            let mono: Vec<f32> = all
                .chunks(s.channels as usize)
                .map(|c| c.iter().sum::<f32>() / c.len() as f32)
                .collect();
            for sense in [Sense::Careful, Sense::Normal, Sense::Thorough] {
                let mut f = Finder::new(s.sample_rate);
                f.push(&mono);
                let got: Vec<String> = f
                    .finish(sense)
                    .iter()
                    .map(|f| format!("{:.0}-{:.0}({:.1})", f.start, f.end, f.strength))
                    .collect();
                println!("{name} {sense:?} {}", got.join(" "));
            }
        }
    }
}
