//! Bounded acquisition for the supported asynchronous text formats, not a universal signal identifier.
//! A 256-point audio spectrum finds the tone pair; six shared matched-filter banks test the rates.
//! Only small framing readers are multiplied for polarity and alphabet. Everything lives inside the
//! existing decoder union. Events fit the old (epoch, byte) queue's four-byte padded entries.
use super::{BAUD, Config, Demod, SHIFT, symbol};
use udsp::{fft, trig::{cos_sin, phase_step}};
// Named ranges remain in zero-wait flash: these checks run in the DSP interrupt.
static CROSS_PERIOD: core::ops::RangeInclusive<u32> = 4096..=40960;
static HIGH_TONE: core::ops::RangeInclusive<u16> = 500..=2950;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Status { #[default] Searching, Tones, Possible, Locked, Manual }
impl Status {
    pub fn from_event(event: u16) -> Self {
        match event & 15 { 1 => Self::Tones, 2 => Self::Possible, 3 => Self::Locked, 4 => Self::Manual, _ => Self::Searching }
    }
}

// Self-identifying words: characters (0..255), format (1), high tone (2), acquisition state (3).
pub const FORMAT: u16 = 0x1000;
pub const TONE: u16 = 0x2000;
pub const STATE: u16 = 0x3000;

pub struct Receiver { manual: Demod, auto: Auto, automatic: bool, announced: bool }
impl Receiver {
    pub const EMPTY: Self = Self { manual: Demod::EMPTY, auto: Auto::EMPTY, automatic: true, announced: false };
    pub fn reset(&mut self, config: Config, automatic: bool) {
        self.manual.reset(config); self.auto.reset(); self.automatic = automatic; self.announced = false;
    }
    pub fn push(&mut self, block: &[i16], mut out: impl FnMut(u16)) {
        if !self.announced {
            out(STATE | if self.automatic { Status::Searching } else { Status::Manual } as u16);
            self.announced = true;
        }
        if self.automatic { self.auto.push(block, &mut out); }
        else { self.manual.push(block, |b| out(b as u16)); }
    }
}

struct Probe {
    frame: [i16; 256], power: [u32; 128], smooth: [u32; 128],
    crossings: [u32; 2], clock: u32, previous: i16, have: u8,
    sum: i32, dec: u8, used: u16, stable: u8, high: u16, shift: u8,
}
impl Probe {
    const EMPTY: Self = Self { frame: [0; 256], power: [0; 128], smooth: [0; 128], crossings: [0; 2], clock: 0, previous: 0, have: 0, sum: 0, dec: 0, used: 0, stable: 0, high: 0, shift: 0 };
    fn push(&mut self, x: i16) -> Option<(u16, u8)> {
        self.clock = self.clock.wrapping_add(256);
        // Fast FSK broadens the spectrum. Two-cycle periods refine each spectral peak without
        // mistaking its data sidebands for another shift. The spectrum still supplies the purity gate.
        if self.previous <= 0 && x > 0 {
            let fraction = (-(self.previous as i32) * 256 / (x as i32 - self.previous as i32)) as u32;
            let at = self.clock.wrapping_sub(256).wrapping_add(fraction);
            if self.have == 2 {
                let period = at.wrapping_sub(self.crossings[0]);
                if CROSS_PERIOD.contains(&period) {
                    let hz = (12_288_000 + period / 2) / period;
                    let k = ((hz + 12) / 25) as usize;
                    // Between spectra, reuse the power workspace as (frequency sum << 8) | count.
                    if k <= 120 && (self.power[k] & 255) < 250 { self.power[k] += (hz << 8) | 1; }
                }
            }
            self.crossings = [self.crossings[1], at]; self.have = (self.have + 1).min(2);
        }
        self.previous = x;
        self.sum += x as i32; self.dec += 1;
        if self.dec != 4 { return None; }
        self.dec = 0;
        let i = self.used as usize;
        let (c, _) = cos_sin(i * 16);
        self.frame[i] = (((self.sum >> 2) * (32767 - c)) >> 16) as i16; // boxcar / 4, Hann / 2
        self.sum = 0; self.used += 1;
        if self.used != 256 { return None; }
        self.used = 0;
        let result = self.analyse(); self.power.fill(0); result
    }
    #[inline(never)]
    fn analyse(&mut self) -> Option<(u16, u8)> {
        let first = (12usize..121).max_by_key(|&k| self.power[k] & 255).unwrap_or(12);
        let second = (12usize..121).filter(|&k| k.abs_diff(first) >= 4).max_by_key(|&k| self.power[k] & 255).unwrap_or(12);
        let crossing_peaks = [first, second].map(|k| {
            let bins = &self.power[k - 1..=k + 1];
            let count: u32 = bins.iter().map(|p| p & 255).sum();
            let sum: u32 = bins.iter().map(|p| p >> 8).sum();
            (((sum + count / 2) / count.max(1)) as u16, count)
        });
        fft::cfft(&mut self.frame, 128);
        let power = &mut self.power;
        fft::real_power(&self.frame, 128, 12, 1, 115, |k, p| { power[k] = (p >> 8).min(u32::MAX as u64) as u32; });
        let sum: u64 = self.power[12..127].iter().map(|&v| v as u64).sum();
        for k in 12..127 {
            let value = if sum >= 100 { (self.power[k] as u64 * 65536 / sum) as u32 } else { 0 };
            self.smooth[k] = self.smooth[k] * 7 / 8 + value;
        }
        if sum < 100 { self.stable = 0; return None; }
        let first = (22usize..126).max_by_key(|&k| self.smooth[k]).unwrap_or(22);
        let second = (12usize..126).filter(|&k| k.abs_diff(first) >= 5).max_by_key(|&k| self.smooth[k]).unwrap_or(12);
        let peak = self.smooth[first]; let other = self.smooth[second];
        let total: u64 = self.smooth[12..127].iter().map(|&v| v as u64).sum();
        let neighbourhood = |k: usize, radius: usize| self.smooth[k.saturating_sub(radius).max(12)..=(k + radius).min(126)].iter().map(|&v| v as u64).sum::<u64>();
        let radius = if first.abs_diff(second) >= 12 && (neighbourhood(first, 1) + neighbourhood(second, 1)) * 100 < total * 60 { 4 } else { 1 };
        if other * 12 < peak || (neighbourhood(first, radius) + neighbourhood(second, radius)) * 100 < total * 60 {
            self.stable = 0; return None;
        }
        let hz = |k: usize| {
            if radius > 1 {
                let bins = k.saturating_sub(radius).max(12)..=(k + radius).min(126);
                let sum: u64 = bins.clone().map(|i| self.smooth[i] as u64).sum();
                let moment: u64 = bins.map(|i| i as u64 * self.smooth[i] as u64).sum();
                return ((moment * 6000 + sum * 128) / (sum.max(1) * 256)) as u16;
            }
            let (l, c, r) = (self.smooth[k - 1] as i64, self.smooth[k] as i64, self.smooth[k + 1] as i64);
            let den = 2 * (2 * c - l - r);
            let offset = if den > 0 { ((r - l) * 1024 / den).clamp(-512, 512) } else { 0 };
            (((k as i64 * 1024 + offset) * 6000 + 131072) / 262144) as u16
        };
        let refine = |coarse: u16| crossing_peaks.iter().filter(|&&(hz, n)| n >= 4 && hz.abs_diff(coarse) <= 100)
            .max_by_key(|&&(_, n)| n).map_or(coarse, |&(hz, _)| hz);
        let (a, b) = (refine(hz(first)), refine(hz(second))); let high = a.max(b); let gap = a.abs_diff(b);
        let shift = (0..SHIFT.len()).min_by_key(|&i| SHIFT[i].abs_diff(gap)).unwrap_or(0);
        if !HIGH_TONE.contains(&high) || SHIFT[shift].abs_diff(gap) > 18 {
            self.stable = 0; return None;
        }
        if self.high.abs_diff(high) <= 15 && self.shift == shift as u8 { self.stable = self.stable.saturating_add(1); }
        else { self.stable = 1; }
        self.high = high; self.shift = shift as u8;
        (self.stable >= 3).then_some((high, shift as u8))
    }
}

#[derive(Clone, Copy)]
struct Reader { wait: u32, idle: u32, unknown: u32, state: u8, data: u8, tight: bool }
#[derive(Clone, Copy)]
enum Word { None, Bad, Good(u8, bool) }
impl Reader {
    const EMPTY: Self = Self { wait: 0, idle: 0, unknown: 0, state: 0, data: 0, tight: false };
    fn tick(&mut self, valid: bool, mark: bool, period: u32, bits: u8) -> Word {
        if self.state == 0 {
            if valid { self.unknown = 0; } else { self.unknown = self.unknown.saturating_add(256); }
            if valid && mark { self.idle = (self.idle + 256).min(period * 4); }
            else if valid && self.idle >= period / 2 {
                self.state = 1; self.wait = period / 2; self.data = 0;
                self.tight = self.idle <= period * 2; self.idle = 0;
            } else if (!valid && self.unknown >= period) || (valid && !mark) { self.idle = 0; }
            return Word::None;
        }
        if self.wait > 256 { self.wait -= 256; return Word::None; }
        self.wait = self.wait + period - 256;
        if !valid || (self.state == 1 && mark) { self.state = 0; self.idle = 0; return Word::Bad; }
        if self.state >= 2 && self.state < bits + 2 { self.data |= (mark as u8) << (self.state - 2); }
        else if self.state == bits + 2 {
            self.state = 0; self.idle = if mark { period / 2 } else { 0 };
            return if mark { Word::Good(self.data, self.tight) } else { Word::Bad };
        }
        self.state += 1;
        Word::None
    }
}

#[derive(Clone, Copy)]
struct Candidate { reader: Reader, score: u8, streak: u8, figures: bool }
impl Candidate {
    const EMPTY: Self = Self { reader: Reader::EMPTY, score: 0, streak: 0, figures: false };
    fn word(&mut self, w: Word, alphabet: u8) -> Option<u8> {
        match w {
            Word::None => None,
            Word::Bad => { self.score = self.score.saturating_sub(8); self.streak = 0; None }
            Word::Good(raw, tight) => {
                let b = symbol(alphabet, &mut self.figures, raw);
                if b.is_some_and(|b| !matches!(b, 10 | 13 | 32..=126)) {
                    self.score = self.score.saturating_sub(8); self.streak = 0; return None;
                }
                self.score = self.score.saturating_add(if tight { 3 } else { 1 }).min(96);
                self.streak = self.streak.saturating_add(1);
                b
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Bank { iq: [[i32; 2]; 2], level: i32, alpha: i32, period: u32, candidates: [Candidate; 6] }
impl Bank {
    const EMPTY: Self = Self { iq: [[0; 2]; 2], level: 0, alpha: 0, period: 0, candidates: [Candidate::EMPTY; 6] };
    fn reset(&mut self, baud: u32) {
        *self = Self::EMPTY;
        self.alpha = (baud as u64 * 6 * 32768 / 24_000_000) as i32;
        self.period = (3_000_000u64 * 256 / baud as u64) as u32;
    }
    fn sample(&mut self, x: i32, waves: [[i32; 2]; 2]) {
        self.level += ((x.abs() - self.level) * self.alpha) >> 15;
        for (n, wave) in waves.into_iter().enumerate() { for (k, v) in wave.into_iter().enumerate() {
            self.iq[n][k] += ((((x * v) >> 15) - self.iq[n][k]) * self.alpha) >> 15;
        } }
    }
    fn decision(&self) -> (bool, bool) {
        let power = |iq: [i32; 2]| iq.into_iter().map(|v| v as i64 * v as i64).sum::<i64>();
        let a = power(self.iq[0]); let b = power(self.iq[1]);
        let coherent = a.max(b) * 4 > self.level as i64 * self.level as i64;
        (coherent && a.max(b) >= 144 && (a - b).abs() * 8 > a + b, a > b)
    }
}

struct Auto {
    probe: Probe, banks: [Bank; 6], phase: [u32; 2], step: [u32; 2],
    high: u16, shift: u8, sub: u8, winner: u8, age: u32, status: Status,
}
impl Auto {
    const EMPTY: Self = Self { probe: Probe::EMPTY, banks: [Bank::EMPTY; 6], phase: [0; 2], step: [0; 2], high: 0, shift: 0, sub: 0, winner: 255, age: 0, status: Status::Searching };
    fn reset(&mut self) { *self = Self::EMPTY; }
    fn announce(&mut self, state: Status, out: &mut impl FnMut(u16)) {
        if self.status != state { self.status = state; out(STATE | state as u16); }
    }
    fn tune(&mut self, high: u16, shift: u8, out: &mut impl FnMut(u16)) {
        self.high = high; self.shift = shift; self.winner = 255; self.age = 0;
        self.phase = [0; 2]; self.step = [phase_step(high as u64, 24000), phase_step((high - SHIFT[shift as usize]) as u64, 24000)];
        for (i, bank) in self.banks.iter_mut().enumerate() { bank.reset(BAUD[i]); }
        out(TONE | high); self.announce(Status::Tones, out);
    }
    fn format(&self, index: usize) -> Config {
        Config::NEW.with_format((index / 6) as u16 | (self.shift as u16) << 3 | ((index % 6 >= 3) as u16) << 6 | ((index % 3) as u16) << 7).with_mark(self.high)
    }
    #[inline(never)]
    fn push(&mut self, block: &[i16], out: &mut impl FnMut(u16)) {
        for &x in block {
            if let Some((high, shift)) = self.probe.push(x) {
                if self.high == 0 || self.shift != shift || self.high.abs_diff(high) > 20 { self.tune(high, shift, out); }
            }
            if self.high == 0 { continue; }
            let waves = [0, 1].map(|i| {
                let v = cos_sin((self.phase[i] >> 20) as usize); self.phase[i] = self.phase[i].wrapping_add(self.step[i]); [v.0, v.1]
            });
            for bank in &mut self.banks { bank.sample(x as i32, waves); }
            self.sub += 1; if self.sub != 8 { continue; } self.sub = 0;
            self.age = self.age.saturating_add(1);
            let mut changed = false;
            for (r, bank) in self.banks.iter_mut().enumerate() {
                let (valid, mark) = bank.decision();
                for (c, candidate) in bank.candidates.iter_mut().enumerate() {
                    let alphabet = (c % 3) as u8; let bits = match alphabet { 1 => 7, 2 => 8, _ => 5 };
                    let word = candidate.reader.tick(valid, mark != (c >= 3), bank.period, bits);
                    changed |= matches!(word, Word::Good(..));
                    let byte = candidate.word(word, alphabet);
                    if self.winner as usize == r * 6 + c {
                        if matches!(word, Word::Good(..)) { self.age = 0; }
                        if let Some(b) = byte { out(b as u16); }
                    }
                }
            }
            if self.age > 9000 { // three seconds without a framed character: don't hold a stale identification
                self.high = 0; self.winner = 255; self.probe.stable = 0;
                self.announce(Status::Searching, out); continue;
            }
            if self.winner != 255 {
                let i = self.winner as usize;
                if self.banks[i / 6].candidates[i % 6].score < 24 {
                    self.winner = 255; self.age = 0;
                    for (i, bank) in self.banks.iter_mut().enumerate() { bank.reset(BAUD[i]); }
                    self.announce(Status::Tones, out);
                }
                continue;
            }
            if !changed { continue; }
            let mut best = 0; let mut score = 0; let mut runner = 0;
            for i in 0..36 {
                let c = self.banks[i / 6].candidates[i % 6];
                if c.score > score { runner = score; score = c.score; best = i; }
                else { runner = runner.max(c.score); }
            }
            let c = self.banks[best / 6].candidates[best % 6];
            if c.streak >= 6 && score >= 18 && self.status == Status::Tones {
                out(FORMAT | self.format(best).format()); self.announce(Status::Possible, out);
            }
            if c.streak >= 12 && score >= 36 && score >= runner + 6 {
                self.winner = best as u8; self.age = 0;
                out(FORMAT | self.format(best).format()); out(TONE | self.high); self.announce(Status::Locked, out);
                // Tentative characters are never replayed. Start with the next confirmed character,
                // leaving space for the three metadata words in the existing eight-entry queue.
            }
        }
    }
}

#[cfg(test)]
mod tests;
