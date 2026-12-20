//! Open asynchronous two-tone FSK: ITA2 (Baudot), ASCII-7 or ASCII-8. This is not a
//! synchronous naval modem or a decryptor. Input is the shared decoder's 24 kHz audio.
use udsp::trig::{cos_sin, phase_step};
mod auto;
pub use auto::{FORMAT, Receiver, STATE, Status, TONE};

/// Compact session options, independent of the stored radio settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Config(u16);

pub static BAUD: [u32; 6] = [45_450, 50_000, 75_000, 100_000, 110_000, 300_000];
pub static SHIFT: [u16; 5] = [170, 200, 425, 450, 850];
pub const LABELS: [&[u8]; 6] = [b"Baud", b"Shift", b"High tone", b"Polarity", b"Alphabet", b"Setup"];
pub const SETUPS: [&[u8]; 5] = [b"Auto", b"RTTY 45 / 170", b"RTTY 50 / 450", b"ASCII 110 / 850", b"Manual"];
pub const MANUAL: u8 = 4;

impl Default for Config { fn default() -> Self { Self::NEW } }
impl Config {
    /// 45.45 baud, 170 Hz shift, high mark at 2125 Hz, ITA2.
    pub const NEW: Self = Self(65 << 9);
    pub fn baud(self) -> u32 { BAUD[(self.0 & 7) as usize] }
    pub fn shift(self) -> u16 { SHIFT[((self.0 >> 3) & 7) as usize] }
    pub fn mark(self) -> u16 { 500 + (self.0 >> 9) * 25 }
    pub fn reverse(self) -> bool { self.0 & 64 != 0 }
    pub fn alphabet(self) -> u8 { ((self.0 >> 7) & 3) as u8 }
    pub fn bits(self) -> u8 { match self.alphabet() { 1 => 7, 2 => 8, _ => 5 } }
    pub fn format(self) -> u16 { self.0 & 511 }
    pub fn with_format(self, bits: u16) -> Self { Self((self.0 & !511) | (bits & 511)) }
    pub fn with_mark(self, hz: u16) -> Self { Self((self.0 & 511) | ((hz.clamp(500, 3000) - 500 + 12) / 25) << 9) }
    pub fn preset(setup: u8, manual: Self) -> Self {
        match setup {
            1 => Self::NEW,
            2 => Self::NEW.changed(0, 1).changed(1, 3),
            3 => Self::NEW.changed(0, 4).changed(1, 4).changed(4, 1),
            _ => manual,
        }
    }
    pub fn changed(self, row: u8, d: i32) -> Self {
        let (shift, mask, count) = match row { 0 => (0, 7, 6), 1 => (3, 7, 5), 2 => (9, 127, 101), 3 => (6, 1, 2), 4 => (7, 3, 3), _ => return self };
        let old = ((self.0 >> shift) & mask) as i32;
        let n = if row == 2 { (old + d).clamp(0, count - 1) } else { (old + d).rem_euclid(count) };
        let mut c = Self((self.0 & !(mask << shift)) | (n as u16) << shift);
        let min = c.shift() + 100;
        if c.mark() < min { c.0 = (c.0 & 511) | min.saturating_sub(500).div_ceil(25) << 9; }
        c
    }
}

/// Session identity prevents queued characters leaking across a retune, pause or clear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Capture { pub freq: u32, pub config: Config, pub epoch: u16, pub ready: bool, pub automatic: bool }
impl Capture {
    // Canonical zero-filled idle state needs no flash-table copy in the DSP interrupt.
    pub const OFF: Self = Self { freq: 0, config: Config(0), epoch: 0, ready: false, automatic: false };
}

/// A compact text terminal. Its backing bytes are supplied by the caller, not allocated.
pub const COLS: usize = 32;
pub const ROWS: usize = 32;
pub const TEXT: usize = COLS * ROWS;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Text { head: u8, col: u8, rows: u8, pub scroll: u8, pub revision: u16 }
impl Default for Text { fn default() -> Self { Self::new() } }
impl Text {
    pub const fn new() -> Self { Self { head: 0, col: 0, rows: 1, scroll: 0, revision: 0 } }
    pub fn clear(&mut self, bytes: &mut [u8; TEXT]) { *self = Self::new(); bytes.fill(b' '); }
    fn newline(&mut self, bytes: &mut [u8; TEXT]) {
        self.head = (self.head + 1) % ROWS as u8; self.col = 0; self.rows = (self.rows + 1).min(ROWS as u8);
        let at = self.head as usize * COLS; bytes[at..at + COLS].fill(b' ');
    }
    pub fn push(&mut self, bytes: &mut [u8; TEXT], b: u8) {
        match b {
            b'\r' => self.col = 0,
            b'\n' => self.newline(bytes),
            8 if self.col != 0 => { self.col -= 1; bytes[self.head as usize * COLS + self.col as usize] = b' '; }
            32..=126 => {
                if self.col as usize == COLS { self.newline(bytes); }
                bytes[self.head as usize * COLS + self.col as usize] = b; self.col += 1;
            }
            _ => return,
        }
        self.revision = self.revision.saturating_add(1);
    }
    pub fn moved(&mut self, d: i32, visible: usize) { self.scroll = (self.scroll as i32 + d).clamp(0, (self.rows as usize).saturating_sub(visible) as i32) as u8; }
    pub fn line<'a>(&self, bytes: &'a [u8; TEXT], row: usize, visible: usize) -> &'a [u8] {
        let total = self.rows as usize;
        let start = total.saturating_sub(visible + self.scroll as usize);
        if start + row >= total { return &[]; }
        let oldest = (self.head as usize + ROWS + 1 - total) % ROWS;
        let at = (oldest + start + row) % ROWS * COLS;
        &bytes[at..at + COLS]
    }
}

