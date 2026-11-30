//! Software squelch (SQL-18, decision 269): the Radio task decides open and closed itself, every tick, from the
//! chip's RSSI (REG_67) and noise (REG_65), with the same thresholds stock programs into the chip (SQL-15, SQL-16:
//! REG_78's RSSI open and close, REG_4F's noise open and ceiling). The chip's own squelch waits out its open delay
//! (SQL-17) and holds through the noise burst after a carrier drops; here a carrier opens within one or two readings
//! and the squelch shuts when consecutive noise readings reach the ceiling. AM openings and reopenings also
//! pass the continuous-reading qualification in [`ScanConfirm`] before audio is admitted.
//!
//! 0 9 5 (SQL-18.3) chooses: the chip's decision, stock's way, is the default since SQL-18.7 (users found stock's
//! squelch worked where this one didn't; a comparison with stock of Nov 21, 2026), with [`ChipSq`], stock's own
//! debounce over it. The UI task passes the setting on here each frame.
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

static CHIP: AtomicBool = AtomicBool::new(true);

/// The chip decides (0 9 5 Chip), not this module.
pub fn chip_decides() -> bool {
    CHIP.load(Relaxed)
}

pub fn set_chip_decides(on: bool) {
    CHIP.store(on, Relaxed);
}

/// Sampling an awake AM software detector stays at 10 ms when a hit is inspected or a menu opens.
/// Changing to the lone-slot 50 ms poll would sample away short noise runs and change its audible gate.
/// This is only the poll period: Battery Save's awake/asleep policy is independent.
pub const fn poll_ms(engine_busy: bool, software_am: bool) -> u64 {
    if engine_busy || software_am { 10 } else { 50 }
}

#[cfg(test)]
mod polling_tests {
    use super::*;

    fn edges(period: u64) -> std::vec::Vec<(u64, bool)> {
        let l = Limits::from_regs((0x5955, 0x2827));
        let mut sq = SoftSq::DEFAULT;
        assert!(sq.step(&l, 128, 10, true, 0));
        let mut was = true;
        let mut edges = std::vec::Vec::new();
        for now in (0..=500).step_by(period as usize) {
            let noise = if (35..=55).contains(&(now % 100)) { 47 } else { 10 };
            let open = sq.step(&l, 128, noise, false, period as u16);
            if open != was { edges.push((now, open)); was = open; }
        }
        edges
    }

    #[test]
    fn inspecting_an_am_hit_does_not_turn_intermittent_noise_into_continuous_audio() {
        let scan = edges(poll_ms(true, true));
        let inspect = edges(poll_ms(false, true));
        assert!(scan.iter().any(|e| !e.1));
        assert_eq!(inspect, scan);
        assert!(edges(50).is_empty(), "the old slow poll misses consecutive noise readings");
        assert_eq!(poll_ms(false, false), 50, "ordinary FM keeps its existing period");
    }
}

/// AM audio opens only after continuous fresh passing readings. The same admission applies to
/// reopenings during a scan's resume wait; a detector's close hold is not a new passing reading.
#[derive(Clone, Copy, Debug, Default)]
pub struct ScanConfirm {
    started: u32,
    positive: u32,
    first: u32,
    last: u32,
    // 0 inactive, 1 quiet, 2 settling, 3..5 confirmation readings, 6 accepted.
    state: u8,
    admitted: bool,
    seeking: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanVote { Reject, Pending, Accept }

impl ScanConfirm {
    pub const NEW: Self = Self { started: 0, positive: 0, first: 0, last: 0, state: 0, admitted: false, seeking: false };
    pub const CONFIRM_MS: u32 = 20;
    pub const MAX_GAP_MS: u32 = 25;
    pub const MAX_EXTRA_MS: u32 = 50;

    pub fn reset(&mut self) { *self = Self::NEW; }

    fn reset_window(&mut self) {
        self.state = 0;
    }

    /// Keep ordinary close hysteresis once admitted, but requalify every subsequent opening.
    pub fn admit(&mut self, now: u32, settle_ms: u32, seeking: bool, fresh: bool, decided: bool) -> ScanVote {
        if self.seeking != seeking {
            self.reset_window();
            self.seeking = seeking;
        }
        let vote = if seeking || !self.admitted {
            self.step(now, settle_ms, fresh)
        } else {
            self.reset_window();
            ScanVote::Accept
        };
        self.admitted = decided && vote == ScanVote::Accept;
        vote
    }

    pub fn pending(&self) -> bool { (2..6).contains(&self.state) }

    /// Only a first scan candidate may extend its listening step, and only for a bounded time.
    /// Reopening candidates must not pause the scan's carrier-drop timer.
    pub fn can_extend(&self, now: u32, dwell_ms: u32) -> bool {
        now.wrapping_sub(self.started) <= dwell_ms.saturating_add(Self::MAX_EXTRA_MS)
    }

