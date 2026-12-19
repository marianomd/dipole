//! The scan engine (manual chapter 14): one slot walking a [`List`] (channels in number order, or a range at
//! its step, SCAN-4), stopping on a carrier and going on by the resume rule (SCAN-5), skipping what is flagged
//! (SCAN-9, SCAN-10) or skipped for this scan (SCAN-11, SCAN-18), looking at the priority channels at their
//! interval (SCAN-12), turned by â–²â–¼ (SCAN-16) and ended by PTT (SCAN-19). The Radio task tunes the frequency
//! it names and reports the squelch back on the next [`Scan::tick`].
//!
//! Range scans take a fast pass (SCAN-21): each step reads the RSSI only for [`FAST_STEP_MS`], and a step over
//! the floor is held for a full squelch check before it counts as a hit. [`Scan::check`] tells the Radio task
//! which of the two its `open` answers. [`WithTx`] adds a channel's transmit frequency after its receive one
//! (SCAN-22).
//!
//! Channel scans (the slot's zone and the zones added with digits) run in the Radio task from [`ChanSpan`] and
//! [`FreqCache`] (see there): the UI sends how many positions the scan's list has and the Radio task asks it for
//! what is at a position, a few steps ahead, so it never holds a copy of the channels, nor a bit per channel.
//!
//! Timings without a rule of their own are written into the manual as "to confirm on the bench" (SCAN-20).

use crate::freq::Freq10;

/// Experimental channel dwell selected by the owner. A carrier counts from half this interval onward;
/// register IO and polling add to wall time. Cross-band weak/short-call capture still needs bench validation.
pub const STEP_MS: u32 = 28;
/// Default AM/NAM dwell. Normal uses full squelch checks; Fast is separately enabled.
pub const AM_STEP_MS: u32 = 50;
/// Bounds for the volatile scan-timing experiment; they are not receiver-settling guarantees.
pub const AM_MIN_MS: u8 = 10;
pub const AM_MAX_MS: u8 = 200;
/// A memory probe ignores the immediate retune sample. Two clearly quiet readings at least this far
/// apart can reject a channel, normally at 10 and 20 ms on the radio's existing poll.
pub const CHANNEL_PROBE_MS: u32 = 10;
/// AM first gets 30 ms to acquire. A second distinct poll is required before a quiet rejection.
pub const AM_PROBE_MS: u32 = 30;
/// A range scan's fast pass: how long each step reads the RSSI before going on (to confirm on the bench).
pub const FAST_STEP_MS: u32 = 15;
/// A carrier-drop resume: after the carrier drops on a hit, it waits this long before going on (SCAN-20.2; a timed
/// resume waits its own time instead, SCAN-5.1).
pub const RESUME_WAIT_MS: u32 = 2_000;
/// How long a priority look listens on each priority channel (SCAN-20.1: a step's).
pub const PRIO_DWELL_MS: u32 = STEP_MS;
/// Nuisance skips held for one scan (SCAN-11).
pub const NUISANCE: usize = 8;
/// SCAN-20.4 (decision 585): how long a carrier on a stop with a receive CTCSS tone holds the step for the tone, from
/// the moment it counted (SCAN-20.1). The chip's CTCSS response time is 75–125 ms (BK4829 datasheet, CTRES); twice
/// its worst, to confirm on the bench.
pub const TONE_WAIT_CTCSS_MS: u32 = 250;
/// SCAN-20.4: likewise for a receive DCS code: the chip's CDCSS response time is 171 ms typical (CDRES).
pub const TONE_WAIT_DCS_MS: u32 = 400;

/// A permissive precheck, never a hit decision. Keep SQL0, an observed carrier and unknown limits on the
/// full confirmation path. Only RSSI clearly below the applied opening threshold (6dB guard), or noise
/// clearly beyond its ceiling (8 counts guard), can reject. No shared/adapting floor can hide a weak memory.
pub fn channel_candidate(raw: u16, noise: u8, carrier: bool, level: u8, regs: Option<(u16, u16)>) -> bool {
    if carrier || level == 0 { return true; }
    let Some(regs) = regs else { return true; };
    let limits = crate::softsq::Limits::from_regs(regs);
    let weak = raw.saturating_add(12) < limits.rssi_open;
    let noisy = noise as u16 >= limits.ceiling.max(limits.noise_open) as u16 + 8;
    !(weak || noisy)
}

/// AM's optional precheck uses only RSSI, with a permissive 12 dB guard. Zero/unknown readings,
/// open SQL and any carrier keep the full detector; a high RSSI is never itself a scan hit.
pub fn am_candidate(raw: u16, carrier: bool, level: u8, threshold: Option<u16>) -> bool {
    carrier || level == 0 || raw == 0 || threshold.is_none_or(|v| raw.saturating_add(24) >= v)
}

/// Adaptive's applied gate may be less than 12 dB above its quiet floor. Use a 6 dB guard here so
/// clearly quiet reads can shorten a Fast step; a low SQL margin still retains the full dwell.
/// Settling and every pending/admitted signal always keep full qualification. The scan engine
/// independently requires two distinct settled reads, no earlier than 30 and 40 ms.
pub fn am_adaptive_candidate(raw: u16, carrier: bool, level: u8, vote: &crate::adaptive_sql::Vote) -> bool {
    am_adaptive_probe(raw, carrier, level, vote) != AmProbe::Quiet
}

/// The first reason a Fast AM observation retains full detection. Values identify diagnostic counters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmProbe { Quiet = 1, Rssi = 2, Carrier = 3, Pending = 4, Unsettled = 5, Unknown = 6, OpenSql = 7 }

pub fn am_adaptive_probe(raw: u16, carrier: bool, level: u8, vote: &crate::adaptive_sql::Vote) -> AmProbe {
    if level == 0 { AmProbe::OpenSql }
    else if raw == 0 || vote.live.open == 0 { AmProbe::Unknown }
    else if !vote.settled { AmProbe::Unsettled }
    else if carrier || vote.open { AmProbe::Carrier }
    else if vote.fresh || vote.pending { AmProbe::Pending }
    else if raw.saturating_add(12) >= vote.live.open { AmProbe::Rssi }
    else { AmProbe::Quiet }
}

/// What a scan walks: positions 0..len, each a frequency or skipped.
pub trait List {
    fn len(&self) -> u16;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// The frequency at `i`; None when it is never stopped on (a channel's Skip flag, an empty channel, a
    /// preset's skipped frequency).
    fn at(&self, i: u16) -> Option<Freq10>;
    /// The `k`th priority position (SCAN-12), None past the last.
    fn priority(&self, _k: u8) -> Option<u16> {
        None
    }
    /// The transmit frequency at `i` when it differs from the receive one (a shift or split), for [`WithTx`].
    fn tx_at(&self, _i: u16) -> Option<Freq10> {
        None
    }
}

/// SCAN-22: a list with each channel's transmit frequency after its receive one, for channels with a shift or
/// split (the others' odd positions are never stopped on). Positions are doubled: channel `i` is `2 * i`.
#[derive(Clone, Copy, Debug)]
pub struct WithTx<L>(pub L);

impl<L: List> List for WithTx<L> {
    fn len(&self) -> u16 {
        self.0.len().saturating_mul(2)
    }

    fn at(&self, i: u16) -> Option<Freq10> {
        if i.is_multiple_of(2) {
            self.0.at(i / 2)
        } else {
            self.0.at(i / 2).and(self.0.tx_at(i / 2)).filter(|&t| Some(t) != self.0.at(i / 2))
        }
    }

    fn priority(&self, k: u8) -> Option<u16> {
        self.0.priority(k).map(|p| p * 2)
    }
}

/// A range preset: `lo` to `hi` at `step` (SCAN-4), its skipped frequencies never stopped on (SCAN-10).
#[derive(Clone, Copy, Debug)]
pub struct Range<'a> {
    pub lo: Freq10,
    pub hi: Freq10,
    pub step: Freq10,
    pub skipped: &'a [Freq10],
}

/// The 8.33 kHz step in 10 Hz units as a range stores it: walked as 25 kHz / 3 (VFO-18.1), not a flat 8.330 kHz.
pub const STEP_833: Freq10 = 833;

impl Range<'_> {
    /// Position `i`'s offset from `lo`: `i` steps, the 8.33 kHz step on its grid (0, 833, 1667, 2500 in each 25 kHz:
    /// ferrite#616, a flat 8.330 kHz drifted 3.3 Hz a step, 7.6 kHz across the airband).
    fn offset(&self, i: u32) -> u32 {
        if self.step == STEP_833 { (i * 2_500 + 1) / 3 } else { i * self.step.max(1) }
    }

    /// The last position at or below `d` above `lo`.
    fn index(&self, d: u32) -> u32 {
        if self.step == STEP_833 { (d * 3 + 1) / 2_500 } else { d / self.step.max(1) }
    }
}

impl List for Range<'_> {
    fn len(&self) -> u16 {
        (self.index(self.hi.saturating_sub(self.lo)) + 1).min(u16::MAX as u32) as u16
    }

    fn at(&self, i: u16) -> Option<Freq10> {
        let f = self.lo + self.offset(i as u32);
        (f <= self.hi && !self.skipped.contains(&f)).then_some(f)
    }
}

/// The band a range scan walks when it isn't given a preset: the band `f` is in, at its usual step (the Radio
/// task's band scan, as the simulators' fake radio scans). Outside these, a window of 1 MHz each side at 12.5 kHz.
pub fn band_range(f: Freq10) -> Range<'static> {
    use crate::freq::mhz;
    // lo, hi, step (10 Hz units): HF, 6 m, airband, 2 m and VHF, marine, 1.25 m, UHF. 5 kHz on the VHF bands
    // covers both the 15 kHz and 12.5 kHz channel plans' usual frequencies (146.520, 145.500).
    // A `static`: the Radio task reads it, and only named statics stay in the firmware's fast flash (memory.x).
    static BANDS: [(Freq10, Freq10, Freq10); 7] = [
        (mhz(1) + 80_000, mhz(30), 500),
        (mhz(50), mhz(54), 500),
        (mhz(108), mhz(137), 2_500),
        (mhz(137), mhz(156), 500),
        (mhz(156), mhz(163), 2_500),
        (mhz(220), mhz(225), 500),
        (mhz(400), mhz(520), 1_250),
    ];
    let (lo, hi, step) = BANDS
        .iter()
        .copied()
        .find(|&(lo, hi, _)| (lo..hi).contains(&f))
        .unwrap_or((f.saturating_sub(mhz(1)), f + mhz(1), 1_250));
    Range { lo, hi: hi - step, step, skipped: &[] }
}

/// Where `f` is in `r` (its nearest step at or below).
pub fn range_pos(r: &Range<'_>, f: Freq10) -> u16 {
    r.index(f.saturating_sub(r.lo)).min(r.len().saturating_sub(1) as u32) as u16
}

/// SCAN-5's resume rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resume {
    /// This many seconds after the carrier drops (SCAN-5.1, decision 562): the wait starts again at each drop, and
    /// a carrier back before it runs out keeps the scan on the hit.
    Time(u8),
    /// [`RESUME_WAIT_MS`] after the carrier drops.
    Drop,
    /// Stop on the hit: the scan ends there.
    Never,
}

impl Resume {
    /// The settings' encoding (0 1 2, a zone's, a preset's): 1-10 seconds, 11 carrier drop, 12 stop on hit;
    /// anything else is 5 s.
    pub const fn from_code(c: u8) -> Resume {
        match c {
            1..=10 => Resume::Time(c),
            11 => Resume::Drop,
            12 => Resume::Never,
            _ => Resume::Time(5),
        }
    }

    /// A zone's or a preset's rule over the radio's: 0 (Global) takes `global`'s (SCAN-5, SCAN-24).
    pub const fn code_over(own: u8, global: u8) -> u8 {
        if own == 0 {
            global
        } else {
            own
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum St {
    Off,
    /// Listening at `pos` since.
    Step(u32),
    /// Channel precheck since the retune, then first quiet sample (equal to since until one is taken).
    /// Samples before since+10 are ignored, so that sentinel stays distinct even over clock wrap.
    Probe(u32, u32),
    /// The fast pass found the RSSI over the floor at `pos` since: listening with the squelch to confirm.
    Confirm(u32),
    /// On a hit at `pos`; the carrier dropped at this time, if it has (and not come back since).
    Hit(Option<u32>),
    /// SCAN-20.4: a carrier at `pos` since, on a stop with a receive tone not heard yet: waiting for it.
    Tone(u32),
}

/// SCAN-20.4 (decision 585): the receive tone of the stop tuned now, as the Radio task reads it for
/// [`Scan::tick_toned`]: none (a range scan, or a channel without one), or a CTCSS tone or DCS code with whether the
/// chip hears it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Off,
    Ctcss(bool),
    Dcs(bool),
}

impl Tone {
    /// From the slot's receive tone as the Radio task keeps it (0 none, bit 15 a DCS code) and whether the chip hears
    /// it now.
    pub fn of(rx_tone: u16, heard: bool) -> Tone {
        match rx_tone {
            0 => Tone::Off,
            t if t & 0x8000 == 0 => Tone::Ctcss(heard),
            _ => Tone::Dcs(heard),
        }
    }

    /// The carrier may count as a hit: no tone wanted, or it is heard.
    fn heard(self) -> bool {
        !matches!(self, Tone::Ctcss(false) | Tone::Dcs(false))
    }

    fn wait_ms(self) -> u32 {
        match self {
            Tone::Dcs(_) => TONE_WAIT_DCS_MS,
            _ => TONE_WAIT_CTCSS_MS,
        }
    }
}

/// What [`Scan::tick`]'s `open` should answer for the step tuned now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    /// The RSSI is over the noise floor (the fast pass: no squelch wait).
    Rssi,
    /// A channel may contain a signal according to [`channel_candidate`]; still needs full squelch/tone.
    Channel,
    /// The squelch is open (a carrier, SQL-1).
    Squelch,
}

/// What to do now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Out {
    /// Tune here (only when it changes).
    pub tune: Option<Freq10>,
    /// A new hit at this position (count it, log it).
    pub hit: Option<u16>,
    /// The scan ended (stop on hit, or nothing left to scan).
    pub ended: bool,
}

/// One detector per scan: full squelch, the existing range-floor pass, or a calibrated memory probe.
/// A single byte keeps the engine's RAM budget and prevents mutually conflicting fast/early flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace { Full, Range, Channel, Am, AmFast }

/// The engine (64 bytes, including the completed-check counter).
#[derive(Clone, Copy, Debug)]
pub struct Scan {
    st: St,
    pos: u16,
    start: u16,
    up: bool,
    pub resume: Resume,
    /// The priority look's interval (0 1 3; 0 = off).
    pub prio_ms: u32,
    prio_at: u32,
    /// Looking at priority `k` since, coming back to `pos` after.
    look: Option<(u8, u32)>,
    nuisance: [u16; NUISANCE],
    nn: u8,
    /// Nuisance skips this scan (SCAN-7's count).
    pub skips: u8,
    pub hits: u8,
    /// Completed frequency checks, wrapping and retained across restarts for a lossless UI rate readout.
    pub checks: u16,
    am_ms: u8,
    am_fast: bool,
    pub pace: Pace,
}

impl Default for Scan {
    fn default() -> Self {
        Self::new()
    }
}

impl Scan {
    pub const fn new() -> Self {
        Scan {
            st: St::Off,
            pos: 0,
            start: 0,
            up: true,
            resume: Resume::Time(5),
            prio_ms: 0,
            prio_at: 0,
            look: None,
            nuisance: [0; NUISANCE],
            nn: 0,
            skips: 0,
            hits: 0,
            checks: 0,
            am_ms: AM_STEP_MS as u8,
            am_fast: false,
            pace: Pace::Full,
        }
    }