/// Two narrow quadrature detectors followed by an asynchronous start/data/stop reader.
/// No block boundary or signal amplitude is used as a character boundary.
pub struct Demod {
    config: Config, phase: [u32; 2], step: [u32; 2], iq: [[i32; 2]; 2],
    alpha: i32, level: i32, sub: u8, period: u32, wait: u32, idle: u32, unknown: u32,
    state: u8, data: u8, figures: bool,
}
impl Demod {
    pub const EMPTY: Self = Self { config: Config::NEW, phase: [0; 2], step: [0; 2], iq: [[0; 2]; 2], alpha: 0, level: 0, sub: 0, period: 0, wait: 0, idle: 0, unknown: 0, state: 0, data: 0, figures: false };
    pub fn reset(&mut self, config: Config) {
        *self = Self::EMPTY; self.config = config;
        self.step = [phase_step(config.mark() as u64, 24_000), phase_step(config.mark().saturating_sub(config.shift()).max(100) as u64, 24_000)];
        self.alpha = (config.baud() as u64 * 6 * 32768 / 24_000_000) as i32;
        self.period = (3_000_000u64 * 256 / config.baud() as u64) as u32;
    }
    pub fn push(&mut self, block: &[i16], mut out: impl FnMut(u8)) {
        for &x in block {
            self.level += (((x as i32).abs() - self.level) * self.alpha) >> 15;
            for n in 0..2 {
                let (c, s) = cos_sin((self.phase[n] >> 20) as usize); self.phase[n] = self.phase[n].wrapping_add(self.step[n]);
                for (k, wave) in [c, s].into_iter().enumerate() {
                    let v = (x as i32 * wave) >> 15;
                    self.iq[n][k] += ((v - self.iq[n][k]) * self.alpha) >> 15;
                }
            }
            self.sub += 1;
            if self.sub != 8 { continue; } self.sub = 0;
            let power = |iq: [i32; 2]| iq.into_iter().map(|v| v as i64 * v as i64).sum::<i64>();
            let a = power(self.iq[0]); let b = power(self.iq[1]);
            let coherent = a.max(b) * 4 > self.level as i64 * self.level as i64;
            let valid = coherent && a.max(b) >= 144 && (a - b).abs() * 8 > a + b;
            let mark = (a > b) != self.config.reverse();
            if self.state == 0 {
                if valid { self.unknown = 0; } else { self.unknown = self.unknown.saturating_add(256); }
                if valid && mark { self.idle = (self.idle + 256).min(self.period); }
                else if valid && self.idle >= self.period / 2 {
                    self.state = 1; self.wait = self.period / 2; self.data = 0; self.idle = 0;
                } else if (!valid && self.unknown >= self.period) || (valid && !mark) { self.idle = 0; }
                continue;
            }
            if self.wait > 256 { self.wait -= 256; continue; }
            self.wait = self.wait + self.period - 256;
            if !valid || (self.state == 1 && mark) {
                self.state = 0; self.idle = 0; continue;
            }
            let bits = self.config.bits();
            if self.state >= 2 && self.state < bits + 2 {
                self.data |= (mark as u8) << (self.state - 2);
            } else if self.state == bits + 2 {
                self.state = 0; self.idle = if mark { self.period / 2 } else { 0 };
                if mark { self.character(&mut out); }
                continue;
            }
            self.state += 1;
        }
    }
    fn character(&mut self, out: &mut impl FnMut(u8)) {
        if let Some(b) = symbol(self.config.alphabet(), &mut self.figures, self.data) { out(b); }
    }
}

fn symbol(alphabet: u8, figures: &mut bool, data: u8) -> Option<u8> {
    if alphabet != 0 { return Some(data); }
    match data {
        27 => { *figures = true; None }
        31 => { *figures = false; None }
        n => {
            static LETTERS: [u8; 32] = *b"\0E\nA SIU\rDRJNFCKTZLWHYPQOBG\0MXV\0";
            static FIG: [u8; 32] = [0,b'3',10,b'-',b' ',b'\'',b'8',b'7',13,5,b'4',7,b',',b'!',b':',b'(',b'5',b'+',b')',b'2',b'#',b'6',b'0',b'1',b'9',b'?',b'&',0,b'.',b'/',b';',0];
            let b = if *figures { FIG[n as usize] } else { LETTERS[n as usize] };
            (!matches!(b, 0 | 5 | 7)).then_some(b)
        }
    }
}

#[cfg(test)]
mod tests;