    /// A false reading or an observation gap breaks confirmation. Repeated calls at the same time
    /// cannot manufacture independent readings. Settling restarts at each new positive sequence.
    pub fn step(&mut self, now: u32, settle_ms: u32, fresh: bool) -> ScanVote {
        if self.state == 0 {
            self.started = now;
            self.state = 1;
        }
        if !fresh {
            self.state = 1;
            return ScanVote::Reject;
        }
        if self.state == 1 || now.wrapping_sub(self.last) > Self::MAX_GAP_MS {
            (self.positive, self.first, self.last, self.state) = (now, now, now, 2);
        }
        if now.wrapping_sub(self.positive) < settle_ms {
            self.last = now;
            return ScanVote::Pending;
        }
        if self.state == 2 {
            (self.first, self.last, self.state) = (now, now, 3);
            return ScanVote::Pending;
        }
        if now != self.last {
            self.state = (self.state + 1).min(6);
            self.last = now;
        }
        if self.state >= 5 && now.wrapping_sub(self.first) >= Self::CONFIRM_MS {
            self.state = 6;
            ScanVote::Accept
        } else {
            ScanVote::Pending
        }
    }
}

#[cfg(test)]
mod scan_confirmation_tests {
    use super::{Limits, ScanConfirm, ScanVote, SoftSq};
    use crate::scan::{List, Pace, Scan};

    const LIMITS: Limits = Limits { rssi_open: 89, rssi_close: 85, noise_open: 39, ceiling: 40 };
    struct Channels;
    impl List for Channels {
        fn len(&self) -> u16 { 2 }
        fn at(&self, i: u16) -> Option<crate::freq::Freq10> {
            (i < 2).then_some(crate::freq::mhz(120) + i as u32 * 100_000)
        }
    }

    fn scan() -> Scan {
        let mut s = Scan::new();
        s.pace = Pace::Am;
        s.set_am_dwell(50);
        s.start(0, 0);
        s
    }

    #[test]
    fn settling_then_three_fresh_readings_over_twenty_ms() {
        let mut c = ScanConfirm::NEW;
        for t in [0, 10, 20, 30, 40] { assert_eq!(c.step(t, 25, true), ScanVote::Pending); }
        assert_eq!(c.step(50, 25, true), ScanVote::Accept);
        assert_eq!(c.step(60, 25, false), ScanVote::Reject);
        assert_eq!(c.step(70, 25, true), ScanVote::Pending);
    }

    #[test]
    fn repeated_snapshot_is_not_three_independent_readings() {
        let mut c = ScanConfirm::NEW;
        for t in [0, 10, 20] { c.step(t, 25, true); }
        for _ in 0..5 { assert_eq!(c.step(30, 25, true), ScanVote::Pending); }
        assert_eq!(c.step(50, 25, true), ScanVote::Pending);
        assert_eq!(c.step(60, 25, true), ScanVote::Accept);
    }

    #[test]
    fn receiver_reset_and_missing_observations_break_confirmation() {
        let mut c = ScanConfirm::NEW;
        for t in [0, 10, 20, 30, 40] { c.step(t, 25, true); }
        for t in [80, 90, 100, 110, 120] { assert_eq!(c.step(t, 25, true), ScanVote::Pending); }
        assert_eq!(c.step(130, 25, true), ScanVote::Accept);
        c.reset();
        for t in [140, 150, 160, 170, 180] { assert_eq!(c.step(t, 25, true), ScanVote::Pending); }
        assert_eq!(c.step(190, 25, true), ScanVote::Accept);
    }

    #[test]
    fn sparse_readings_cannot_hold_a_scan_indefinitely() {
        let mut c = ScanConfirm::NEW;
        for t in [0, 30, 60, 90] { assert_eq!(c.step(t, 25, true), ScanVote::Pending); }
        assert_eq!(c.step(120, 25, true), ScanVote::Pending);
        assert!(!c.can_extend(120, 50));
    }

    #[test]
    fn confirmation_handles_wrapping_millisecond_clock() {
        let mut c = ScanConfirm::NEW;
        let start = u32::MAX - 35;
        for dt in [0, 10, 20, 30, 40] {
            assert_eq!(c.step(start.wrapping_add(dt), 25, true), ScanVote::Pending);
        }
        assert_eq!(c.step(start.wrapping_add(50), 25, true), ScanVote::Accept);
    }