    pub fn running(&self) -> bool {
        self.st != St::Off
    }

    /// Stopped on a hit, or in the resume wait after one.
    pub fn on_hit(&self) -> bool {
        matches!(self.st, St::Hit(..))
    }

    pub fn pos(&self) -> u16 {
        self.pos
    }

    /// Scanning upward (SCAN-16).
    pub fn up(&self) -> bool {
        self.up
    }

    /// The step at the position starts again now: its frequency arrived late (a channel scan's [`PENDING`]),
    /// so it gets its full listen once tuned.
    pub fn restep(&mut self, now: u32) {
        if let St::Step(_) | St::Probe(..) | St::Confirm(_) | St::Tone(_) = self.st {
            self.st = self.step(now);
        }
    }

    /// A channel scanner regains its receiver after another watch slot. Time away is not listening time:
    /// give this frequency a fresh check instead of immediately leaving or accepting its first sample.
    /// A held hit keeps its resume rule; only a step or priority probe restarts.
    pub fn reacquire(&mut self, now: u32) {
        if let Some((_, since)) = &mut self.look { *since = now; }
        self.confirm(now);
    }

    /// Receiver wake, watch return or demodulation change: no early rejection on an unsettled path.
    pub fn confirm(&mut self, now: u32) {
        if let St::Step(_) | St::Probe(..) | St::Confirm(_) | St::Tone(_) = self.st { self.st = St::Confirm(now); }
    }

    fn step(&self, now: u32) -> St { if matches!(self.pace, Pace::Channel | Pace::AmFast) { St::Probe(now, now) } else { St::Step(now) } }

    pub fn set_am_dwell(&mut self, ms: u8) { self.am_ms = ms.clamp(AM_MIN_MS, AM_MAX_MS); }
    pub fn am_dwell_ms(&self) -> u8 { self.am_ms }
    fn dwell_ms(&self) -> u32 { if matches!(self.pace, Pace::Am | Pace::AmFast) { self.am_ms as u32 } else { STEP_MS } }
    pub fn am_pace(&self) -> Pace { if self.am_fast { Pace::AmFast } else { Pace::Am } }
    pub fn set_am_fast(&mut self, on: bool) {
        self.am_fast = on;
        if matches!(self.pace, Pace::Am | Pace::AmFast) {
            self.pace = self.am_pace();
            // An in-flight check completes in full; changing the setting never abbreviates it.
            if let St::Probe(since, _) = self.st { self.st = St::Confirm(since); }
        }
    }

    /// Select the detector for the committed memory, including a priority or split-input profile.
    fn channel_mode(&mut self, profile: RxProfile) {
        self.pace = if profile.present() && matches!(profile.mode(), 2 | 7) { self.am_pace() } else { Pace::Channel };
        if let St::Step(since) | St::Probe(since, _) = self.st { self.st = self.step(since); }
    }

    /// Start at position `from` (the slot's channel or frequency, already tuned): it listens there a step first.
    pub fn start(&mut self, from: u16, now: u32) {
        *self = Scan { resume: self.resume, prio_ms: self.prio_ms, up: self.up, pace: self.pace, checks: self.checks, am_ms: self.am_ms, am_fast: self.am_fast, ..Scan::new() };
        (self.pos, self.start, self.st, self.prio_at) = (from, from, self.step(now), now);
    }

    /// What `open` answers on the next tick: the RSSI on a fast step, the squelch otherwise.
    pub fn check(&self) -> Check {
        if self.look.is_none() && matches!(self.st, St::Probe(..)) {
            Check::Channel
        } else if self.pace == Pace::Range && self.look.is_none() && matches!(self.st, St::Step(_)) {
            Check::Rssi
        } else {
            Check::Squelch
        }
    }

    /// Listening age for diagnostic observation; never includes a held hit or a priority look.
    pub fn am_fast_age(&self, now: u32) -> Option<u32> {
        if self.pace != Pace::AmFast || self.look.is_some() { return None; }
        match self.st {
            St::Step(since) | St::Probe(since, _) | St::Confirm(since) => Some(now.wrapping_sub(since)),
            _ => None,
        }
    }

    /// SCAN-21: when the fast step now on ends (`FAST_STEP_MS` after it began), for the Radio task to tick on that
    /// moment rather than at its next 10 ms tick, which cost up to a whole tick and the tick's own time a step (27
    /// steps a second on the radio, Oct 15, 2026). None when no fast step runs.
    pub fn due(&self) -> Option<u32> {
        match self.st {
            St::Step(since) if self.pace == Pace::Range && self.look.is_none() => Some(since.wrapping_add(FAST_STEP_MS)),
            _ => None,
        }
    }

    pub fn stop(&mut self) {
        self.st = St::Off;
    }

    /// SQL-17: a step or a priority look listens now (the chip's squelch open delay at 0); false off, and on a
    /// hit or in its resume wait (ordinary receive, the open delay stock's).
    pub fn listening(&self) -> bool {
        self.look.is_some() || matches!(self.st, St::Step(_) | St::Probe(..) | St::Confirm(_) | St::Tone(_))
    }

    fn skipped(&self, i: u16) -> bool {
        self.nuisance[..self.nn as usize].contains(&i)
    }

    /// A position stopped on: it has a frequency (not a channel's Skip flag, an empty channel or a preset's skipped
    /// frequency, SCAN-9, SCAN-10) and isn't skipped for this scan (SCAN-11).
    fn stops_at(&self, l: &impl List, i: u16) -> bool {
        l.at(i).is_some() && !self.skipped(i)
    }

    /// The first priority channel from the `k`th on to look at (SCAN-12): a stop (a priority channel with its
    /// Skip flag or skipped with \* is passed over, never looked at: the look heard the squelch of the frequency
    /// still tuned and took it as a hit there), not the position the scan is on. Ends at one that is.
    fn prio_from(&self, l: &impl List, k: u8) -> Option<(u8, u16)> {
        (k..=u8::MAX).map_while(|k| l.priority(k).map(|q| (k, q))).take_while(|&(_, q)| q != self.pos).find(|&(_, q)| self.stops_at(l, q))
    }

    /// The next position from `pos` in the scan's direction that is stopped on; None if there is none.
    /// `but`: a position left out too (one \# skips for good, not yet stored in the list).
    fn next(&self, l: &impl List, but: Option<u16>) -> Option<u16> {
        let n = l.len();
        (1..=n).map(|k| if self.up { (self.pos as u32 + k as u32) % n as u32 } else { (self.pos as u32 + n as u32 * 2 - k as u32) % n as u32 } as u16)
            .find(|&i| Some(i) != but && l.at(i).is_some() && !self.skipped(i))
    }

    /// Off the hit and on to the next position (counted as no skip).
    fn leave(&mut self, l: &impl List, now: u32, out: &mut Out) {
        self.leave_but(l, now, out, None);
    }

    fn leave_but(&mut self, l: &impl List, now: u32, out: &mut Out, but: Option<u16>) {
        match self.next(l, but) {
            Some(i) => {
                self.pos = i;
                self.st = self.step(now);
                out.tune = l.at(i);
            }
            None => {
                self.st = St::Off;
                out.ended = true;
            }
        }
    }

    /// On from a position that turned out not to be a stop (a channel scan's answer, SCAN-25): the next one now,
    /// as a step that ended.
    pub fn pass(&mut self, l: &impl List, now: u32) -> Out {
        let mut out = Out::default();
        if self.running() {
            self.leave(l, now, &mut out);
        }
        out
    }

    /// â–²â–¼ (SCAN-16): the direction from here; on a hit they leave it now, without counting a skip.
    pub fn dir(&mut self, up: bool, l: &impl List, now: u32) -> Out {
        self.up = up;
        let mut out = Out::default();
        if self.on_hit() {
            self.leave(l, now, &mut out);
        }
        out
    }

    /// \* (SCAN-11, SCAN-18): skip the hit for the rest of this scan, counted.
    pub fn skip_once(&mut self, l: &impl List, now: u32) -> Out {
        let mut out = Out::default();
        if self.on_hit() {
            if (self.nn as usize) < NUISANCE {
                self.nuisance[self.nn as usize] = self.pos;
                self.nn += 1;
            }
            self.skips = self.skips.saturating_add(1);
            self.leave(l, now, &mut out);
        }
        out
    }

    /// \# (SCAN-17): the hit to skip for good, for the caller to store (the channel's Skip flag, the preset's
    /// skipped list) before the next tick; the scan leaves it.
    pub fn skip_lasting(&mut self, l: &impl List, now: u32) -> (Option<u16>, Out) {
        let mut out = Out::default();
        if !self.on_hit() {
            return (None, out);
        }
        let p = self.pos;
        // SCAN-17: never back to it, though the list still has it: the last stop skipped for good ends the scan.
        self.leave_but(l, now, &mut out, Some(p));
        (Some(p), out)
    }

    /// PTT (SCAN-19): the scan ends; the position to transmit on: the hit, or where the scan started.
    pub fn ptt(&mut self) -> u16 {
        let p = if self.on_hit() { self.pos } else { self.start };
        self.st = St::Off;
        p
    }

    /// A hit at `pos`: counted; the scan ends there with resume "Stop" (SCAN-5).
    fn hit(&mut self, out: &mut Out) {
        self.hits = self.hits.saturating_add(1);
        out.hit = Some(self.pos);
        if self.resume == Resume::Never {
            self.st = St::Off;
            out.ended = true;
        } else {
            self.st = St::Hit(None);
        }
    }

    /// A tick: `open` is the squelch where the last tune put it (a stop without a receive tone).
    pub fn tick(&mut self, l: &impl List, now: u32, open: bool) -> Out {
        self.tick_toned(l, now, open, Tone::Off)
    }

    /// A tick with the stop's receive tone (SCAN-20.4): a carrier on a stop with one counts as a hit only once the
    /// tone is heard, waiting for it up to [`TONE_WAIT_CTCSS_MS`] or [`TONE_WAIT_DCS_MS`]; the scan goes on when it
    /// doesn't come or the carrier drops. [`Tone::Off`] is [`Scan::tick`].
    pub fn tick_toned(&mut self, l: &impl List, now: u32, open: bool, tone: Tone) -> Out {
        let mut out = Out::default();
        // A priority look: open there is a hit there; otherwise back where it was.
        if let Some((k, since)) = self.look {
            let p = l.priority(k).filter(|&q| self.stops_at(l, q));
            if open && tone.heard() && p.is_some() && (!matches!(self.pace, Pace::Am | Pace::AmFast) || now.wrapping_sub(since) >= self.dwell_ms() / 2) {
                self.checks = self.checks.wrapping_add(1);
                self.look = None;
                self.pos = p.unwrap_or(self.pos);
                self.hits = self.hits.saturating_add(1);
                (self.st, out.hit) = (St::Hit(None), Some(self.pos));
                return out;
            }
            let dwell = if open && !tone.heard() { self.dwell_ms() / 2 + tone.wait_ms() } else { self.dwell_ms() };
            if now.wrapping_sub(since) < dwell && p.is_some() {
                return out;
            }
            if p.is_some() { self.checks = self.checks.wrapping_add(1); }
            match self.prio_from(l, k + 1) {
                Some((k, q)) => {
                    self.look = Some((k, now));
                    out.tune = l.at(q);
                }
                None => {
                    self.look = None;
                    out.tune = l.at(self.pos);
                    if let St::Step(_) | St::Probe(..) | St::Confirm(_) | St::Tone(_) = self.st {
                        self.st = self.step(now);
                    }
                }
            }
            return out;
        }
        match self.st {
            St::Off => {}
            St::Probe(since, quiet) => {
                let age = now.wrapping_sub(since);
                let first = if self.pace == Pace::AmFast { AM_PROBE_MS.min(self.dwell_ms()) } else { CHANNEL_PROBE_MS };
                if age >= first {
                    if open {
                        // A plausible level/noise reading is not a squelch or tone match. Keep the original
                        // deadline; the next tick must answer the full detector before any hit is accepted.
                        self.st = St::Confirm(since);
                    } else if age >= self.dwell_ms() || quiet != since && now.wrapping_sub(quiet) >= CHANNEL_PROBE_MS {
                        self.checks = self.checks.wrapping_add(1);
                        self.leave(l, now, &mut out);
                    } else if quiet == since {
                        self.st = St::Probe(since, now);
                    }
                }
            }
            St::Step(_) if self.pace == Pace::Range && open => self.st = St::Confirm(now),
            St::Step(since) if self.pace == Pace::Range => {
                if now.wrapping_sub(since) >= FAST_STEP_MS {
                    self.checks = self.checks.wrapping_add(1);
                    self.leave(l, now, &mut out);
                }
            }
            // A plausible probe is never a tone hit. Start this deadline only after full SQL qualification.
            St::Step(since) | St::Confirm(since) if open && now.wrapping_sub(since) >= self.dwell_ms() / 2 && !tone.heard() => {
                self.st = St::Tone(now);
            }
            St::Tone(since) if !open || !tone.heard() => {
                if !open || now.wrapping_sub(since) >= tone.wait_ms() {
                    self.checks = self.checks.wrapping_add(1);
                    self.leave(l, now, &mut out);
                }
            }
            St::Tone(_) => {
                self.checks = self.checks.wrapping_add(1);
                self.hit(&mut out);
            }
            St::Step(since) | St::Confirm(since) if open && now.wrapping_sub(since) >= self.dwell_ms() / 2 => {
                self.checks = self.checks.wrapping_add(1);
                self.hit(&mut out);
                if out.ended { return out; }
            }
            St::Step(since) | St::Confirm(since) => {
                if now.wrapping_sub(since) >= self.dwell_ms() {
                    self.checks = self.checks.wrapping_add(1);
                    self.leave(l, now, &mut out);
                }
            }
            St::Hit(dropped) => {
                let dropped = if open { None } else { dropped.or(Some(now)) };
                self.st = St::Hit(dropped);
                // SCAN-5.1 (decision 562): a timed resume counts from the drop, not from the hit.
                let wait = match self.resume {
                    Resume::Time(s) => s as u32 * 1000,
                    _ => RESUME_WAIT_MS,
                };
                if dropped.is_some_and(|d| now.wrapping_sub(d) >= wait) {
                    self.leave(l, now, &mut out);
                }
            }
        }
        // SCAN-12: the priority channels at their interval, from a step or a hit.
        if self.running() && self.prio_ms > 0 && now.wrapping_sub(self.prio_at) >= self.prio_ms {
            self.prio_at = now;
            if let Some((k, q)) = self.prio_from(l, 0) {
                self.look = Some((k, now));
                out.tune = l.at(q);
            }
        }
        out
    }
}

/// The least time the Radio task leaves between the end of a tick and the next one woken by a scan step's end
/// ([`tick_wake`]): the tasks below it (the UI, the link) always get this much.
pub const MIN_GAP_MS: u64 = 2;

/// A periodic scan poll counted from its last start, so register IO is part of the period rather than
/// added after it. An overrun yields a whole period, never a backlog of catch-up polls. This does not
/// enable the separate fast-step deadline wake, whose hardware hang remains under investigation.
pub fn periodic_wake(started: u64, finished: u64, period: u64) -> u64 {
    if finished.saturating_sub(started) >= period {
        return finished.saturating_add(period.max(MIN_GAP_MS));
    }
    started.saturating_add(period).max(finished.saturating_add(MIN_GAP_MS))
}