    fn burst(samples: &[u32]) {
        let (mut s, mut c, mut sq) = (scan(), ScanConfirm::NEW, SoftSq::DEFAULT);
        let mut rejected_close_hold = false;
        for now in (0..=50).step_by(10) {
            let fresh = samples.contains(&now);
            let decided = sq.step(&LIMITS, 128, if fresh { 20 } else { 60 }, true, if now == 0 { 0 } else { 10 });
            let vote = c.step(now, 25, fresh);
            let audio = decided && vote == ScanVote::Accept;
            assert!(!audio, "transient opened audio at {now}");
            rejected_close_hold |= decided && !fresh && vote == ScanVote::Reject;
            if vote != ScanVote::Pending {
                let out = s.tick(&Channels, now, audio);
                assert_eq!(out.hit, None);
                assert_eq!(out.tune.is_some(), now == 50, "quiet dwell changed at {now}");
            }
        }
        assert!(rejected_close_hold, "exercise a detector still open after its fresh reading failed");
        assert_eq!(s.checks, 1);
    }

    #[test]
    fn one_passing_retune_sample_does_not_open_audio_or_count_as_a_hit() { burst(&[20]); }

    #[test]
    fn retune_noise_that_keeps_software_open_for_forty_ms_is_rejected() {
        burst(&[20, 30, 40]);
    }

    #[test]
    fn sustained_carrier_and_late_arrival_are_confirmed_before_audio() {
        for (arrival, expected) in [(0, 50), (40, 90)] {
            let (mut s, mut c) = (scan(), ScanConfirm::NEW);
            let mut accepted = None;
            for now in (0..=100).step_by(10) {
                let vote = c.step(now, 25, now >= arrival);
                if vote == ScanVote::Pending { continue; }
                let out = s.tick(&Channels, now, vote == ScanVote::Accept);
                assert!(out.tune.is_none(), "late candidate was skipped at {now}");
                if out.hit.is_some() { accepted = Some(now); break; }
            }
            assert_eq!(accepted, Some(expected));
        }
    }

    #[test]
    fn quiet_scan_keeps_twenty_completed_checks_per_second() {
        let (mut s, mut c) = (scan(), ScanConfirm::NEW);
        for now in (0..=1000).step_by(10) {
            let vote = c.step(now, 25, false);
            assert_eq!(vote, ScanVote::Reject);
            let out = s.tick(&Channels, now, false);
            assert_eq!(out.hit, None);
            if out.tune.is_some() { c.reset(); }
        }
        assert_eq!(s.checks, 20);
    }

    #[test]
    fn noise_during_settling_restarts_the_entire_positive_sequence() {
        let mut c = ScanConfirm::NEW;
        c.step(0, 25, true);
        assert_eq!(c.step(10, 25, false), ScanVote::Reject);
        for t in [30, 40, 50, 60, 70] { assert_eq!(c.step(t, 25, true), ScanVote::Pending); }
        assert_eq!(c.step(80, 25, true), ScanVote::Accept);
    }

    #[test]
    fn short_reopenings_do_not_restart_a_hits_drop_wait() {
        let (mut s, mut c, mut sq) = (scan(), ScanConfirm::NEW, SoftSq::DEFAULT);
        s.resume = crate::scan::Resume::Drop;
        let mut left_at = None;
        let mut opened_at = std::vec::Vec::new();
        let mut was_audio = false;
        for now in (0..=2300).step_by(10) {
            let fresh = now < 200 || now >= 300 && (now - 300) % 200 <= 20;
            let seeking = s.listening();
            let decided = sq.step(&LIMITS, 128, if fresh { 20 } else { 60 }, seeking, if now == 0 { 0 } else { 10 });
            let vote = c.admit(now, 25, seeking, fresh, decided);
            let audio = decided && vote == ScanVote::Accept;
            if audio && !was_audio { opened_at.push(now); }
            was_audio = audio;
            if seeking && vote == ScanVote::Pending && c.can_extend(now, 50) { continue; }
            let out = s.tick(&Channels, now, audio);
            if out.tune.is_some() { left_at = Some(now); break; }
        }
        assert_eq!(opened_at, [50], "noise after the call must not reopen audio");
        assert_eq!(left_at, Some(2210), "the original carrier-drop timer must run out");
    }

    #[test]
    fn a_sustained_returning_call_reopens_and_keeps_the_hit() {
        let (mut s, mut c, mut sq) = (scan(), ScanConfirm::NEW, SoftSq::DEFAULT);
        s.resume = crate::scan::Resume::Drop;
        let mut opened_at = std::vec::Vec::new();
        let mut was_audio = false;
        for now in (0..=2300).step_by(10) {
            let fresh = now < 200 || (500..900).contains(&now);
            let seeking = s.listening();
            let decided = sq.step(&LIMITS, 128, if fresh { 20 } else { 60 }, seeking, if now == 0 { 0 } else { 10 });
            let vote = c.admit(now, 25, seeking, fresh, decided);
            let audio = decided && vote == ScanVote::Accept;
            if audio && !was_audio { opened_at.push(now); }
            was_audio = audio;
            if seeking && vote == ScanVote::Pending && c.can_extend(now, 50) { continue; }
            assert!(s.tick(&Channels, now, audio).tune.is_none(), "valid return was lost at {now}");
        }
        assert_eq!(opened_at, [50, 550]);
    }
}

/// SQL-9.4, SQL-13.2: whether home's scope strip holds on its slot's frequency, open, instead of sweeping: a monitor
/// on that slot, or its squelch at level 0 (always open, as on home without the strip; ferrite#140, #44: level 0
/// was heard only while a carrier held the strip, so home stayed silent until a menu stopped it). Not while the slot
/// is muted or off (HOME-15): nothing would be heard.
pub const fn strip_held(monitor: bool, level: u8, silenced: bool) -> bool {
    !silenced && (monitor || level == 0)
}

/// The scope's receive policy, using the same detectors and AM admission as ordinary receive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopeCfg { pub regs: (u16, u16), pub software: bool, pub am: bool, pub level: u8 }

#[derive(Clone, Copy, Debug)]
pub struct ScopeVote { pub detected: bool, pub open: bool, pub fresh: bool }

/// Each return from the sweep starts a fresh observation window. Time spent sweeping never counts as
/// time receiving the centre. A changed policy also starts closed, rather than inheriting another gate.
pub struct ScopeSq {
    soft: SoftSq, chip: ChipSq, confirm: ScanConfirm,
    at: Option<u32>, cfg: Option<ScopeCfg>,
}

impl ScopeSq {
    pub const NEW: Self = Self { soft: SoftSq::DEFAULT, chip: ChipSq::DEFAULT,
        confirm: ScanConfirm::NEW, at: None, cfg: None };
    /// The shortest centre look, even at the scope's fastest point dwell.
    /// This retains the default seven 10 ms dwells and fits ordinary AM's 25 + 20 ms qualification.
    pub const LOOK_MS: u32 = 70;

    pub fn reset(&mut self) { *self = Self::NEW; }

    pub fn pending(&self) -> bool {
        self.confirm.pending() || if self.cfg.is_some_and(|c| c.software) { self.soft.rising() } else { self.chip.rising() }
    }

    pub fn step(&mut self, now: u32, cfg: ScopeCfg, raw: u16, noise: u8, chip_open: bool) -> ScopeVote {
        if self.cfg != Some(cfg) { self.reset(); self.cfg = Some(cfg); }
        let dt = self.at.map_or(0, |at| now.wrapping_sub(at).min(1000) as u16);
        self.at = Some(now);
        let limits = Limits::from_regs(cfg.regs);
        let (detected, fresh) = if cfg.software {
            (self.soft.step(&limits, raw, noise, false, dt), raw >= limits.rssi_open && noise <= limits.noise_open)
        } else {
            (self.chip.step(chip_open, false, dt), chip_open)
        };
        let admitted = if cfg.am && cfg.level != 0 {
            self.confirm.admit(now, 25, false, fresh, detected) == ScanVote::Accept
        } else { self.confirm.reset(); true };
        ScopeVote { detected, fresh, open: cfg.level == 0 || detected && admitted }
    }
}

#[cfg(test)]
mod scope_tests {
    use super::*;
    const CFG: ScopeCfg = ScopeCfg { regs: (0x5955, 0x2827), software: true, am: true, level: 4 };

    #[test]
    fn software_scope_rejects_a_noisy_channel_even_when_chip_stays_open() {
        let mut sq = ScopeSq::NEW;
        for now in (0..1000).step_by(10) {
            let v = sq.step(now, CFG, 128, 60, true);
            assert!(!v.detected && !v.open && !v.fresh);
        }
        for now in (1000..1100).step_by(10) {
            sq.step(now, ScopeCfg { software: false, ..CFG }, 128, 60, true);
        }
        assert!(sq.step(1100, ScopeCfg { software: false, ..CFG }, 128, 60, true).open);
    }

    #[test]
    fn sustained_am_is_admitted_inside_a_scope_look_at_fast_and_normal_dwell() {
        for software in [false, true] {
            for dwell in [2, 10] {
                let mut sq = ScopeSq::NEW;
                let first = (0..=ScopeSq::LOOK_MS).step_by(dwell)
                    .find(|&now| sq.step(now, ScopeCfg { software, ..CFG }, 128, 10, !software).open);
                assert!(first.is_some_and(|at| (45..=50).contains(&at)), "dwell {dwell}: {first:?}");
            }
        }
    }

    #[test]
    fn a_late_candidate_can_finish_qualification_without_an_unbounded_look() {
        let mut sq = ScopeSq::NEW;
        for now in (0..=70).step_by(10) { assert!(!sq.step(now, CFG, 128, if now < 40 { 60 } else { 10 }, true).open); }
        assert!(sq.pending());
        assert!(!sq.step(80, CFG, 128, 10, true).open);
        assert!(sq.step(90, CFG, 128, 10, true).open);
    }