/// SCAN-21 (decision 165): when the Radio task ticks next, in its ms clock. `period` after the last tick ended
/// (`ticked`), or sooner at a fast step's end (`due`: [`Scan::due`] in the same clock), but only while that due
/// time is still ahead of the last tick's start (`started`). A due time the last tick had already reached and left
/// where it was is stale: that tick returned before stepping the scan (HF mode, Battery Save asleep, the scope,
/// the counter, keyed, the crossband repeater, or any other early return), and waking on it again ran a whole tick
/// every 1 ms on the Radio task's interrupt executor, above the UI and the link (the radio hung in a range scan,
/// Oct 15, 2026). Never sooner than [`MIN_GAP_MS`] after the last tick ended.
pub fn tick_wake(started: u64, ticked: u64, period: u64, due: Option<u64>) -> u64 {
    let next = ticked + period.max(MIN_GAP_MS);
    match due {
        Some(d) if d > started => next.min(d.max(ticked + MIN_GAP_MS)),
        _ => next,
    }
}

/// Channel numbers 0-3999 (shown 1-4000; CHAN-1, decision 333).
pub const MAX_CHANNELS: u16 = 4000;
/// Priority channels a channel scan looks at (SCAN-12: the zone's priority 1 and 2, then flagged ones).
pub const PRIO_MAX: usize = 4;
/// Frequencies held for the channel scans, shared by the slots.
pub const CACHE: usize = 16;
/// How many stops ahead the Radio task asks for (a step is [`STEP_MS`], an answer a few ms).
pub const AHEAD: u16 = 4;
/// What [`ChanList::at`] answers for a stop whose frequency hasn't arrived: don't tune yet.
pub const PENDING: Freq10 = 0;
/// No position wanted, no priority channel.
pub const NO_WANT: u16 = u16::MAX;
/// A channel scan's positions fit 12 bits (SCAN-25: the slot's zone and the zones added with digits, 256 channels
/// each at most, CHAN-35, then the zone's two priority channels outside it).
pub const POS_MAX: u16 = 0x0FFF;

/// One slot's channel scan as the Radio task holds it (SCAN-25, decision 333): how many positions its list has
/// (the UI's list: the slot's zone's channels in number order, then those of the zones added with digits; Local's
/// nearest first) and the positions of its priority channels (a zone priority channel outside the list has a
/// position after it). 10 bytes: which channel is at a position, and its frequency, the UI answers when asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChanSpan {
    len: u16,
    prio: [u16; PRIO_MAX],
}

impl Default for ChanSpan {
    fn default() -> Self {
        Self::new()
    }
}

impl ChanSpan {
    pub const fn new() -> Self {
        ChanSpan { len: 0, prio: [NO_WANT; PRIO_MAX] }
    }

    /// Positions in the list (the priority channels after them not counted).
    pub fn len(&self) -> u16 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// A position the UI can be asked about: the list's, or a priority channel's after it.
    pub fn valid(&self, p: u16) -> bool {
        p < self.len || self.prio.contains(&p) && p != NO_WANT
    }

    /// Priority `k` (SCAN-12) at position `p`, [`NO_WANT`] for none.
    pub fn set_prio(&mut self, k: u8, p: u16) {
        if let Some(x) = self.prio.get_mut(k as usize) {
            *x = if p <= POS_MAX { p } else { NO_WANT };
        }
    }

    /// The `k`th priority channel's position, in order, skipping empty places.
    pub fn prio(&self, k: u8) -> Option<u16> {
        self.prio.iter().copied().filter(|&p| p != NO_WANT).nth(k as usize)
    }
}

/// One answer kept: under slot `slot - 1` (0: an empty place, so an empty cache is all zeros and is set up without
/// a table from slow flash: tools/slowcheck.py), position `pos` receives on `rx` (0: not a stop: a Skip-flagged, HF
/// or empty channel) and transmits on `tx` (0: the same).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    slot: u8,
    ready: bool,
    pub pos: u16,
    pub rx: Freq10,
    pub tx: Freq10,
    pub profile: RxProfile,
    pub tx_profile: RxProfile,
}

impl Entry {
    const NONE: Entry = Entry { slot: 0, ready: false, pos: 0, rx: 0, tx: 0, profile: RxProfile::NONE, tx_profile: RxProfile::NONE };

    /// The slot it is for.
    pub fn slot(&self) -> u8 {
        self.slot.wrapping_sub(1)
    }

    fn is(&self, slot: u8, pos: u16) -> bool {
        self.slot == slot.wrapping_add(1) && self.pos == pos
    }
}

/// A channel's resolved receive settings. Packed so a profile command, like a frequency command, stays 8 bytes.
/// Zero means no override (ordinary VFO/range reception); bit 31 marks a complete profile, including SQL 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(transparent)]
pub struct RxProfile(u32);

impl RxProfile {
    pub const NONE: Self = Self(0);

    pub fn new(mode: u8, squelch: u8, rx_tone: u16, rx_tail: bool) -> Self {
        Self(1 << 31 | rx_tone as u32 | (squelch.min(9) as u32) << 16 | (mode as u32 & 7) << 20 | (rx_tail as u32) << 23)
    }

    pub fn present(self) -> bool { self.0 >> 31 != 0 }
    pub fn mode(self) -> u8 { (self.0 >> 20 & 7) as u8 }
    pub fn squelch(self) -> u8 { (self.0 >> 16 & 15) as u8 }
    pub fn rx_tone(self) -> u16 { self.0 as u16 }
    pub fn rx_tail(self) -> bool { self.0 & 1 << 23 != 0 }
}

/// The channel scans' frequencies by (slot, position), shared by the slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreqCache {
    e: [Entry; CACHE],
    /// The next place to replace.
    next: u8,
}

impl Default for FreqCache {
    fn default() -> Self {
        Self::new()
    }
}

impl FreqCache {
    pub const fn new() -> Self {
        FreqCache { e: [Entry::NONE; CACHE], next: 0 }
    }

    pub fn get(&self, slot: u8, pos: u16) -> Option<Entry> {
        self.e.iter().find(|e| e.is(slot, pos) && e.ready).copied()
    }

    /// Begin an answer. Until its RX frequency commits it, the scanner still treats this position as pending.
    pub fn put_profile(&mut self, slot: u8, pos: u16, profile: RxProfile, keep: &[(u8, u16)]) {
        self.put_rx(slot, pos, 0, keep);
        if let Some(e) = self.e.iter_mut().find(|e| e.is(slot, pos)) {
            (e.ready, e.profile, e.tx_profile) = (false, profile, RxProfile::NONE);
        }
    }

    /// A position's receive frequency arrived (0: not a stop). `keep` are (slot, position) pairs not to be
    /// replaced (the stops being listened on and the priority channels).
    pub fn put_rx(&mut self, slot: u8, pos: u16, rx: Freq10, keep: &[(u8, u16)]) {
        if let Some(e) = self.e.iter_mut().find(|e| e.is(slot, pos)) {
            if e.ready { e.tx = 0; }
            (e.rx, e.ready) = (rx, true);
            return;
        }
        for _ in 0..CACHE {
            let i = self.next as usize % CACHE;
            self.next = ((i + 1) % CACHE) as u8;
            let x = self.e[i];
            if x.slot == 0 || !keep.contains(&(x.slot(), x.pos)) {
                self.e[i] = Entry { slot: slot.wrapping_add(1), ready: true, pos, rx, tx: 0, profile: RxProfile::NONE, tx_profile: RxProfile::NONE };
                return;
            }
        }
    }

    /// The position's transmit frequency (SCAN-22), after its receive one.
    pub fn put_tx(&mut self, slot: u8, pos: u16, tx: Freq10) {
        if let Some(e) = self.e.iter_mut().find(|e| e.is(slot, pos)) {
            e.tx = tx;
        }
    }

    pub fn put_tx_profile(&mut self, slot: u8, pos: u16, profile: RxProfile) {
        if let Some(e) = self.e.iter_mut().find(|e| e.is(slot, pos)) {
            e.tx_profile = profile;
        }
    }

    /// Forget one slot's (its scan starts again: the list may have changed).
    pub fn clear_slot(&mut self, slot: u8) {
        // field by field: a whole `Entry::NONE` would be copied from a constant in slow flash, read here from the
        // Radio task's interrupt context (tools/slowcheck.py)
        for e in self.e.iter_mut().filter(|e| e.slot == slot.wrapping_add(1)) {
            (e.slot, e.ready, e.pos, e.rx, e.tx, e.profile, e.tx_profile) = (0, false, 0, 0, 0, RxProfile::NONE, RxProfile::NONE);
        }
    }

    /// Forget everything.
    pub fn clear(&mut self) {
        *self = FreqCache::new();
    }
}

/// A channel scan's [`List`]: positions in the slot's list; a stop not yet in the cache is [`PENDING`], a position
/// the UI answered as not a stop is passed.
#[derive(Clone, Copy, Debug)]
pub struct ChanList<'a> {
    pub slot: u8,
    pub span: &'a ChanSpan,
    pub cache: &'a FreqCache,
}

impl List for ChanList<'_> {
    fn len(&self) -> u16 {
        self.span.len
    }

    fn at(&self, i: u16) -> Option<Freq10> {
        if !self.span.valid(i) {
            return None;
        }
        match self.cache.get(self.slot, i) {
            Some(e) => (e.rx != 0).then_some(e.rx),
            None => Some(PENDING),
        }
    }

    fn priority(&self, k: u8) -> Option<u16> {
        self.span.prio(k)
    }

    fn tx_at(&self, i: u16) -> Option<Freq10> {
        self.cache.get(self.slot, i).map(|e| e.tx).filter(|&t| t != 0)
    }
}

/// The position a channel scan is on in its list: the engine's, halved when it walks [`WithTx`] (`tx`).
pub fn chan_at(scan: &Scan, tx: bool) -> u16 {
    if tx {
        scan.pos() / 2
    } else {
        scan.pos()
    }
}

/// The position the Radio task asks for next for slot `slot`'s channel scan (`tx`: walking [`WithTx`]), if any:
/// the stop it is on, then its priority channels, then the next [`AHEAD`] positions in the scan's direction; the
/// first not yet answered.
pub fn want(scan: &Scan, slot: u8, span: &ChanSpan, cache: &FreqCache, tx: bool) -> Option<u16> {
    if !scan.running() || span.is_empty() {
        return None;
    }
    let missing = |p: u16| span.valid(p) && cache.get(slot, p).is_none();
    let here = chan_at(scan, tx);
    if missing(here) {
        return Some(here);
    }
    if let Some(p) = (0..PRIO_MAX as u8).filter_map(|k| span.prio(k)).find(|&p| missing(p)) {
        return Some(p);
    }
    let n = span.len as u32;
    let mut at = here as u32 % n;
    for _ in 0..AHEAD {
        at = if scan.up() { (at + 1) % n } else { (at + n - 1) % n };
        if at == here as u32 {
            return None;
        }
        if missing(at as u16) {
            return Some(at as u16);
        }
    }
    None
}

/// The (slot, position) pairs a slot's channel scan wants kept in the cache: where it is and its priority channels.
pub fn keep(scan: &Scan, slot: u8, span: &ChanSpan, tx: bool) -> [(u8, u16); 1 + PRIO_MAX] {
    let mut k = [(0xFF, NO_WANT); 1 + PRIO_MAX];
    k[0] = (slot, chan_at(scan, tx));
    for (i, p) in (0..PRIO_MAX as u8).filter_map(|j| span.prio(j)).enumerate() {
        k[1 + i] = (slot, p);
    }
    k
}