    #[test]
    fn scope_reopenings_need_fresh_readings_and_sweep_time_does_not_count() {
        let mut sq = ScopeSq::NEW;
        for now in (0..=100).step_by(10) { sq.step(now, CFG, 128, 10, true); }
        sq.step(110, CFG, 128, 60, true);
        assert!(!sq.step(120, CFG, 128, 60, true).open);
        assert!(!sq.step(130, CFG, 128, 10, true).open);
        for now in (140..200).step_by(10) { assert!(!sq.step(now, CFG, 128, 60, true).open); }
        sq.reset();
        assert!(!sq.step(10_000, CFG, 128, 10, true).open);
        for _ in 0..10 { assert!(!sq.step(10_000, CFG, 128, 10, true).open); }
    }

    #[test]
    fn detector_changes_start_closed_and_level_zero_remains_open() {
        let mut sq = ScopeSq::NEW;
        for now in (0..100).step_by(10) { sq.step(now, ScopeCfg { software: false, ..CFG }, 128, 60, true); }
        assert!(!sq.step(100, CFG, 128, 60, true).open);
        assert!(sq.step(110, ScopeCfg { level: 0, ..CFG }, 0, 127, false).open);
    }
}

/// SQL-18.7: how long the chip's squelch bit must read open, at least [`MIN_READS`] readings, before receive opens:
/// stock's three polls in a row at its 10 ms loop (V0.27 0x0801D3AA), after the chip's own open delay. In time, so a
/// lone slot's 50 ms poll opens on two readings.
pub const CHIP_OPEN_MS: u16 = 30;
/// SQL-18.7: how long the chip's bit must read closed, at least [`MIN_READS`] readings, before receive ends:
/// stock's ten closed polls in a row (its counter reloaded to 10 by any open poll, V0.27 0x0801D578), on top of
/// the chip's close delay: a weak, fluttering signal rides through.
pub const CHIP_CLOSE_MS: u16 = 100;
/// SQL-18.8: how long a CTCSS or DCS match must stay lost, at least [`MIN_READS`] readings, before an open
/// squelch mutes for the tone: stock holds through a missed detection (a count of 10 at its 10 ms loop, V0.27
/// 0x0801CDA4), so a lone missed reading doesn't drop the audio.
pub const TONE_LOST_MS: u16 = 100;

/// SQL-18.7: stock's debounce over the chip's own squelch decision (REG_0C bit 1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChipSq {
    open: bool,
    n: u8,
    ms: u16,
}

impl ChipSq {
    pub const DEFAULT: ChipSq = ChipSq { open: false, n: 0, ms: 0 };

    pub fn open(&self) -> bool {
        self.open
    }

    /// WATCH-17.5: closed, with the chip's bit reading open and the count running.
    pub fn rising(&self) -> bool {
        !self.open && self.n > 0
    }

    /// The next decision from the chip's bit, `dt_ms` after the reading before. `fast` (a scan step, a priority
    /// look): open on the first reading the chip calls open.
    pub fn step(&mut self, chip_open: bool, fast: bool, dt_ms: u16) -> bool {
        if chip_open != self.open {
            self.n = self.n.saturating_add(1);
            self.ms = self.ms.saturating_add(dt_ms);
        } else {
            (self.n, self.ms) = (0, 0);
        }
        let flip = if self.open {
            self.n >= MIN_READS && self.ms >= CHIP_CLOSE_MS
        } else {
            fast && self.n >= 1 || self.n >= MIN_READS && self.ms >= CHIP_OPEN_MS
        };
        if flip {
            *self = ChipSq { open: !self.open, ..ChipSq::DEFAULT };
        }
        self.open
    }
}

/// SQL-18.8: a tone match held through a short loss while the squelch is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ToneHold {
    held: bool,
    n: u8,
    ms: u16,
}

impl ToneHold {
    pub const DEFAULT: ToneHold = ToneHold { held: false, n: 0, ms: 0 };

    /// `matched`: this reading's tone decision (the squelch open and the tone heard). `open`: the squelch itself;
    /// closed ends the hold at once.
    pub fn step(&mut self, matched: bool, open: bool, dt_ms: u16) -> bool {
        if !open {
            *self = ToneHold::DEFAULT;
        } else if matched {
            *self = ToneHold { held: true, ..ToneHold::DEFAULT };
        } else if self.held {
            self.n = self.n.saturating_add(1);
            self.ms = self.ms.saturating_add(dt_ms);
            if self.n >= MIN_READS && self.ms >= TONE_LOST_MS {
                *self = ToneHold::DEFAULT;
            }
        }
        self.held
    }
}

/// SQL-18.1: how long the readings must pass in a row to open on ordinary receive, a short debounce in place of the
/// chip's open delay; and at least [`MIN_READS`] of them, whatever the poll (SQL-18.5: each reading counts for the
/// time since the one before, so the 50 ms poll of a lone slot opens in 100 ms, not 150, and inside Battery Save's
/// wake window; a review of Nov 20, 2026). At the 10 ms tick that is three readings, as decision 293 chose: on a
/// band whose RSSI sits over the open threshold with nothing on air (black indoors on 446.500, Oct 25, 2026), only
/// the noise test holds it shut, and a brief dip under it opened the squelch. A scan step or priority look opens on
/// the first.
pub const OPEN_MS: u16 = 30;
/// SQL-18.5: the fewest readings in a row that open, fade or hit the noise ceiling, whatever their time.
pub const MIN_READS: u8 = 2;
/// SQL-18.2 (decision 293): open, the noise closes it at least this far over the open threshold. The chip's own
/// ceiling is 1 over it, so a weak signal whose noise wobbled across opened and shut again and again.
pub const NOISE_HYST: u8 = 3;
/// How long the RSSI must stay under its close threshold (the noise still under the ceiling), and at least
/// [`MIN_READS`] readings, to close: a weak, fading signal rides through a short dip.
pub const FADE_MS: u16 = 30;

/// The thresholds, from the REG_78 and REG_4F words the chip was given (`SqCal::regs`): RSSI on REG_67's scale
/// (dBm = v / 2 - 160), noise on REG_65's (0-127).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub rssi_open: u16,
    pub rssi_close: u16,
    pub noise_open: u8,
    pub ceiling: u8,
}

impl Limits {
    pub fn from_regs(regs: (u16, u16)) -> Limits {
        Limits {
            rssi_open: regs.0 >> 8,
            rssi_close: regs.0 & 0xFF,
            noise_open: (regs.1 & 0x7F) as u8,
            ceiling: (regs.1 >> 8 & 0x7F) as u8,
        }
    }
}

/// One chip's squelch: open or closed, and the readings counted toward a change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoftSq {
    open: bool,
    /// Readings in a row toward a change, and their time (ms).
    n: u8,
    ms: u16,
    /// SQL-18.5: readings in a row at the noise ceiling (open).
    noisy: u8,
}

impl SoftSq {
    /// Closed, nothing counted (a `const` for the Radio task's static).
    pub const DEFAULT: SoftSq = SoftSq { open: false, n: 0, ms: 0, noisy: 0 };

    /// WATCH-17.5: closed, with passing readings counting toward opening.
    pub fn rising(&self) -> bool {
        !self.open && self.n > 0
    }

    /// The next decision from one reading, `dt_ms` after the one before (SQL-18.5: the poll is 10 ms or 50 ms).
    /// `fast`: open on the first reading that passes.
    pub fn step(&mut self, l: &Limits, rssi: u16, noise: u8, fast: bool, dt_ms: u16) -> bool {
        let count = |n: &mut u8, ms: &mut u16| {
            *n = n.saturating_add(1);
            *ms = ms.saturating_add(dt_ms);
        };
        if !self.open {
            if rssi >= l.rssi_open && noise <= l.noise_open {
                count(&mut self.n, &mut self.ms);
            } else {
                (self.n, self.ms) = (0, 0);
            }
            if fast && self.n >= 1 || self.n >= MIN_READS && self.ms >= OPEN_MS {
                *self = SoftSq { open: true, ..SoftSq::DEFAULT };
            }
            return self.open;
        }
        // the noise ceiling: the carrier's gone (two readings in a row, so one noisy reading doesn't cut it)
        if noise >= l.ceiling.max(l.noise_open.saturating_add(NOISE_HYST)) {
            self.noisy = self.noisy.saturating_add(1);
            if self.noisy >= MIN_READS {
                *self = SoftSq::DEFAULT;
            }
            return self.open;
        }
        self.noisy = 0;
        if rssi < l.rssi_close {
            count(&mut self.n, &mut self.ms);
            if self.n >= MIN_READS && self.ms >= FADE_MS {
                *self = SoftSq::DEFAULT;
            }
        } else {
            (self.n, self.ms) = (0, 0);
        }
        self.open
    }

    pub fn open(&self) -> bool {
        self.open
    }
}

#[cfg(test)]
mod tests {
    /// SQL-13.2, SQL-9.4: level 0 holds the strip on its slot, open, as monitor does; any other level sweeps on
    /// until a carrier; a muted or off slot never holds it.
    #[test]
    fn strip_held_at_level_0_or_monitor() {
        assert!(super::strip_held(false, 0, false));
        assert!(super::strip_held(true, 5, false));
        for l in 1..=9 {
            assert!(!super::strip_held(false, l, false));
        }
        assert!(!super::strip_held(true, 0, true));
    }