/// What a slot's scan walks: [`ChanList`], or with each channel's transmit frequency after its receive one
/// (SCAN-22), or a band or range ([`Range`]). One type for all, so the Radio task builds each scan step once, not
/// once per list type (ferrite#470).
#[derive(Clone, Copy, Debug)]
pub enum Walk<'a> {
    Plain(ChanList<'a>),
    Tx(WithTx<ChanList<'a>>),
    Range(Range<'a>),
}

impl List for Walk<'_> {
    fn len(&self) -> u16 {
        match self {
            Walk::Plain(l) => l.len(),
            Walk::Tx(l) => l.len(),
            Walk::Range(l) => l.len(),
        }
    }
    fn at(&self, i: u16) -> Option<Freq10> {
        match self {
            Walk::Plain(l) => l.at(i),
            Walk::Tx(l) => l.at(i),
            Walk::Range(l) => l.at(i),
        }
    }
    fn priority(&self, k: u8) -> Option<u16> {
        match self {
            Walk::Plain(l) => l.priority(k),
            Walk::Tx(l) => l.priority(k),
            Walk::Range(l) => l.priority(k),
        }
    }
}

/// The Radio task's channel scans, for the three slots (the firmware's and the simulators' fake radio's): the
/// slots' lists as lengths and the shared frequency cache, the commands that fill them, and the engine run on them.
/// About 300 bytes (decision 333: no bitmap of channel numbers).
#[derive(Clone, Debug)]
pub struct ChanScans {
    spans: [ChanSpan; 3],
    cache: FreqCache,
    /// The slot's scan is a channel scan (not a band or range scan).
    on: [bool; 3],
    /// Waiting for the frequency of the stop the scan is on: not ticked until it arrives.
    pending: [bool; 3],
    /// The profile actually receiving; retain it while the next position's answer is pending.
    profiles: [RxProfile; 3],
    /// SCAN-22 (0 1 6 3): channel scans walk [`WithTx`].
    pub tx: bool,
}

impl Default for ChanScans {
    fn default() -> Self {
        Self::new()
    }
}

impl ChanScans {
    pub const fn new() -> Self {
        ChanScans { spans: [ChanSpan::new(); 3], cache: FreqCache::new(), on: [false; 3], pending: [false; 3], profiles: [RxProfile::NONE; 3], tx: false }
    }

    /// The slot runs a channel scan.
    pub fn is_on(&self, slot: usize) -> bool {
        self.on[slot % 3]
    }

    pub fn awaiting_entry(&self, slot: usize) -> bool { self.on[slot % 3] && self.pending[slot % 3] }

    /// The slot's scan ended or was replaced (a band scan, a tune, stop).
    pub fn off(&mut self, slot: usize) {
        (self.on[slot % 3], self.pending[slot % 3]) = (false, false);
        self.profiles[slot % 3] = RxProfile::NONE;
    }

    /// Resume Stop keeps the hit's complete receive profile until a tune or explicit stop replaces it.
    /// Other endings return to the reference slot's settings.
    pub fn end(&mut self, slot: usize, on_hit: bool) {
        let i = slot % 3;
        (self.on[i], self.pending[i]) = (false, false);
        if !on_hit { self.profiles[i] = RxProfile::NONE; }
    }

    pub fn profile(&self, slot: usize) -> RxProfile {
        self.profiles[slot % 3]
    }

    fn receiving(&mut self, slot: usize, scan: &mut Scan) {
        let p = self.position(slot, scan);
        self.profiles[slot] = self.cache.get(slot as u8, if self.tx { p / 2 } else { p }).map_or(RxProfile::NONE, |e| {
            if self.tx && !p.is_multiple_of(2) && e.tx_profile.present() { e.tx_profile } else { e.profile }
        });
        scan.channel_mode(self.profiles[slot]);
    }

    fn position(&self, slot: usize, scan: &Scan) -> u16 {
        scan.look.and_then(|(k, _)| self.walk(slot).priority(k)).unwrap_or(scan.pos())
    }

    fn walk(&self, slot: usize) -> Walk<'_> {
        let l = ChanList { slot: (slot % 3) as u8, span: &self.spans[slot % 3], cache: &self.cache };
        if self.tx {
            Walk::Tx(WithTx(l))
        } else {
            Walk::Plain(l)
        }
    }

    /// The position `slot`'s scan is on in its list (whatever [`WithTx`] position it is at).
    pub fn chan(&self, slot: usize, scan: &Scan) -> u16 {
        let p = self.position(slot, scan);
        if self.tx { p / 2 } else { p }
    }

    /// A command for the channel scans: the list's length, priorities, resume rule, start, and the frequencies the
    /// UI sends. A frequency the stopped scan waited for comes back as `(slot, frequency)` to tune.
    pub fn cmd(&mut self, c: &crate::msg::RadioCmd, scans: &mut [Scan; 3], now: u32) -> Option<(usize, Freq10)> {
        use crate::msg::RadioCmd as C;
        match *c {
            C::ScanSet { slot, len } => {
                let i = slot as usize % 3;
                self.spans[i] = ChanSpan { len: len.min(POS_MAX), ..ChanSpan::new() };
                self.cache.clear_slot(i as u8);
                if self.on[i] {
                    let n = self.walk(i).len();
                    let sc = &mut scans[i];
                    sc.look = None;
                    sc.pos = if n == 0 { 0 } else { sc.pos % n };
                    sc.st = sc.step(now);
                    self.pending[i] = n != 0;
                }
            }
            C::ScanPrio { slot, k, pos } => self.spans[slot as usize % 3].set_prio(k, pos),
            C::ScanResume { slot, code } => scans[slot as usize % 3].resume = Resume::from_code(code),
            C::ScanAmDwell(ms) => scans.iter_mut().for_each(|s| s.set_am_dwell(ms)),
            C::ScanAmFast(on) => scans.iter_mut().for_each(|s| s.set_am_fast(on)),
            C::ScanTx(on) => self.tx = on,
            C::ScanChans { slot, from, prio_s } => {
                let i = slot as usize % 3;
                let sc = &mut scans[i];
                (sc.pace, sc.prio_ms) = (Pace::Channel, prio_s as u32 * 1000);
                sc.start(if self.tx { from.saturating_mul(2) } else { from }, now);
                (self.on[i], self.pending[i]) = (true, !self.spans[i].is_empty()); // first memory needs its profile too
                self.profiles[i] = RxProfile::NONE;
                self.cache.clear_slot(i as u8); // the list may have changed since the last scan
            }
            C::ScanEntryTx { slot, pos, tx } => self.cache.put_tx(slot % 3, pos, tx),
            C::ScanEntryProfile { slot, pos, profile } => {
                let keep = self.keeps(scans);
                self.cache.put_profile(slot % 3, pos, profile, &keep);
            }
            C::ScanEntryTxProfile { slot, pos, profile } => self.cache.put_tx_profile(slot % 3, pos, profile),
            C::ScanEntry { slot, pos, rx } => {
                let i = slot as usize % 3;
                let keep = self.keeps(scans);
                self.cache.put_rx(i as u8, pos, rx, &keep);
                if self.on[i] && self.pending[i] && self.chan(i, &scans[i]) == pos {
                    self.pending[i] = false;
                    if rx == 0 {
                        // not a stop after all (Skip, HF, gone): on to the next, as a step that ended
                        let o = scans[i].pass(&self.walk(i), now);
                        let o = self.tune(i, &mut scans[i], o);
                        return o.tune.map(|f| (i, f));
                    }
                    scans[i].restep(now);
                    let f = self.walk(i).at(self.position(i, &scans[i])).filter(|&f| f != PENDING);
                    if let Some(f) = f {
                        self.receiving(i, &mut scans[i]);
                        return Some((i, f));
                    }
                }
            }
            _ => {}
        }
        None
    }

    fn keeps(&self, scans: &[Scan; 3]) -> [(u8, u16); 3 * (1 + PRIO_MAX)] {
        let mut k = [(0xFF, NO_WANT); 3 * (1 + PRIO_MAX)];
        for i in (0..3).filter(|&i| self.on[i]) {
            k[i * (1 + PRIO_MAX)..(i + 1) * (1 + PRIO_MAX)].copy_from_slice(&keep(&scans[i], i as u8, &self.spans[i], self.tx));
        }
        k
    }

    /// The tune a step asks for: a [`PENDING`] one waits for its frequency (the scan isn't ticked meanwhile).
    fn tune(&mut self, slot: usize, scan: &mut Scan, mut out: Out) -> Out {
        if out.tune == Some(PENDING) {
            out.tune = None;
            self.pending[slot] = true;
        } else if out.tune.is_some() {
            self.receiving(slot, scan);
        }
        out
    }

    /// A tick of `slot`'s channel scan: `open` and `tone` as [`Scan::tick_toned`]. Nothing while its frequency is
    /// awaited.
    pub fn tick(&mut self, slot: usize, scan: &mut Scan, now: u32, open: bool) -> Out {
        self.tick_toned(slot, scan, now, open, Tone::Off)
    }

    pub fn tick_toned(&mut self, slot: usize, scan: &mut Scan, now: u32, open: bool, tone: Tone) -> Out {
        let i = slot % 3;
        if self.pending[i] {
            return Out::default();
        }
        let o = scan.tick_toned(&self.walk(i), now, open, tone);
        self.tune(i, scan, o)
    }

    /// \* on a hit (SCAN-11).
    pub fn skip_once(&mut self, slot: usize, scan: &mut Scan, now: u32) -> Out {
        let o = scan.skip_once(&self.walk(slot % 3), now);
        self.tune(slot % 3, scan, o)
    }

    /// â–²â–¼ (SCAN-16).
    pub fn dir(&mut self, slot: usize, scan: &mut Scan, up: bool, now: u32) -> Out {
        let o = scan.dir(up, &self.walk(slot % 3), now);
        self.tune(slot % 3, scan, o)
    }

    /// The (slot, position) to ask the UI for next ([`crate::msg::LiveAll::want`]), over the slots' channel scans.
    pub fn want(&self, scans: &[Scan; 3]) -> Option<(u8, u16)> {
        (0..3).filter(|&i| self.on[i]).find_map(|i| want(&scans[i], i as u8, &self.spans[i], &self.cache, self.tx).map(|p| (i as u8, p)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::freq::mhz;

    #[test]
    fn ending_on_a_hit_keeps_the_complete_profile_until_the_slot_is_tuned() {
        use crate::msg::RadioCmd as C;
        let (mut chans, mut scans) = (ChanScans::new(), [Scan::new(); 3]);
        let profile = RxProfile::new(7, 0, 0xc123, true);
        chans.cmd(&C::ScanSet { slot: 0, len: 2 }, &mut scans, 0);
        chans.cmd(&C::ScanResume { slot: 0, code: 12 }, &mut scans, 0);
        chans.cmd(&C::ScanChans { slot: 0, from: 0, prio_s: 0 }, &mut scans, 0);
        chans.cmd(&C::ScanEntryProfile { slot: 0, pos: 0, profile }, &mut scans, 0);
        chans.cmd(&C::ScanEntry { slot: 0, pos: 0, rx: mhz(118) }, &mut scans, 0);
        let mut stopped = false;
        for now in (10..=10_000).step_by(10) {
            let out = chans.tick(0, &mut scans[0], now, true);
            if out.ended {
                assert!(out.hit.is_some());
                chans.end(0, true);
                stopped = true;
                break;
            }
        }
        assert!(stopped);
        assert!(!chans.is_on(0));
        assert_eq!(chans.profile(0), profile, "mode, SQL0, DCS and tail all stay applied");
        chans.off(0);
        assert_eq!(chans.profile(0), RxProfile::NONE, "a tune clears the held profile");
    }

    #[test]
    fn ending_without_a_hit_restores_the_reference_profile() {
        use crate::msg::RadioCmd as C;
        let (mut chans, mut scans) = (ChanScans::new(), [Scan::new(); 3]);
        chans.cmd(&C::ScanSet { slot: 1, len: 1 }, &mut scans, 0);
        chans.cmd(&C::ScanChans { slot: 1, from: 0, prio_s: 0 }, &mut scans, 0);
        let profile = RxProfile::new(2, 9, 0, false);
        chans.cmd(&C::ScanEntryProfile { slot: 1, pos: 0, profile }, &mut scans, 0);
        chans.cmd(&C::ScanEntry { slot: 1, pos: 0, rx: mhz(118) }, &mut scans, 0);
        assert_eq!(chans.profile(1), profile);
        chans.end(1, false);
        assert_eq!(chans.profile(1), RxProfile::NONE);
        assert!(!chans.is_on(1));
    }

    #[test]
    fn memory_probe_uses_applied_sql_and_clear_noise_without_hiding_borderline_signals() {
        let regs = Some((138 << 8 | 134, 44 << 8 | 43));
        assert!(!channel_candidate(125, 10, false, 6, regs), "clearly below SQL6");
        for raw in 126..=150 { assert!(channel_candidate(raw, 10, false, 6, regs), "guard at {raw}"); }
        assert!(!channel_candidate(150, 52, false, 6, regs), "clearly noisy despite high RSSI");
        assert!(channel_candidate(150, 51, false, 6, regs), "noise guard");
        assert!(channel_candidate(0, 127, true, 6, regs), "the chip's carrier gets full confirmation");
        assert!(channel_candidate(0, 127, false, 0, regs), "SQL0 is always open");
        assert!(channel_candidate(0, 127, false, 6, None), "unknown limits never reject");
    }

    #[test]
    fn memory_probe_needs_two_fresh_quiet_samples_and_never_counts_rssi_as_a_hit() {
        let mut s = Scan { pace: Pace::Channel, ..Scan::new() };
        s.start(0, 0);
        assert_eq!(s.check(), Check::Channel);
        for t in [0, 9, 10, 10, 19] { assert_eq!(s.tick(&Chans, t, false), Out::default()); }
        assert_eq!(s.tick(&Chans, 20, false).tune, Chans.at(1));
        assert_eq!(s.hits, 0);
        assert_eq!(s.tick(&Chans, 30, true).hit, None, "a plausible RSSI/noise is not a hit");
        assert_eq!(s.check(), Check::Squelch);
        assert_eq!(s.tick(&Chans, 40, false).hit, None, "full detector/tone did not match");
        assert_eq!(s.tick(&Chans, 48, false).tune, Chans.at(2));
        assert_eq!(s.hits, 0);
    }

    #[test]
    fn possible_signal_on_second_probe_keeps_original_confirmation_budget() {
        let mut s = Scan { pace: Pace::Channel, ..Scan::new() };
        s.start(0, 0);
        s.tick(&Chans, 10, false);
        assert_eq!(s.tick(&Chans, 20, true), Out::default());
        assert_eq!(s.check(), Check::Squelch);
        assert_eq!(s.tick(&Chans, 28, true).hit, Some(0));

        s.start(0, 100);
        s.tick(&Chans, 110, true);
        assert_eq!(s.tick(&Chans, 130, true).hit, Some(0), "ordinary detection remains possible at20ms");
    }

    #[test]
    fn memory_probe_restarts_on_late_entries_and_guards_receiver_returns() {
        let mut s = Scan { pace: Pace::Channel, ..Scan::new() };
        s.start(0, 0);
        s.tick(&Chans, 10, false);
        s.restep(500);
        assert_eq!(s.tick(&Chans, 510, false), Out::default());
        s.reacquire(1000);
        assert_eq!(s.check(), Check::Squelch, "wake/watch return skips the early gate");
        assert_eq!(s.tick(&Chans, 1020, false), Out::default());
        assert_eq!(s.tick(&Chans, 1028, false).tune, Chans.at(1));
        assert_eq!(s.check(), Check::Channel, "the following warm step can probe");
        assert_eq!(s.due(), None, "no fast deadline wake is enabled for memories");
    }

    #[test]
    fn quiet_probe_timestamps_remain_distinct_across_clock_wrap() {
        let mut s = Scan { pace: Pace::Channel, ..Scan::new() };
        let start = u32::MAX - 5;
        s.start(0, start);
        assert_eq!(s.tick(&Chans, start, false), Out::default());
        assert_eq!(s.tick(&Chans, start.wrapping_add(10), false), Out::default());
        assert_eq!(s.tick(&Chans, start.wrapping_add(20), false).tune, Chans.at(1));
    }

    #[test]
    fn am_waits_for_receiver_settling_and_never_uses_the_early_probe() {
        let mut s = Scan { pace: Pace::Am, ..Scan::new() };
        s.start(0, 0);
        assert_eq!(s.check(), Check::Squelch);
        assert_eq!(s.tick(&Chans, 20, false), Out::default());
        assert_eq!(s.tick(&Chans, AM_STEP_MS / 2 - 1, true).hit, None);
        assert_eq!(s.tick(&Chans, AM_STEP_MS / 2, true).hit, Some(0));
        s.start(0, 100);
        assert_eq!(s.tick(&Chans, 100 + AM_STEP_MS - 1, false).tune, None);
        assert_eq!(s.tick(&Chans, 100 + AM_STEP_MS, false).tune, Chans.at(1));
    }

    #[test]
    fn optional_am_fast_requires_distinct_settled_reads_and_full_hit_confirmation() {
        let mut s = Scan::new();
        s.set_am_fast(true);
        s.pace = s.am_pace();
        s.start(0, 0);
        assert_eq!(s.check(), Check::Channel);
        assert_eq!(s.tick(&Chans, 10, false), Out::default());
        assert_eq!(s.tick(&Chans, 20, false), Out::default());
        assert_eq!(s.tick(&Chans, 30, false), Out::default());
        assert_eq!(s.tick(&Chans, 30, false), Out::default(), "one repeated timestamp is not two readings");
        assert_eq!(s.tick(&Chans, 40, false).tune, Chans.at(1));
        assert_eq!(s.checks, 1);
        s.start(0, 100);
        assert_eq!(s.tick(&Chans, 130, true).hit, None, "RSSI is only a candidate");
        assert_eq!(s.check(), Check::Squelch);
        assert_eq!(s.tick(&Chans, 131, false).hit, None);
        assert_eq!(s.tick(&Chans, 140, true).hit, Some(0));
        s.start(0, 200);
        s.reacquire(220);
        assert_eq!(s.check(), Check::Squelch, "watch return bypasses the fast gate");
        assert_eq!(s.tick(&Chans, 250, false), Out::default());
        assert_eq!(s.tick(&Chans, 270, false).tune, Chans.at(1));
        s.start(0, 300);
        s.tick(&Chans, 320, false);
        s.set_am_fast(false);
        assert_eq!(s.check(), Check::Squelch);
        assert_eq!(s.tick(&Chans, 330, false), Out::default());
        assert_eq!(s.tick(&Chans, 350, false).tune, Chans.at(1));
    }

    #[test]
    fn am_precheck_keeps_weak_borderlines_unknown_agc_sql0_and_carriers() {
        assert!(am_candidate(0, false, 9, Some(200)), "zero may be unsettled AGC");
        assert!(am_candidate(175, false, 4, Some(199)), "12 dB guard includes its boundary");
        assert!(!am_candidate(174, false, 4, Some(199)));
        assert!(am_candidate(50, false, 0, Some(199)));
        assert!(am_candidate(50, true, 9, Some(199)));
        assert!(am_candidate(50, false, 9, None));
        let mut cs = ChanScans::new();
        let mut scans = [Scan::new(); 3];
        cs.cmd(&crate::msg::RadioCmd::ScanAmFast(true), &mut scans, 0);
        assert!(scans.iter().all(|s| s.am_pace() == Pace::AmFast));
        scans[0].channel_mode(RxProfile::NONE);
        assert_eq!(scans[0].pace, Pace::Channel, "FM retains its existing detector and timing");
    }

    #[test]
    fn adaptive_fast_shortens_quiet_airband_but_retains_a_low_sql_margin() {
        use crate::adaptive_sql::{Config, Detector, Reading};
        for (level, end) in [(9, 40), (1, 50)] {
            let mut detector = Detector::new();
            detector.configure(Config { profile: 1, ..Config::DEFAULT });
            let mut s = Scan::new();
            s.set_am_fast(true);
            s.pace = s.am_pace();
            s.start(0, 0);
            for now in (0..=end).step_by(10) {
                let vote = detector.observe(0, Reading { now, freq: 12_000_000, mode: 2, level,
                    raw: 80, noise: 55, seed: 80, monitor: false });
                let candidate = if s.check() == Check::Channel { am_adaptive_candidate(80, false, level, &vote) } else { vote.open };
                let out = s.tick(&Chans, now, candidate);
                assert_eq!(out.tune, if now == end { Chans.at(1) } else { None }, "SQL{level} at {now} ms");
                assert_eq!(out.hit, None, "quiet RSSI never becomes a hit");
                if level == 9 && now == 30 {
                    assert!(am_candidate(80, false, level, Some(vote.live.open)), "the calibrated guard would retain this quiet floor");
                    assert!(!candidate);
                    assert_eq!(s.tick(&Chans, now, candidate).tune, None, "a repeated timestamp is not another observation");
                }
            }
        }
    }

    #[test]
    fn adaptive_am_precheck_keeps_borderlines_and_uncertain_observations() {
        use crate::adaptive_sql::{Live, Vote};
        let quiet = Vote { settled: true, live: Live { floor: 80, open: 102, ..Live::default() }, ..Vote::default() };
        assert!(!am_adaptive_candidate(80, false, 9, &quiet));
        assert!(am_adaptive_candidate(90, false, 9, &quiet), "a signal within 6 dB of the gate keeps full detection");
        for vote in [Vote { settled: false, ..quiet }, Vote { fresh: true, ..quiet },
            Vote { pending: true, ..quiet }, Vote { open: true, ..quiet }, Vote::default()] {
            assert!(am_adaptive_candidate(80, false, 9, &vote));
        }
        assert!(am_adaptive_candidate(0, false, 9, &quiet));
        assert!(am_adaptive_candidate(80, false, 0, &quiet));
        assert!(am_adaptive_candidate(80, true, 9, &quiet));
    }

    #[test]
    fn am_test_dwell_reaches_every_engine_and_survives_restarts_without_changing_fm() {
        use crate::msg::RadioCmd as C;
        let mut cs = ChanScans::new();
        let mut scans = [Scan::new(); 3];
        for ms in [20, 35, 70, 100, 200] {
            cs.cmd(&C::ScanAmDwell(ms), &mut scans, 0);
            for s in &mut scans {
                assert_eq!(s.am_dwell_ms(), ms);
                s.pace = Pace::Am;
                s.start(0, 1000);
                assert_eq!(s.check(), Check::Squelch, "AM never uses early RSSI rejection");
                assert_eq!(s.tick(&Chans, 1000 + ms as u32 - 1, false).tune, None);
                assert_eq!(s.tick(&Chans, 1000 + ms as u32, false).tune, Chans.at(1));
                s.start(0, 2000);
                assert_eq!(s.tick(&Chans, 2000 + ms as u32 / 2 - 1, true).hit, None);
                assert_eq!(s.tick(&Chans, 2000 + ms as u32 / 2, true).hit, Some(0));
                s.pace = Pace::Full;
                s.start(0, 3000);
                assert_eq!(s.tick(&Chans, 3000 + STEP_MS - 1, false).tune, None);
                assert_eq!(s.tick(&Chans, 3000 + STEP_MS, false).tune, Chans.at(1));
            }
        }
        for (request, bounded) in [(0, AM_MIN_MS), (255, AM_MAX_MS)] {
            cs.cmd(&C::ScanAmDwell(request), &mut scans, 0);
            assert!(scans.iter().all(|s| s.am_dwell_ms() == bounded));
        }
        assert_eq!(Scan::new().am_dwell_ms(), 50, "a new session restores the default");
    }

    #[test]
    fn am_priority_look_uses_the_selected_test_dwell() {
        for ms in [20, 100] {
            let mut s = Scan { pace: Pace::Am, ..Scan::new() };
            s.set_am_dwell(ms);
            s.start(0, 0);
            s.look = Some((0, 1000));
            assert_eq!(s.tick(&Chans, 1000 + ms as u32 / 2 - 1, true).hit, None);
            assert!(s.tick(&Chans, 1000 + ms as u32 / 2, true).hit.is_some());
        }
    }

    #[test]
    fn scan_counts_completed_checks_not_polls_or_time_held_on_a_hit() {
        let mut s = Scan { pace: Pace::Am, ..Scan::new() };
        s.start(0, 0);
        for now in (0..AM_STEP_MS).step_by(10) { s.tick(&Chans, now, false); }
        assert_eq!(s.checks, 0);
        s.tick(&Chans, AM_STEP_MS, false);
        assert_eq!(s.checks, 1);
        assert!(s.tick(&Chans, AM_STEP_MS + AM_STEP_MS / 2, true).hit.is_some());
        assert_eq!(s.checks, 2);
        s.tick(&Chans, 1000, true);
        assert_eq!(s.checks, 2, "holding audio is not another frequency checked");
        s.start(0, 1100);
        assert_eq!(s.checks, 2, "restart keeps the monotonic counter for UI sampling");
    }

    #[test]
    fn periodic_scan_poll_includes_io_without_catch_up_or_starving_other_tasks() {
        assert_eq!(periodic_wake(100, 103, 10), 110);
        assert_eq!(periodic_wake(100, 109, 10), 111);
        assert_eq!(periodic_wake(100, 140, 10), 150);
        assert_eq!(periodic_wake(142, 145, 10), 152);
        assert_eq!(periodic_wake(u64::MAX - 1, u64::MAX, 10), u64::MAX);
    }

    #[test]
    fn watch_time_away_does_not_consume_a_channels_listen_window() {
        let list = Range { lo: mhz(145), hi: mhz(146), step: 1000, skipped: &[] };
        let mut scan = Scan::new();
        scan.start(0, 0);
        assert_eq!(scan.tick(&list, 20, false).tune, None);
        scan.reacquire(1000);
        assert_eq!(scan.tick(&list, 1000, true).hit, None, "no hit from the first returning sample");
        assert_eq!(scan.tick(&list, 1000 + STEP_MS - 1, false).tune, None);
        assert_eq!(scan.tick(&list, 1000 + STEP_MS, false).tune, Some(mhz(145) + 1000));
        scan.tick(&list, 1000 + STEP_MS + STEP_MS / 2, true);
        assert!(scan.on_hit());
        scan.reacquire(2000);
        assert!(scan.on_hit(), "a held hit is not restarted");
    }

    #[test]
    fn channel_profile_is_atomic_and_survives_a_pending_next_channel() {
        use crate::msg::RadioCmd as C;
        let mut scans = core::array::from_fn(|_| Scan::new());
        let mut cs = ChanScans::new();
        cs.cmd(&C::ScanSet { slot: 0, len: 2 }, &mut scans, 0);
        cs.cmd(&C::ScanChans { slot: 0, from: 0, prio_s: 0 }, &mut scans, 0);
        assert_eq!(cs.tick(0, &mut scans[0], 0, false).tune, None);
        let am = RxProfile::new(2, 4, 0, false);
        let nfm = RxProfile::new(1, 6, 885, true);
        cs.cmd(&C::ScanEntryProfile { slot: 0, pos: 0, profile: am }, &mut scans, 0);
        assert_eq!(cs.want(&scans), Some((0, 0)), "a profile is not a complete frequency answer");
        assert_eq!(cs.tick(0, &mut scans[0], 500, true).hit, None, "no hit while waiting");
        assert_eq!(cs.cmd(&C::ScanEntry { slot: 0, pos: 0, rx: mhz(156) }, &mut scans, 500), Some((0, mhz(156))));
        assert_eq!(cs.profile(0), am);
        assert_eq!(cs.tick(0, &mut scans[0], 500 + STEP_MS, false).tune, None, "AM does not reject at28ms");
        cs.tick(0, &mut scans[0], 500 + AM_STEP_MS, false);
        assert_eq!(cs.want(&scans), Some((0, 1)));
        cs.cmd(&C::ScanEntryProfile { slot: 0, pos: 1, profile: nfm }, &mut scans, 600);
        assert_eq!(cs.profile(0), am, "the old frequency retains its own profile until commit");
        assert_eq!(cs.cmd(&C::ScanEntry { slot: 0, pos: 1, rx: mhz(156) }, &mut scans, 600), Some((0, mhz(156))));
        assert_eq!(cs.profile(0), nfm, "same frequency, different memory settings");
        cs.off(0);
        assert_eq!(cs.profile(0), RxProfile::NONE, "return to the reference settings");
    }

    #[test]
    fn channel_input_uses_its_own_tone_and_priority_uses_the_looked_at_profile() {
        use crate::msg::RadioCmd as C;
        let mut scans = core::array::from_fn(|_| Scan::new());
        let mut cs = ChanScans::new();
        cs.cmd(&C::ScanTx(true), &mut scans, 0);
        cs.cmd(&C::ScanSet { slot: 0, len: 2 }, &mut scans, 0);
        cs.cmd(&C::ScanPrio { slot: 0, k: 0, pos: 1 }, &mut scans, 0);
        cs.cmd(&C::ScanChans { slot: 0, from: 0, prio_s: 1 }, &mut scans, 0);
        let output = RxProfile::new(1, 3, 885, false);
        let input = RxProfile::new(1, 3, 1230, false);
        let priority = RxProfile::new(7, 5, 0, true);
        for (pos, p) in [(0, output), (1, priority)] {
            cs.cmd(&C::ScanEntryProfile { slot: 0, pos, profile: p }, &mut scans, 0);
            if pos == 0 {
                cs.cmd(&C::ScanEntryTx { slot: 0, pos, tx: mhz(145) }, &mut scans, 0);
                cs.cmd(&C::ScanEntryTxProfile { slot: 0, pos, profile: input }, &mut scans, 0);
            }
            cs.cmd(&C::ScanEntry { slot: 0, pos, rx: mhz(146) + pos as u32 * 100 }, &mut scans, 0);
        }
        cs.tick(0, &mut scans[0], 0, false);
        assert_eq!(cs.profile(0), output);
        assert_eq!(cs.tick(0, &mut scans[0], STEP_MS, false).tune, Some(mhz(145)));
        assert_eq!(cs.profile(0), input);
        let o = cs.tick(0, &mut scans[0], 1000, false);
        assert_eq!(o.tune, Some(mhz(146) + 100));
        assert_eq!(cs.chan(0, &scans[0]), 1);
        assert_eq!(cs.profile(0), priority);
    }

    #[test]
    fn profile_zero_squelch_and_dcs_are_lossless() {
        let p = RxProfile::new(7, 0, 0xc123, true);
        assert!(p.present() && !RxProfile::NONE.present());
        assert_eq!((p.mode(), p.squelch(), p.rx_tone(), p.rx_tail()), (7, 0, 0xc123, true));
        assert_eq!(core::mem::size_of::<RxProfile>(), 4);
    }

    #[test]
    fn refreshing_a_running_list_waits_for_new_settings_and_handles_shrinking() {
        use crate::msg::RadioCmd as C;
        let mut scans = [Scan::new(); 3];
        let mut cs = ChanScans::new();
        cs.cmd(&C::ScanSet { slot: 0, len: 3 }, &mut scans, 0);
        cs.cmd(&C::ScanChans { slot: 0, from: 2, prio_s: 0 }, &mut scans, 0);
        let old = RxProfile::new(2, 4, 0, false);
        cs.cmd(&C::ScanEntryProfile { slot: 0, pos: 2, profile: old }, &mut scans, 0);
        cs.cmd(&C::ScanEntry { slot: 0, pos: 2, rx: mhz(156) }, &mut scans, 0);
        assert_eq!(cs.profile(0), old);
        cs.cmd(&C::ScanSet { slot: 0, len: 1 }, &mut scans, 100);
        assert_eq!(cs.want(&scans), Some((0, 0)), "a removed position wraps into the shorter list");
        assert_eq!(cs.tick(0, &mut scans[0], 1000, true).hit, None, "stale settings never produce a hit");
        let new = RxProfile::new(1, 6, 885, true);
        cs.cmd(&C::ScanEntryProfile { slot: 0, pos: 0, profile: new }, &mut scans, 1000);
        assert_eq!(cs.cmd(&C::ScanEntry { slot: 0, pos: 0, rx: mhz(156) }, &mut scans, 1000), Some((0, mhz(156))));
        assert_eq!(cs.profile(0), new, "same frequency gets refreshed settings");
        cs.cmd(&C::ScanSet { slot: 0, len: 0 }, &mut scans, 1100);
        assert_eq!(cs.want(&scans), None);
        assert!(cs.tick(0, &mut scans[0], 1100 + STEP_MS, false).ended);
    }

    /// Ten channels; 3 has its Skip flag; 7 is priority.
    struct Chans;
    impl List for Chans {
        fn len(&self) -> u16 {
            10
        }
        fn at(&self, i: u16) -> Option<Freq10> {
            (i != 3 && i < 10).then(|| mhz(146) + i as u32 * 1_250)
        }
        fn priority(&self, k: u8) -> Option<u16> {
            (k == 0).then_some(7)
        }
    }

    fn walk(s: &mut Scan, l: &impl List, from: u32, to: u32, open: impl Fn(u16) -> bool) -> u32 {
        let mut t = from;
        while t < to {
            s.tick(l, t, open(s.pos));
            t += 10;
        }
        t
    }

    /// SCAN-4, VFO-18.1 (ferrite#616): a range at the 8.33 kHz step walks the airband's grid (25 kHz / 3), not a
    /// flat 8.330 kHz: every third step a whole 25 kHz, the top of 118–137 MHz exactly on 137.000, and a frequency
    /// finds its own position.
    #[test]
    fn a_range_at_833_walks_the_grid() {
        let r = Range { lo: mhz(118), hi: mhz(137), step: STEP_833, skipped: &[] };
        assert_eq!([r.at(1), r.at(2), r.at(3)], [Some(mhz(118) + 833), Some(mhz(118) + 1_667), Some(mhz(118) + 2_500)]);
        assert_eq!(r.len(), 19 * 1_000 / 25 * 3 + 1, "every 8.33 kHz channel, both ends");
        assert_eq!(r.at(r.len() - 1), Some(mhz(137)), "no drift by the top");
        for i in [0u16, 1, 2, 3, 1_000, 2_280] {
            assert_eq!(range_pos(&r, r.at(i).unwrap()), i);
        }
        let flat = Range { lo: mhz(146), hi: mhz(147), step: 1_250, skipped: &[] };
        assert_eq!((flat.at(3), flat.len()), (Some(mhz(146) + 3_750), 81), "other steps as before");
    }

    /// Experimental 28 ms step, with the existing half-step hit rule. SQL-17: `listening` (the open delay at
    /// 0) on a step and a priority look, not on a hit. This checks software timing, not hardware settling.
    #[test]
    fn step_listens_28_ms_and_open_delay_follows() {
        let mut s = Scan { resume: Resume::Drop, prio_ms: 1_000, ..Scan::new() };
        assert!(!s.listening(), "off");
        s.start(0, 0);
        assert!(s.listening(), "a step");
        assert_eq!(s.tick(&Chans, 13, true), Out::default(), "before the half-step: not yet a hit");
        assert_eq!(s.tick(&Chans, 27, false), Out::default(), "still listening at 27 ms");
        assert_eq!(s.tick(&Chans, 28, false).tune, Some(mhz(146) + 1_250), "on after 28 ms");
        assert_eq!(s.tick(&Chans, 41, true).hit, None);
        assert_eq!(s.tick(&Chans, 42, true).hit, Some(1), "open 14 ms after its retune: a hit");
        assert!(!s.listening(), "on a hit: ordinary receive");
        s.tick(&Chans, 1_000, true);
        assert!(s.listening(), "a priority look from the hit");
    }

    /// SCAN-20.4 (decision 585, ferrite#585): on a stop with a receive tone, a carrier without it is no hit: the step
    /// waits for the tone a bounded time and goes on; with it, a hit as soon as it is heard.
    #[test]
    fn a_toned_stop_hits_only_on_its_tone() {
        let mut s = Scan { resume: Resume::Drop, ..Scan::new() };
        s.start(0, 0);
        let (wrong, right) = (Tone::Ctcss(false), Tone::Ctcss(true));
        // A carrier without the tone is held beyond the normal step, until the bounded tone wait.
        let mut t = 0;
        while t < 20 + TONE_WAIT_CTCSS_MS {
            let o = s.tick_toned(&Chans, t, true, wrong);
            assert_eq!((o.hit, o.tune), (None, None), "{t} ms: waiting for the tone");
            assert!(s.listening(), "the tone wait listens as a step");
            t += 10;
        }
        let o = s.tick_toned(&Chans, t, true, wrong);
        assert_eq!((o.hit, o.tune), (None, Some(mhz(146) + 1_250)), "the wait bounded: on to the next stop");
        assert_eq!(s.hits, 0);
        // the tone comes during the wait: a hit then
        let t0 = t;
        assert_eq!(s.tick_toned(&Chans, t0 + 40, true, wrong).hit, None, "the carrier counts, the tone not yet");
        assert_eq!(s.tick_toned(&Chans, t0 + 150, true, wrong).hit, None, "past the 70 ms step, still waiting");
        assert_eq!(s.tick_toned(&Chans, t0 + 160, true, right).hit, Some(1), "its tone heard: a hit");
        assert!(s.on_hit());
        // the tone heard when the carrier counts: a hit at once, as without a tone
        let mut s = Scan { resume: Resume::Drop, ..Scan::new() };
        s.start(0, 0);
        assert_eq!(s.tick_toned(&Chans, 35, true, Tone::Dcs(true)).hit, Some(0));
    }

    /// SCAN-20.4: the carrier drops during the tone wait: on at once; a DCS code waits longer than a CTCSS tone.
    #[test]
    fn the_tone_wait_ends_on_a_drop_and_dcs_waits_longer() {
        let mut s = Scan { resume: Resume::Drop, ..Scan::new() };
        s.start(0, 0);
        assert_eq!(s.tick_toned(&Chans, 40, true, Tone::Ctcss(false)).tune, None);
        assert_eq!(s.tick_toned(&Chans, 50, false, Tone::Ctcss(false)).tune, Some(mhz(146) + 1_250), "dropped: on");
        let mut s = Scan { resume: Resume::Drop, ..Scan::new() };
        s.start(0, 0);
        s.tick_toned(&Chans, 40, true, Tone::Dcs(false));
        assert_eq!(s.tick_toned(&Chans, 40 + TONE_WAIT_CTCSS_MS, true, Tone::Dcs(false)).tune, None, "DCS still waiting");
        assert_eq!(s.tick_toned(&Chans, 40 + TONE_WAIT_DCS_MS, true, Tone::Dcs(false)).tune, Some(mhz(146) + 1_250));
    }

    // SCAN-20.4: the tone waits are bounded, DCS's the longer
    const _: () = assert!(TONE_WAIT_DCS_MS > TONE_WAIT_CTCSS_MS && TONE_WAIT_DCS_MS <= 500);

    /// SCAN-20.4: a stop without a receive tone keeps SCAN-20.1's timing exactly; `Tone::of` reads the slot's code.
    #[test]
    fn an_untoned_stop_is_unchanged() {
        let mut s = Scan { resume: Resume::Drop, ..Scan::new() };
        s.start(0, 0);
        assert_eq!(s.tick_toned(&Chans, 13, true, Tone::Off).hit, None);
        assert_eq!(s.tick_toned(&Chans, 14, true, Tone::Off).hit, Some(0), "the original half-dwell hit timing");
        let mut s = Scan { resume: Resume::Drop, ..Scan::new() };
        s.start(0, 0);
        assert_eq!(s.tick_toned(&Chans, 28, false, Tone::Ctcss(false)).tune, Some(mhz(146) + 1_250), "a quiet toned stop keeps the original dwell");
        assert_eq!((Tone::of(0, false), Tone::of(885, false), Tone::of(0x8000 | 0o23, true)), (Tone::Off, Tone::Ctcss(false), Tone::Dcs(true)));
    }

    #[test]
    fn range_list() {
        let skipped = [mhz(146) + 2_500];
        let r = Range { lo: mhz(146), hi: mhz(146) + 5_000, step: 1_250, skipped: &skipped };
        assert_eq!(r.len(), 5);
        assert_eq!(r.at(1), Some(mhz(146) + 1_250));
        assert_eq!(r.at(2), None, "a skipped frequency");
        assert_eq!(r.at(5), None);
    }

    #[test]
    fn walks_in_order_past_flagged_channels() {
        let mut s = Scan::new();
        s.start(2, 0);
        let mut seen = std::vec::Vec::new();
        for t in (0..400).step_by(10) {
            if let Some(f) = s.tick(&Chans, t, false).tune {
                seen.push(((f - mhz(146)) / 1_250) as u16);
            }
        }
        assert_eq!(seen[..4], [4, 5, 6, 7]);
        s.dir(false, &Chans, 400);
        let mut down = std::vec::Vec::new();
        for t in (400..600).step_by(10) {
            if let Some(f) = s.tick(&Chans, t, false).tune {
                down.push(((f - mhz(146)) / 1_250) as u16);
            }
        }
        assert!(down.windows(2).all(|w| w[1] == (w[0] + 9) % 10 || w[1] == 2 && w[0] == 4), "down, past 3: {down:?}");
    }

    #[test]
    fn hit_resume_on_drop_and_time() {
        let mut s = Scan { resume: Resume::Drop, ..Scan::new() };
        s.start(0, 0);
        let t = walk(&mut s, &Chans, 0, 200, |p| p == 2);
        assert!(s.on_hit() && s.pos() == 2 && s.hits == 1);
        let t = walk(&mut s, &Chans, t, t + 10_000, |p| p == 2);
        assert!(s.on_hit(), "carrier still there: stays (Drop)");
        let t2 = walk(&mut s, &Chans, t, t + RESUME_WAIT_MS - 20, |_| false);
        assert!(s.on_hit(), "in the resume wait");
        walk(&mut s, &Chans, t2, t2 + 40, |_| false);
        assert!(!s.on_hit() && s.pos() == 4);

        let mut s = Scan { resume: Resume::Time(5), ..Scan::new() };
        s.start(0, 0);
        let t = walk(&mut s, &Chans, 0, 200, |p| p == 2);
        walk(&mut s, &Chans, t, t + 10_000, |p| p == 2);
        assert!(s.on_hit() && s.pos() == 2, "a timed resume stays while the carrier is on (SCAN-5.1)");

        let mut s = Scan { resume: Resume::Never, ..Scan::new() };
        s.start(0, 0);
        walk(&mut s, &Chans, 0, 200, |p| p == 2);
        assert!(!s.running() && s.pos() == 2);
    }

    /// SCAN-5.1, SCAN-20.2 (decision 562, ferrite#493): a 5 s resume waits 5 s after the carrier drops, not
    /// [`RESUME_WAIT_MS`]; a carrier back inside the wait keeps the scan on the hit, and the wait starts again at
    /// the next drop.
    #[test]
    fn timed_resume_waits_its_time_after_the_drop() {
        for secs in [5u8, 10] {
            let wait = secs as u32 * 1000;
            let mut s = Scan { resume: Resume::Time(secs), ..Scan::new() };
            s.start(0, 0);
            let t = walk(&mut s, &Chans, 0, 200, |p| p == 2);
            assert!(s.on_hit() && s.pos() == 2);
            // A short transmission: 1 s of carrier, then it drops.
            let t = walk(&mut s, &Chans, t, t + 1_000, |p| p == 2);
            let t2 = walk(&mut s, &Chans, t, t + RESUME_WAIT_MS + 500, |_| false);
            assert!(s.on_hit(), "{secs} s: still on the hit past the 2 s carrier-drop wait");
            // The carrier comes back inside the wait, then drops again: the wait starts over.
            let t3 = walk(&mut s, &Chans, t2, t2 + 500, |p| p == 2);
            let t4 = walk(&mut s, &Chans, t3, t3 + wait - 20, |_| false);
            assert!(s.on_hit() && s.pos() == 2, "{secs} s: in the wait from the second drop");
            walk(&mut s, &Chans, t4, t4 + 40, |_| false);
            assert!(!s.on_hit() && s.pos() == 4, "{secs} s: on {secs} s after the drop");
        }
    }

    #[test]
    fn keys_on_a_hit() {
        let mut s = Scan::new();
        s.start(0, 0);
        let t = walk(&mut s, &Chans, 0, 200, |p| p == 2 || p == 5);
        assert_eq!(s.pos(), 2);
        // * : skipped for this scan, counted.
        let o = s.skip_once(&Chans, t);
        assert_eq!((s.skips, o.tune), (1, Some(mhz(146) + 4 * 1_250)));
        // Round again: 2 is passed over.
        let t = walk(&mut s, &Chans, t, t + 2_000, |p| p == 5);
        assert_eq!(s.pos(), 5);
        // # : handed back to store; not counted.
        let (p, _) = s.skip_lasting(&Chans, t);
        assert_eq!((p, s.skips), (Some(5), 1));
        // â–²â–¼ off a hit: no skip counted.
        let t = walk(&mut s, &Chans, t, t + 2_000, |p| p == 8);
        assert!(s.on_hit() && s.pos() == 8);
        s.dir(false, &Chans, t);
        assert_eq!((s.pos(), s.skips), (7, 1));
        // Not on a hit: the keys only turn.
        assert_eq!(s.skip_lasting(&Chans, t).0, None);
    }

    #[test]
    fn ptt_ends_on_the_hit_or_the_start() {
        let mut s = Scan::new();
        s.start(1, 0);
        walk(&mut s, &Chans, 0, 200, |p| p == 4);
        assert_eq!(s.ptt(), 4);
        assert!(!s.running());
        s.start(1, 0);
        walk(&mut s, &Chans, 0, 100, |_| false);
        assert_eq!(s.ptt(), 1);
    }

    /// The Radio task's main loop over [`tick_wake`] for 1 s of time: each tick takes `cost` ms and steps the scan
    /// only when `steps(t)` (the tick returned early otherwise); `setup` runs on the scan first. Returns (ticks,
    /// steps, the least gap between a tick's end and the next tick).
    fn run_loop(cost: u64, steps: impl Fn(u64) -> bool, setup: impl FnOnce(&mut Scan)) -> (u32, u32, u64) {
        let skipped = [];
        let r = Range { lo: mhz(430), hi: mhz(450), step: 1_250, skipped: &skipped };
        let mut s = Scan { pace: Pace::Range, resume: Resume::Drop, ..Scan::new() };
        s.start(0, 1_000);
        setup(&mut s);
        let (mut started, mut ticked) = (1_000u64, 1_000u64);
        let (mut ticks, mut stepped, mut gap) = (0u32, 0u32, u64::MAX);
        while ticked < 2_000 {
            let due = s.due().map(|d| d as u64);
            // The firmware's floor (never a wait on a time already past) is 1 ms after now = `ticked`.
            let t = tick_wake(started, ticked, 10, due).max(ticked + 1);
            gap = gap.min(t - ticked);
            (started, ticks) = (t, ticks + 1);
            if steps(t) {
                stepped += s.tick(&r, t as u32, false).tune.is_some() as u32;
            }
            ticked = t + cost;
        }
        (ticks, stepped, gap)
    }

    /// SCAN-21: a Radio task ticking every 10 ms (its tick taking 2 ms) and also at each fast step's end (`due`)
    /// steps every FAST_STEP_MS plus the tick's own time (about 58 a second); on the 10 ms tick alone a step waits
    /// for the second tick past its 15 ms (24 ms, 41 a second, before any false alarm's 70 ms confirm).
    #[test]
    fn fast_pass_ticks_on_its_due_time() {
        let (_, with, gap) = run_loop(2, |_| true, |_| {});
        assert!(with >= 1_000 / (FAST_STEP_MS + 2) - 1, "{with} steps a second ticking on the due time");
        assert!(gap >= MIN_GAP_MS);
        assert_eq!(Scan::new().due(), None, "nothing running: nothing due");
        assert_eq!(tick_wake(0, 2, 10, None), 12, "no scan: the 10 ms tick");
    }

    /// SCAN-21, decision 165: whatever the tick does, the loop never runs it more often than its period, plus once per
    /// fast step the tick takes; a due time the tick didn't move is never woken on twice. The 1 ms loop this
    /// replaced (a due time in the past, `min`ed into every wait) is checked to spin in the same model.
    #[test]
    fn scan_due_never_spins_the_radio_task() {
        // The tick never steps the scan (HF mode, Battery Save asleep, scope, counter, keyed, crossband): the
        // 10 ms tick alone, not one tick a ms.
        let (ticks, steps, gap) = run_loop(1, |_| false, |_| {});
        assert_eq!(steps, 0);
        assert!(ticks <= 1_000 / 11 + 2, "{ticks} ticks a second with a stale due time");
        assert!(gap >= MIN_GAP_MS);
        // The same with the earlier wake (the due time `min`ed in whether or not it was past): a tick every 2 ms.
        let (mut ticked, mut ticks) = (1_000u64, 0);
        let due = 1_015u64;
        while ticked < 2_000 {
            let t = (ticked + 10).min(due).max(ticked + 1);
            (ticked, ticks) = (t + 1, ticks + 1);
        }
        assert!(ticks >= 450, "{ticks}: the old wake spins");
        // Excluded for a while (keyed for 300 ms, say), then stepped again: the scan goes on at full speed after.
        let (_, steps, gap) = run_loop(2, |t| !(1_200..1_500).contains(&t), |_| {});
        assert!(steps >= 700 / (FAST_STEP_MS + 2) - 2, "{steps} steps in the 700 ms it ran");
        assert!(gap >= MIN_GAP_MS);
        // A due time already in the past when the loop starts (the step began 1 s ago, the slot only now has a
        // chip): one tick steps it, then the usual pace.
        let (ticks, steps, _) = run_loop(2, |_| true, |s| s.restep(0));
        assert!(steps >= 1_000 / (FAST_STEP_MS + 2) - 1 && ticks <= 2 * steps + 2, "{ticks} ticks, {steps} steps");
        // The scan stops: nothing due, the 10 ms tick.
        let (ticks, steps, _) = run_loop(2, |_| true, |s| s.stop());
        assert_eq!(steps, 0);
        assert!(ticks <= 1_000 / 12 + 1, "{ticks}");
        // A tick slower than a fast step (20 ms): the next one still waits MIN_GAP_MS.
        let (_, steps, gap) = run_loop(20, |_| true, |_| {});
        assert!(steps >= 1_000 / 23 - 1 && gap >= MIN_GAP_MS, "{steps} steps, gap {gap}");
    }

    /// SCAN-21 as built (`SCAN_WAKE_OFF` in the Radio task: the step-end wake hung the radio, decision 165), re-
    /// measured Oct 15, 2026 with the 70 ms step (decision 166): the 10 ms tick alone, counted from each tick's end,
    /// the scan's time its start. A step leaves on the first tick at least FAST_STEP_MS after the tick that tuned
    /// it: with a tick costing under 5 ms that is the second tick, 20 ms plus two ticks' cost (2 ms: 24 ms, 41 a
    /// second); 5 ms or more, the first (10 + cost). A false alarm (over the floor, no carrier) holds its step for
    /// the 70 ms squelch check. Watch off, so the scan has its chip throughout: with a watched slot on the other
    /// band the hop takes the chip away (150 ms of A's, 70 ms of B's) and the rate falls to 24-30 a second, which
    /// is what the radio measured (27.2, 27.5).
    #[test]
    fn fast_pass_on_the_ten_ms_tick() {
        let skipped = [];
        let r = Range { lo: mhz(430), hi: mhz(450), step: 1_250, skipped: &skipped };
        let rate = |cost: u64, every: u32| {
            let mut s = Scan { pace: Pace::Range, resume: Resume::Drop, ..Scan::new() };
            s.start(0, 0);
            let (mut started, mut ticked, mut steps) = (0u64, 0u64, 0u32);
            while ticked < 10_000 {
                let t = tick_wake(started, ticked, 10, None).max(ticked + 1);
                started = t;
                let over = s.check() == Check::Rssi && every > 0 && steps % every == every - 1;
                steps += s.tick(&r, t as u32, over).tune.is_some() as u32;
                ticked = t + cost;
            }
            steps / 10
        };
        for (cost, want) in [(1, 45), (2, 41), (3, 38), (4, 35), (5, 66)] {
            assert_eq!(rate(cost, 0), want, "a quiet band, a tick of {cost} ms");
        }
        // One false alarm in 20 steps: each costs a 70 ms step, still over 30 a second at 2 ms a tick.
        let fa = rate(2, 20);
        assert!((30..41).contains(&fa), "{fa} steps a second with a false alarm in 20");
    }

    #[test]
    fn fast_pass_confirms_with_the_squelch() {
        let skipped = [];
        let r = Range { lo: mhz(146), hi: mhz(147), step: 1_250, skipped: &skipped };
        let mut s = Scan { pace: Pace::Range, resume: Resume::Drop, ..Scan::new() };
        s.start(0, 0);
        // An empty band: one step per FAST_STEP_MS (about 4x the 70 ms dwell).
        let mut t = 0;
        let mut steps = 0;
        while t < 1_000 {
            assert_eq!(s.check(), Check::Rssi);
            steps += s.tick(&r, t, false).tune.is_some() as u32;
            t += 5;
        }
        assert!(steps >= 1_000 / FAST_STEP_MS - 2, "{steps} steps a second");
        // Noise over the floor at 30 but no carrier: held for the squelch check, then on.
        let p = s.pos();
        s.tick(&r, t, true);
        assert_eq!((s.check(), s.pos()), (Check::Squelch, p));
        let t2 = walk(&mut s, &r, t + 5, t + STEP_MS + 10, |_| false);
        assert!(s.pos() != p && !s.on_hit() && s.hits == 0, "a false alarm costs one full step");
        // A real carrier: the RSSI, then the squelch, then a hit.
        let target = (s.pos() + 3) % r.len();
        walk(&mut s, &r, t2, t2 + 400, |q| q == target);
        assert!(s.on_hit() && s.pos() == target && s.hits == 1);
        assert_eq!(s.check(), Check::Squelch);
    }

    /// Ten channels, each with a 600 kHz shift but 4 (simplex).
    struct Shifted;
    impl List for Shifted {
        fn len(&self) -> u16 {
            10
        }
        fn at(&self, i: u16) -> Option<Freq10> {
            Chans.at(i)
        }
        fn priority(&self, k: u8) -> Option<u16> {
            Chans.priority(k)
        }
        fn tx_at(&self, i: u16) -> Option<Freq10> {
            Chans.at(i).map(|f| if i == 4 { f } else { f + 60_000 })
        }
    }

    #[test]
    fn with_tx_adds_the_inputs() {
        let l = WithTx(Shifted);
        assert_eq!(l.len(), 20);
        assert_eq!(l.at(4), Shifted.at(2));
        assert_eq!(l.at(5), Shifted.at(2).map(|f| f + 60_000), "channel 2's input");
        assert_eq!(l.at(9), None, "4 is simplex: nothing more to hear");
        assert_eq!((l.at(6), l.at(7)), (None, None), "3 is flagged Skip: neither side");
        assert_eq!(l.priority(0), Some(14));
        // A scan stops on an input.
        let mut s = Scan::new();
        s.start(0, 0);
        walk(&mut s, &l, 0, 600, |p| p == 5);
        assert!(s.on_hit() && s.pos() == 5);
    }

    #[test]
    fn priority_look() {
        let mut s = Scan { prio_ms: 1_000, resume: Resume::Drop, ..Scan::new() };
        s.start(0, 0);
        // On a hit at 1; at the interval it looks at 7, finds nothing, comes back.
        let t = walk(&mut s, &Chans, 0, 100, |p| p == 1);
        assert_eq!(s.pos(), 1);
        let mut tuned = std::vec::Vec::new();
        let mut t = t;
        while t < 1_200 {
            if let Some(f) = s.tick(&Chans, t, s.pos() == 1 && s.look.is_none()).tune {
                tuned.push(f);
            }
            t += 10;
        }
        assert_eq!(tuned, [mhz(146) + 7 * 1_250, mhz(146) + 1_250]);
        assert!(s.on_hit() && s.pos() == 1);
        // Next interval: 7 is open, it becomes the hit.
        while s.look.is_none() {
            s.tick(&Chans, t, true);
            t += 10;
        }
        s.tick(&Chans, t, true);
        assert_eq!((s.pos(), s.hits), (7, 2));
    }

    #[test]
    fn band_ranges() {
        let r = band_range(mhz(146) + 52_000);
        assert_eq!((r.lo, r.step), (mhz(137), 500));
        assert_eq!(r.at(range_pos(&r, mhz(146) + 52_000)), Some(mhz(146) + 52_000));
        let r = band_range(mhz(121) + 50_000);
        assert_eq!((r.lo, r.step), (mhz(108), 2_500));
        let r = band_range(mhz(300) + 10_000);
        assert_eq!((r.lo, r.hi), (mhz(299) + 10_000, mhz(301) + 10_000 - 1_250), "no band: a window around it");
        assert_eq!(range_pos(&r, mhz(400)), r.len() - 1, "clamped to the range");
    }

    /// SCAN-25: a slot's list as the Radio task holds it: a length and the priority positions (empty places
    /// skipped; one past [`POS_MAX`] is none); a position is one to ask about when it is the list's or a priority's.
    #[test]
    fn chan_span_positions_and_priorities() {
        let mut a = ChanSpan::default();
        assert!(a.is_empty() && a == ChanSpan::new());
        a.len = 5;
        a.set_prio(1, 7);
        a.set_prio(0, NO_WANT);
        a.set_prio(2, POS_MAX + 1);
        a.set_prio(PRIO_MAX as u8, 3);
        assert_eq!((a.prio(0), a.prio(1), a.len()), (Some(7), None, 5), "empty places are skipped");
        assert!(a.valid(0) && a.valid(4) && !a.valid(5) && a.valid(7) && !a.valid(NO_WANT));
    }

    /// Fills a slot's cache with answers to its wants until none is left: position p answers `f(p)`.
    fn answer_all(cs: &mut ChanScans, scans: &mut [Scan; 3], f: &dyn Fn(u16) -> Freq10, t: u32, tuned: &mut std::vec::Vec<(usize, Freq10)>) {
        while let Some((slot, p)) = cs.want(scans) {
            if let Some(x) = cs.cmd(&crate::msg::RadioCmd::ScanEntry { slot, pos: p, rx: f(p) }, scans, t) {
                tuned.push(x);
            }
        }
    }

    /// SCAN-25: the Radio task's channel scan asks what is at each position as it needs it (one answer per tick
    /// here, as the UI answers); every stop is listened on for its full step once tuned, in order, wrapping; a
    /// position the UI says is no stop (rx 0: a Skip-flagged or HF channel) is passed.
    #[test]
    fn chan_scan_fetches_ahead() {
        let span = ChanSpan { len: 6, ..ChanSpan::new() };
        let mut cache = FreqCache::new();
        let f = |p: u16| if p == 2 { 0 } else { mhz(146) + p as u32 * 500 };
        let mut s = Scan::new();
        s.start(0, 0);
        let mut tuned = std::vec::Vec::new();
        let mut pending = false;
        let mut asked = 0;
        let mut t = 0;
        while t < 3_000 {
            // the UI's answer to last tick's want
            if let Some(p) = want(&s, 0, &span, &cache, false) {
                cache.put_rx(0, p, f(p), &keep(&s, 0, &span, false));
                asked += 1;
                if pending && p == s.pos() {
                    pending = false;
                    s.restep(t);
                    tuned.push((t, p));
                }
            }
            if !pending {
                let o = s.tick(&ChanList { slot: 0, span: &span, cache: &cache }, t, false);
                match o.tune {
                    Some(PENDING) => pending = true,
                    Some(fr) => tuned.push((t, ((fr - mhz(146)) / 500) as u16)),
                    None => {}
                }
            }
            t += 10;
        }
        let order: std::vec::Vec<u16> = tuned.iter().map(|x| x.1).take(6).collect();
        assert_eq!(order, [1, 3, 4, 5, 0, 1], "in list order, wrapping, position 2 passed");
        for w in tuned.windows(2) {
            assert!(w[1].0 - w[0].0 >= STEP_MS, "each stop listened a full step: {:?}", w);
        }
        assert!(asked >= 6, "fetched as needed");
    }

    /// The cache keeps what is being listened on and the priority channels when it fills; it is by slot.
    #[test]
    fn cache_keeps_what_is_in_use() {
        let mut c = FreqCache::new();
        for p in 0..CACHE as u16 {
            c.put_rx(1, p, 1_000 + p as u32, &[]);
        }
        c.put_tx(1, 2, 77);
        for p in 100..100 + CACHE as u16 {
            c.put_rx(1, p, 2_000, &[(1, 2), (1, 5)]);
        }
        assert_eq!(c.get(1, 2).map(|e| (e.rx, e.tx)), Some((1_002, 77)));
        assert_eq!(c.get(1, 5).map(|e| (e.rx, e.tx)), Some((1_005, 0)));
        assert_eq!(c.get(1, 0), None);
        assert_eq!(c.get(0, 2), None, "another slot's position 2 is another channel");
        c.clear_slot(1);
        assert_eq!(c.get(1, 2), None);
        assert_eq!(Resume::from_code(11), Resume::Drop);
        assert_eq!(Resume::from_code(Resume::code_over(0, 3)), Resume::Time(3));
        assert_eq!(Resume::from_code(Resume::code_over(12, 3)), Resume::Never);
    }

    /// The Radio task's side end to end, as the UI and the firmware drive it: the list's length, priorities, start,
    /// then answering wants; a tune comes as soon as the awaited frequency arrives.
    #[test]
    fn chan_scans_driven_by_commands() {
        use crate::msg::RadioCmd as C;
        let mut cs = ChanScans::new();
        let mut scans = [Scan::new(); 3];
        cs.cmd(&C::ScanSet { slot: 1, len: 3 }, &mut scans, 0);
        cs.cmd(&C::ScanResume { slot: 1, code: 11 }, &mut scans, 0);
        cs.cmd(&C::ScanChans { slot: 1, from: 0, prio_s: 0 }, &mut scans, 0);
        assert!(cs.is_on(1) && scans[1].running() && scans[1].resume == Resume::Drop);
        let f = |p: u16| mhz(446) + p as u32 * 1_250;
        let mut tuned = std::vec::Vec::new();
        let mut t = 0;
        while t < 1_000 {
            if let Some((slot, p)) = cs.want(&scans) {
                if let Some(x) = cs.cmd(&C::ScanEntry { slot, pos: p, rx: f(p) }, &mut scans, t) {
                    tuned.push(x);
                }
            }
            if let Some(fr) = cs.tick_toned(1, &mut scans[1], t, false, Tone::Off).tune {
                tuned.push((1, fr));
            }
            t += 10;
        }
        assert_eq!(&tuned[..3], &[(1, f(0)), (1, f(1)), (1, f(2))], "the first memory is configured too");
        assert!(tuned.iter().all(|&(_, fr)| fr != PENDING));
        assert_eq!(cs.chan(1, &scans[1]), scans[1].pos());
    }

    /// Nothing to stop on.
    struct Empty;
    impl List for Empty {
        fn len(&self) -> u16 {
            0
        }
        fn at(&self, _i: u16) -> Option<Freq10> {
            None
        }
    }

    /// A list's defaults: no priority, no transmit side; a scan with no stop ends at its first step's end.
    #[test]
    fn empty_list_ends_the_scan() {
        assert!(Empty.is_empty());
        assert_eq!((Empty.at(0), Empty.priority(0), Empty.tx_at(0)), (None, None, None));
        let r = Range { lo: mhz(146), hi: mhz(146), step: 1_250, skipped: &[] };
        assert!(!r.is_empty());
        assert_eq!((r.len(), r.priority(0), r.tx_at(0)), (1, None, None));
        let mut s = Scan::default();
        assert!(!s.running() && s.up() && s.resume == Resume::Time(5) && s.due().is_none());
        s.start(0, 0);
        assert_eq!(s.tick(&Empty, STEP_MS - 10, false), Out::default());
        assert_eq!(s.tick(&Empty, STEP_MS, false), Out { tune: None, hit: None, ended: true });
        assert!(!s.running());
    }

    /// SCAN-5: the settings' resume codes; anything out of range is the 5 s default.
    #[test]
    fn resume_codes() {
        for c in 1..=10 {
            assert_eq!(Resume::from_code(c), Resume::Time(c));
        }
        assert_eq!(Resume::from_code(12), Resume::Never);
        for c in [0, 13, 255] {
            assert_eq!(Resume::from_code(c), Resume::Time(5), "{c}");
        }
    }

    /// SCAN-20.3: eight nuisance skips are held; a ninth \* still leaves the hit and counts, but the scan stops on
    /// it again next time round.
    #[test]
    fn nuisance_skips_held_up_to_eight() {
        let r = Range { lo: mhz(146), hi: mhz(146) + 11 * 1_250, step: 1_250, skipped: &[] };
        let mut s = Scan { resume: Resume::Drop, ..Scan::new() };
        s.start(0, 0);
        let mut t = 0;
        let mut hits = std::vec::Vec::new();
        for _ in 0..12 {
            t = walk(&mut s, &r, t, t + 50, |_| true);
            assert!(s.on_hit());
            hits.push(s.pos());
            s.skip_once(&r, t);
        }
        assert_eq!(hits, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
        assert_eq!(s.skips, 12);
        assert_eq!(s.pos(), 8, "0-7 held as skipped; 8 (the ninth) stopped on again");
        // A skip off the only stop left: the scan ends.
        let mut s = Scan { resume: Resume::Drop, ..Scan::new() };
        let one = Range { lo: mhz(146), hi: mhz(146), step: 1_250, skipped: &[] };
        s.start(0, 0);
        let t = walk(&mut s, &one, 0, 50, |_| true);
        assert!(s.on_hit());
        assert!(s.skip_once(&one, t).ended && !s.running());
        // Not on a hit: * and â–²â–¼ change nothing but the direction.
        s.start(0, 0);
        assert_eq!(s.skip_once(&r, 0), Out::default());
        assert_eq!(s.dir(false, &r, 0), Out::default());
        assert!(!s.up() && s.skips == 0 && s.pos() == 0);
    }

    /// Chans with a second priority channel (2).
    struct TwoPrio;
    impl List for TwoPrio {
        fn len(&self) -> u16 {
            10
        }
        fn at(&self, i: u16) -> Option<Freq10> {
            Chans.at(i)
        }
        fn priority(&self, k: u8) -> Option<u16> {
            [7, 2].get(k as usize).copied()
        }
    }

    /// SCAN-12: from a step, the look goes through each priority channel a dwell each, then back to the step,
    /// which listens a full step again; a priority channel that is the stop itself isn't looked at.
    #[test]
    fn priority_look_from_a_step() {
        let mut s = Scan { prio_ms: 1_000, resume: Resume::Drop, ..Scan::new() };
        s.start(4, 0); // at 1 s this is not itself one of the priority channels
        walk(&mut s, &TwoPrio, 0, 1_000, |_| false);
        let p = s.pos();
        assert!(p != 7 && p != 2);
        let mut tuned = std::vec::Vec::new();
        let mut t = 1_000;
        while tuned.len() < 3 {
            if let Some(f) = s.tick(&TwoPrio, t, false).tune {
                tuned.push((t, f));
            }
            t += 1; // exercise exact dwell boundaries, including values not divisible by 10
        }
        let f = |i: u32| mhz(146) + i * 1_250;
        assert_eq!(tuned, [(1_000, f(7)), (1_000 + PRIO_DWELL_MS, f(2)), (1_000 + 2 * PRIO_DWELL_MS, f(p as u32))]);
        assert!(s.listening() && s.pos() == p && s.hits == 0);
        // Back on the step for a full STEP_MS from its return.
        let returned = tuned.last().unwrap().0;
        assert_eq!(s.tick(&TwoPrio, returned + STEP_MS - 1, false).tune, None);
        assert!(s.tick(&TwoPrio, returned + STEP_MS, false).tune.is_some());

        // On a hit at the priority channel itself: no look at the interval.
        let mut s = Scan { prio_ms: 1_000, resume: Resume::Drop, ..Scan::new() };
        s.start(7, 0);
        let t = walk(&mut s, &Chans, 0, 100, |p| p == 7);
        assert!(s.on_hit() && s.pos() == 7);
        let mut t = t;
        while t < 2_100 {
            assert_eq!(s.tick(&Chans, t, true).tune, None, "at {t}");
            t += 10;
        }
        assert!(!s.listening());
    }

    /// SCAN-9, SCAN-11, SCAN-12: a priority channel with its Skip flag, or skipped with \* this scan, is never looked
    /// at: the look tuned nothing there, heard the squelch still open on the step's frequency and stopped on the
    /// skipped channel as a hit. The next priority channel is still looked at.
    #[test]
    fn priority_look_passes_skipped_channels() {
        /// Ten channels, 3 with its Skip flag; priority 3 then 7.
        struct SkipPrio;
        impl List for SkipPrio {
            fn len(&self) -> u16 {
                10
            }
            fn at(&self, i: u16) -> Option<Freq10> {
                Chans.at(i)
            }
            fn priority(&self, k: u8) -> Option<u16> {
                [3, 7].get(k as usize).copied()
            }
        }
        let mut s = Scan { prio_ms: 1_000, resume: Resume::Drop, ..Scan::new() };
        s.start(1, 0);
        // A carrier on 1 throughout: a hit there, then the looks with the squelch still open.
        let mut tuned = std::vec::Vec::new();
        let mut t = 0;
        while t < 1_500 {
            let o = s.tick(&SkipPrio, t, true);
            assert_ne!(o.hit, Some(3), "a hit on the skipped channel at {t}");
            tuned.extend(o.tune);
            t += 10;
        }
        assert!(tuned.contains(&(mhz(146) + 7 * 1_250)), "7 is still looked at: {tuned:?}");
        assert!(!tuned.contains(&(mhz(146) + 3 * 1_250)));
        // \* on a hit at the priority channel 7: no look stops there again this scan.
        let mut s = Scan { prio_ms: 1_000, resume: Resume::Drop, ..Scan::new() };
        s.start(7, 0);
        let mut t = walk(&mut s, &SkipPrio, 0, 100, |p| p == 7);
        assert!(s.on_hit() && s.pos() == 7);
        s.skip_once(&SkipPrio, t);
        let end = t + 5_000;
        while t < end {
            assert_ne!(s.tick(&SkipPrio, t, true).hit, Some(7), "a priority look stopped on 7 again at {t}");
            t += 10;
        }
    }

    /// SCAN-17: \# on the last stop left (here the only channel) ends the scan: it skips it for good, so the scan
    /// never steps back onto it (it went back, the list not yet stored, and then stopped on it again as a hit).
    #[test]
    fn skip_for_good_on_the_last_stop_ends() {
        let r = Range { lo: mhz(146), hi: mhz(146), step: 1_250, skipped: &[] };
        let mut s = Scan { resume: Resume::Drop, ..Scan::new() };
        s.start(0, 0);
        let t = walk(&mut s, &r, 0, 100, |_| true);
        assert!(s.on_hit());
        let (p, o) = s.skip_lasting(&r, t);
        assert_eq!((p, o.tune, o.ended), (Some(0), None, true));
        assert!(!s.running());
    }

    /// The list's edges: a length past [`POS_MAX`] is held to it; a list of none ends the scan at its first step.
    #[test]
    fn chan_span_edges() {
        use crate::msg::RadioCmd as C;
        let mut cs = ChanScans::new();
        let mut scans = [Scan::new(); 3];
        cs.cmd(&C::ScanSet { slot: 0, len: u16::MAX }, &mut scans, 0);
        assert_eq!(cs.spans[0].len(), POS_MAX);
        cs.cmd(&C::ScanSet { slot: 0, len: 0 }, &mut scans, 0);
        cs.cmd(&C::ScanChans { slot: 0, from: 0, prio_s: 0 }, &mut scans, 0);
        assert_eq!(cs.want(&scans), None, "nothing to ask");
        assert!(cs.tick_toned(0, &mut scans[0], STEP_MS, false, Tone::Off).ended);
    }

    /// A position already cached is updated in place (its transmit side forgotten until it comes again); a cache
    /// full of kept positions takes no new one.
    #[test]
    fn cache_updates_and_full_of_kept() {
        let mut c = FreqCache::new();
        c.put_rx(0, 4, 100, &[]);
        c.put_tx(0, 4, 7);
        c.put_rx(0, 4, 200, &[]);
        assert_eq!(c.get(0, 4).map(|e| (e.rx, e.tx)), Some((200, 0)));
        c.put_tx(0, 9, 5);
        assert_eq!(c.get(0, 9), None, "a transmit side for a position not cached is dropped");
        let keep: std::vec::Vec<(u8, u16)> = (0..CACHE as u16).map(|p| (2, p)).collect();
        let mut c = FreqCache::new();
        for &(sl, p) in &keep {
            c.put_rx(sl, p, 1_000 + p as u32, &keep);
        }
        c.put_rx(2, 50, 2, &keep);
        assert_eq!(c.get(2, 50), None);
        assert!(keep.iter().all(|&(sl, p)| c.get(sl, p).map(|e| e.rx) == Some(1_000 + p as u32)));
        c.clear();
        assert_eq!(c, FreqCache::new());
    }

    /// What a channel scan asks for: nothing when stopped; the stop it is on, then a priority channel (here one
    /// outside the list, after it), then the next stops; nothing when all it would look at is cached.
    #[test]
    fn want_order_and_none() {
        let mut span = ChanSpan { len: 3, ..ChanSpan::new() };
        span.set_prio(0, 3);
        let mut cache = FreqCache::new();
        let mut s = Scan::new();
        assert_eq!(want(&s, 0, &span, &cache, false), None, "not running");
        s.start(1, 0);
        assert_eq!(want(&s, 0, &span, &cache, false), Some(1));
        cache.put_rx(0, 1, 1, &[]);
        assert_eq!(want(&s, 0, &span, &cache, false), Some(3), "the priority channel before the next stop");
        cache.put_rx(0, 3, 1, &[]);
        assert_eq!(want(&s, 0, &span, &cache, false), Some(2));
        cache.put_rx(0, 2, 1, &[]);
        assert_eq!(want(&s, 0, &span, &cache, false), Some(0));
        cache.put_rx(0, 0, 1, &[]);
        assert_eq!(want(&s, 0, &span, &cache, false), None, "round to where it is");
        assert_eq!(keep(&s, 0, &span, false), [(0, 1), (0, 3), (0xFF, NO_WANT), (0xFF, NO_WANT), (0xFF, NO_WANT)]);
        // Walking WithTx: engine position 2 is list position 1.
        s.start(2, 0);
        assert_eq!((chan_at(&s, true), keep(&s, 0, &span, true)[0]), (1, (0, 1)));
        // A single stop: nothing ahead of it.
        let one = ChanSpan { len: 1, ..ChanSpan::new() };
        s.start(0, 0);
        assert_eq!(want(&s, 0, &one, &cache, false), None);
        // More stops than AHEAD, all those ahead cached: no further look.
        let many = ChanSpan { len: 11, ..ChanSpan::new() };
        let mut cache = FreqCache::new();
        for p in 0..10u16 {
            cache.put_rx(0, p, 1, &[]);
        }
        s.start(0, 0);
        assert_eq!(want(&s, 0, &many, &cache, false), None, "only AHEAD stops ahead are fetched");
    }

    /// SCAN-22 through the Radio task's walk: a shifted channel's input right after it, a priority as its
    /// doubled position, and the transmit side arriving by its own command.
    #[test]
    fn chan_scans_walk_the_inputs() {
        use crate::msg::RadioCmd as C;
        let mut cs = ChanScans::default();
        let mut scans = [Scan::new(); 3];
        cs.cmd(&C::ScanTx(true), &mut scans, 0);
        cs.cmd(&C::ScanSet { slot: 0, len: 2 }, &mut scans, 0);
        cs.cmd(&C::ScanPrio { slot: 0, k: 0, pos: 1 }, &mut scans, 0);
        cs.cmd(&C::ScanChans { slot: 0, from: 0, prio_s: 0 }, &mut scans, 0);
        assert!(cs.tx && cs.is_on(0) && !cs.is_on(1));
        assert_eq!((scans[0].pos(), cs.chan(0, &scans[0])), (0, 0));
        let f = |p: u16| mhz(446) + p as u32 * 1_250;
        assert_eq!(cs.want(&scans), Some((0, 0)));
        assert_eq!(cs.cmd(&C::ScanEntry { slot: 0, pos: 0, rx: f(0) }, &mut scans, 0), Some((0, f(0))), "the first memory was awaited");
        assert_eq!(cs.want(&scans), Some((0, 1)));
        cs.cmd(&C::ScanEntry { slot: 0, pos: 1, rx: f(1) }, &mut scans, 0);
        cs.cmd(&C::ScanEntryTx { slot: 0, pos: 1, tx: f(1) + 60_000 }, &mut scans, 0);
        assert_eq!(cs.want(&scans), None);
        assert_eq!(cs.walk(0).len(), 4);
        assert_eq!(cs.walk(0).priority(0), Some(2));
        let mut tuned = std::vec::Vec::new();
        let mut t = 0;
        while tuned.len() < 3 {
            if let Some(fr) = cs.tick_toned(0, &mut scans[0], t, false, Tone::Off).tune {
                tuned.push(fr);
            }
            t += 10;
        }
        assert_eq!(tuned, [f(1), f(1) + 60_000, f(0)], "0 is simplex: no input of its own");
        cs.tx = false;
        assert_eq!(cs.walk(0).priority(0), Some(1));
        assert_eq!(cs.cmd(&C::Tune(f(0)), &mut scans, t), None, "not a scan command");
        cs.off(0);
        assert!(!cs.is_on(0));
        assert_eq!(cs.want(&scans), None);
    }

    /// A step onto a position whose frequency hasn't arrived waits (not ticked) and tunes when it comes; * and â–²â–¼
    /// onto one wait the same way (SCAN-11, SCAN-16); an answer that it is no stop moves on at once (SCAN-25).
    #[test]
    fn chan_scan_waits_for_a_pending_stop() {
        use crate::msg::RadioCmd as C;
        let mut cs = ChanScans::new();
        let mut scans = [Scan::new(); 3];
        cs.cmd(&C::ScanSet { slot: 2, len: 4 }, &mut scans, 0);
        cs.cmd(&C::ScanResume { slot: 2, code: 11 }, &mut scans, 0);
        cs.cmd(&C::ScanChans { slot: 2, from: 0, prio_s: 0 }, &mut scans, 0);
        let f = |p: u16| mhz(446) + p as u32 * 1_250;
        assert_eq!(cs.cmd(&C::ScanEntry { slot: 2, pos: 0, rx: f(0) }, &mut scans, 0), Some((2, f(0))));
        assert_eq!(cs.tick(2, &mut scans[2], 0, false), Out::default());
        assert_eq!(cs.tick(2, &mut scans[2], STEP_MS, false), Out::default(), "PENDING never reaches the chip");
        assert_eq!(scans[2].pos(), 1);
        assert_eq!(cs.tick_toned(2, &mut scans[2], STEP_MS + 50, true, Tone::Off), Out::default(), "not ticked while waiting");
        assert!(!scans[2].on_hit());
        assert_eq!(cs.cmd(&C::ScanEntry { slot: 2, pos: 1, rx: f(1) }, &mut scans, 90), Some((2, f(1))));
        let mut t = 100;
        while !scans[2].on_hit() {
            cs.tick_toned(2, &mut scans[2], t, true, Tone::Off);
            t += 10;
        }
        assert!(t - 90 >= STEP_MS / 2, "a full listen from when it was tuned");
        assert_eq!(cs.skip_once(2, &mut scans[2], t), Out::default());
        assert_eq!((scans[2].pos(), scans[2].skips), (2, 1));
        // position 2 is no stop (a Skip-flagged channel): on to 3 at once, which waits in turn
        assert_eq!(cs.cmd(&C::ScanEntry { slot: 2, pos: 2, rx: 0 }, &mut scans, t), None);
        assert_eq!(scans[2].pos(), 3);
        assert_eq!(cs.cmd(&C::ScanEntry { slot: 2, pos: 3, rx: f(3) }, &mut scans, t), Some((2, f(3))));
        while !scans[2].on_hit() {
            t += 10;
            cs.tick_toned(2, &mut scans[2], t, true, Tone::Off);
        }
        cs.cache.clear_slot(2); // changing the list also makes a direction change wait for fresh settings
        cs.cache.put_rx(2, 2, 0, &[]); // the skip remains known, the old initial memory does not
        assert_eq!(cs.dir(2, &mut scans[2], false, t), Out::default());
        assert_eq!(scans[2].pos(), 0, "down past 2 (no stop) and 1 (skipped for this scan)");
        assert_eq!(cs.cmd(&C::ScanEntry { slot: 2, pos: 0, rx: f(0) }, &mut scans, t), Some((2, f(0))));
        let mut tuned = std::vec::Vec::new();
        answer_all(&mut cs, &mut scans, &|_| f(0), t, &mut tuned);
    }
}