    use super::*;

    impl SoftSq {
        /// A reading at the 10 ms tick.
        fn st(&mut self, l: &Limits, rssi: u16, noise: u8, fast: bool) -> bool {
            self.step(l, rssi, noise, fast, 10)
        }
    }

    /// 443.475 at level 4 on the test radios (`sqcal`'s stock_thresholds): RSSI open 0x59, close 0x55; noise 40
    /// with 1 of hysteresis.
    const L: Limits = Limits { rssi_open: 0x59, rssi_close: 0x55, noise_open: 0x27, ceiling: 0x28 };
    /// A carrier: well over the RSSI threshold, quiet.
    const SIG: (u16, u8) = (0x80, 10);
    /// An empty channel as black read it (Oct 23, 2026): no RSSI to speak of, noise 46-50.
    const EMPTY: (u16, u8) = (0x40, 48);

    /// SQL-18: the thresholds come straight from the words the chip is given.
    #[test]
    fn limits_from_the_chips_words() {
        assert_eq!(Limits::from_regs((0x5955, 0x2827)), L);
    }

    /// SQL-18.1: ordinary receive opens on the third reading in a row that passes; a scan step on the first.
    #[test]
    fn opens_after_three_readings_or_one_when_fast() {
        let mut s = SoftSq::default();
        assert!(!s.st(&L, SIG.0, SIG.1, false));
        assert!(!s.st(&L, SIG.0, SIG.1, false));
        assert!(s.st(&L, SIG.0, SIG.1, false));
        let mut f = SoftSq::default();
        assert!(f.st(&L, SIG.0, SIG.1, true));
        // a lone passing reading between empty ones never opens
        let mut b = SoftSq::default();
        for r in [SIG, EMPTY, SIG, EMPTY, SIG, EMPTY] {
            assert!(!b.st(&L, r.0, r.1, false));
        }
        // decision 293: the band's RSSI over the open threshold with nothing on air, the noise dipping under it for
        // two readings at a time: never opens
        let mut d = SoftSq::default();
        for n in [48, 39, 39, 47, 38, 39, 50, 39, 46] {
            assert!(!d.st(&L, 0x74, n, false), "noise {n}");
        }
    }

    /// SQL-18.1: both have to pass: a strong signal under noise doesn't open, nor does quiet without the RSSI.
    #[test]
    fn needs_rssi_and_quiet() {
        let mut s = SoftSq::default();
        for _ in 0..5 {
            assert!(!s.st(&L, 0x80, 45, false), "noise over the open threshold");
        }
        for _ in 0..5 {
            assert!(!s.st(&L, 0x50, 5, false), "RSSI under the open threshold");
        }
        let mut z = SoftSq::default();
        assert!(z.st(&L, 0x59, 0x27, true), "at the thresholds themselves");
    }

    /// SQL-18.2, SQL-18.5: open, the noise reaching the ceiling (at least NOISE_HYST over the open threshold,
    /// decision 293) on two readings in a row shuts it: the carrier's gone, no tail; one noisy reading doesn't.
    #[test]
    fn the_ceiling_closes_on_two_readings() {
        let mut s = SoftSq::default();
        s.st(&L, SIG.0, SIG.1, true);
        assert!(s.st(&L, SIG.0, 0x28, false), "the chip's ceiling, 1 over: stays (a weak signal's wobble)");
        assert!(s.st(&L, SIG.0, 0x29, false), "2 over: stays");
        assert!(s.st(&L, SIG.0, 0x2A, false), "3 over once: rides it");
        assert!(s.st(&L, SIG.0, SIG.1, false), "quiet again");
        assert!(s.st(&L, SIG.0, 0x2A, false));
        assert!(!s.st(&L, SIG.0, 0x2A, false), "twice in a row, even with RSSI left: shut");
    }

    /// SQL-18.5: at the 50 ms poll of a lone slot, two passing readings open (100 ms, not 150): inside Battery Save's
    /// 180 ms wake window; one alone still doesn't.
    #[test]
    fn the_50_ms_poll_opens_on_two_readings() {
        let mut s = SoftSq::default();
        assert!(!s.step(&L, SIG.0, SIG.1, false, 50), "one reading isn't enough");
        assert!(s.step(&L, SIG.0, SIG.1, false, 50));
        let mut b = SoftSq::default();
        for r in [SIG, EMPTY, SIG, EMPTY] {
            assert!(!b.step(&L, r.0, r.1, false, 50), "alternating never opens");
        }
    }

    /// SQL-18.5: at 50 ms a fade closes on its second reading under the threshold (100 ms), a noisy one on its second
    /// at the ceiling; one of either rides.
    #[test]
    fn the_50_ms_poll_fades_and_closes_on_two() {
        let mut s = SoftSq::default();
        s.step(&L, SIG.0, SIG.1, true, 50);
        assert!(s.step(&L, 0x50, 20, false, 50), "one under: rides");
        assert!(!s.step(&L, 0x50, 20, false, 50), "two: closed");
        s.step(&L, SIG.0, SIG.1, true, 50);
        assert!(s.step(&L, SIG.0, 0x2A, false, 50), "one noisy: rides");
        assert!(!s.step(&L, SIG.0, 0x2A, false, 50), "two noisy: closed");
    }

    /// SQL-18.5: the first reading after a retune counts no time (dt 0): it can't open alone, the next one does once
    /// 30 ms have passed.
    #[test]
    fn a_reading_with_no_time_counts_toward_two() {
        let mut s = SoftSq::default();
        assert!(!s.step(&L, SIG.0, SIG.1, false, 0));
        assert!(!s.step(&L, SIG.0, SIG.1, false, 20), "two readings but only 20 ms");
        assert!(s.step(&L, SIG.0, SIG.1, false, 10), "30 ms");
    }

    /// SQL-18.2: a fading signal under the RSSI close threshold rides two readings and closes on the third; a
    /// reading back over it starts the count again.
    #[test]
    fn a_fade_closes_after_three_readings() {
        let mut s = SoftSq::default();
        s.st(&L, SIG.0, SIG.1, true);
        assert!(s.st(&L, 0x50, 20, false));
        assert!(s.st(&L, 0x50, 20, false));
        assert!(s.st(&L, 0x56, 20, false), "back over the close threshold");
        assert!(s.st(&L, 0x50, 20, false));
        assert!(s.st(&L, 0x50, 20, false));
        assert!(!s.st(&L, 0x50, 20, false));
        assert!(!s.open());
    }

    /// SQL-18.3, SQL-18.7: the chip decides until the setting says otherwise.
    #[test]
    fn the_chip_by_default() {
        assert!(chip_decides());
    }

    /// Only ever set true here: other tests read the shared flag as true (the default) at the same time.
    #[test]
    fn set_chip_decides_on() {
        set_chip_decides(true);
        assert!(chip_decides());
    }

    /// SQL-18.7: stock's debounce at its 10 ms loop: three open readings open, ten closed ones close; any reading
    /// the other way starts the count again.
    #[test]
    fn chip_sq_opens_on_three_closes_on_ten() {
        let mut c = ChipSq::default();
        assert!(!c.step(true, false, 10));
        assert!(!c.step(true, false, 10));
        assert!(c.step(true, false, 10), "third");
        for i in 0..9 {
            assert!(c.step(false, false, 10), "closed reading {i}: held");
        }
        assert!(c.step(true, false, 10), "open again: the count restarts");
        for _ in 0..9 {
            assert!(c.step(false, false, 10));
        }
        assert!(!c.step(false, false, 10), "the tenth closed reading in a row ends it");
        // a lone open reading between closed ones never opens
        for o in [true, false, true, false, true, false] {
            assert!(!c.step(o, false, 10));
        }
    }

    /// SQL-18.7: at a lone slot's 50 ms poll: two readings open (100 ms), two closed readings close (100 ms); a
    /// scan step opens on the first.
    #[test]
    fn chip_sq_at_50_ms_and_fast() {
        let mut c = ChipSq::default();
        assert!(!c.step(true, false, 50));
        assert!(c.step(true, false, 50));
        assert!(c.step(false, false, 50), "one closed: held");
        assert!(!c.step(false, false, 50), "two: 100 ms");
        let mut f = ChipSq::default();
        assert!(f.step(true, true, 10), "fast");
        let mut z = ChipSq::default();
        assert!(!z.step(true, false, 0), "a reading with no time can't open alone");
        assert!(z.rising(), "WATCH-17.5: counting");
        z.step(false, false, 10);
        assert!(!z.rising());
    }

    /// SQL-18.8: a tone lost for one reading doesn't mute; lost for 100 ms (and two readings) it does; a closed
    /// squelch ends it at once; it never starts without a match.
    #[test]
    fn tone_hold() {
        let mut t = ToneHold::default();
        assert!(!t.step(false, true, 10), "never matched: nothing held");
        assert!(t.step(true, true, 10));
        for _ in 0..9 {
            assert!(t.step(false, true, 10), "held");
        }
        assert!(!t.step(false, true, 10), "100 ms lost: muted");
        assert!(t.step(true, true, 10));
        assert!(!t.step(true, false, 10), "the squelch closed: at once");
        assert!(t.step(true, true, 50));
        assert!(t.step(false, true, 50));
        assert!(!t.step(false, true, 50), "two at 50 ms");
    }
}
