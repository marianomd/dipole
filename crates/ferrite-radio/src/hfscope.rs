//! A sequential HF survey. Each tick does bounded command work; tune and metric settling never busy-wait.

use ferrite_core::{freq::Freq10, msg::{HfScopeCfg, HfScopeLive, ModeLive, SCOPE_BARS}};

/// The receiver remains powered in its original AM or patched SSB mode throughout the survey.
pub trait Receiver {
    type Error;
    fn tune(&mut self, freq: Freq10) -> Result<(), Self::Error>;
    /// True only after STC; SSB implementations also restore the point's BFO here.
    fn complete(&mut self) -> Result<bool, Self::Error>;
    /// One comparable display level (dBm + 160, zero reserved for missing data).
    fn level(&mut self) -> Result<u8, Self::Error>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase { Start, Tune, Drain, Settle, Sample, Held, Failed }

/// The maximum time allowed for one explicit tune, independent of additional metric settling.
pub const TUNE_TIMEOUT_MS: u32 = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event { Point, Sweep, Listening, Failed }

pub struct Run {
    cfg: HfScopeCfg,
    mode: u8,
    centre: Freq10,
    walk: ferrite_core::scopepan::Pass,
    bars: [u8; SCOPE_BARS],
    sweeps: u8,
    sweep_ms: u16,
    started: u32,
    phase_at: u32,
    phase: Phase,
    listen: Freq10,
    tuned: Freq10,
    pub returning: bool,
}

/// SI HF AM below 18 MHz; SSB/CW follow the existing experimental range below 30 MHz.
pub fn supported(freq: Freq10, mode: u8) -> bool {
    (15_000..if matches!(mode, 3..=5) { 3_000_000 } else { 1_800_000 }).contains(&freq)
        && matches!(mode, 2..=5)
}

pub fn point(centre: Freq10, cfg: HfScopeCfg, at: u8) -> Option<Freq10> {
    let f = centre as i64 + (at as i64 - cfg.bars as i64 / 2) * cfg.step as i64;
    u32::try_from(f).ok()
}

pub fn span_supported(centre: Freq10, cfg: HfScopeCfg, mode: u8) -> bool {
    let cfg = cfg.normalised();
    [0, cfg.bars - 1].into_iter().all(|i| point(centre, cfg, i).is_some_and(|f| supported(f, mode)))
}

impl Run {
    pub fn new(centre: Freq10, cfg: HfScopeCfg, mode: u8, now: u32) -> Option<Self> {
        let cfg = cfg.normalised();
        if !span_supported(centre, cfg, mode) { return None; }
        Some(Self { cfg, mode, centre, walk: ferrite_core::scopepan::Pass::new(cfg.bars, None), bars: [0; SCOPE_BARS], sweeps: 0, sweep_ms: 0,
            started: now, phase_at: now, phase: Phase::Start, listen: 0, tuned: centre, returning: false })
    }

    pub fn target(&self) -> Freq10 {
        if self.listen != 0 { self.listen } else { point(self.centre, self.cfg, self.walk.at).unwrap_or(self.centre) }
    }

    pub fn tuned(&self) -> Freq10 { self.tuned }
    pub fn awaiting_tune(&self) -> bool { matches!(self.phase, Phase::Tune | Phase::Drain) }

    pub fn recentre(&mut self, centre: Freq10, cfg: HfScopeCfg, mode: u8, now: u32) -> bool {
        let cfg = cfg.normalised();
        if !span_supported(centre, cfg, mode) { return false; }
        let shifted = if self.cfg == cfg && self.mode == mode {
            ferrite_core::scopepan::shift(&mut self.bars[..cfg.bars as usize], self.centre, centre, cfg.step as Freq10)
        } else { self.bars.fill(0); None };
        self.cfg = cfg;
        self.mode = mode;
        self.centre = centre;
        if shifted.is_none() { self.sweeps = 0; }
        self.sweep_ms = 0;
        self.listen(0, false, now);
        self.walk = ferrite_core::scopepan::Pass::new(cfg.bars, shifted);
        true
    }

    /// Cancels any unfinished point. No sample from that tune can leak into the new acquisition.
    pub fn listen(&mut self, freq: Freq10, returning: bool, now: u32) {
        self.listen = freq;
        self.returning = returning;
        // An accepted tune still needs STC before another tune is issued. Discard its sample afterwards.
        if matches!(self.phase, Phase::Tune | Phase::Drain) {
            self.phase = Phase::Drain;
        } else {
            self.phase = Phase::Start;
            self.phase_at = now;
        }
        if freq == 0 { self.started = now; self.walk = ferrite_core::scopepan::Pass::new(self.cfg.bars, None); }
    }

    pub fn held(&self) -> bool { self.phase == Phase::Held }
    pub fn failed(&self) -> bool { self.phase == Phase::Failed }
    pub fn fail(&mut self) { self.phase = Phase::Failed; }

    pub fn progress(&self) -> HfScopeLive {
        HfScopeLive { at: self.walk.at, failed: self.failed(), sweep_ms: self.sweep_ms }
    }

    pub fn live(&self) -> ModeLive {
        ModeLive::Scope { centre: self.centre, bars: self.bars, n: self.cfg.bars,
            sweeps: self.sweeps, listen: self.listen, open: self.held() }
    }

    pub fn tick(&mut self, now: u32, io: &mut impl Receiver) -> Option<Event> {
        let result = match self.phase {
            Phase::Start => io.tune(self.target()).map(|()| {
                self.tuned = self.target();
                self.phase = Phase::Tune;
                self.phase_at = now;
                None
            }),
            Phase::Tune | Phase::Drain => {
                if now.wrapping_sub(self.phase_at) >= TUNE_TIMEOUT_MS {
                    self.phase = Phase::Failed;
                    return Some(Event::Failed);
                }
                io.complete().map(|done| {
                    if done {
                        self.phase = if self.phase == Phase::Drain { Phase::Start } else { Phase::Settle };
                        self.phase_at = now;
                    }
                    None
                })
            }
            Phase::Settle => {
                if now.wrapping_sub(self.phase_at) >= self.cfg.settle_ms as u32 { self.phase = Phase::Sample; }
                return None;
            }
            Phase::Sample => io.level().map(|level| {
                if self.listen != 0 {
                    self.phase = Phase::Held;
                    Some(Event::Listening)
                } else {
                    self.bars[self.walk.at as usize] = level.max(1);
                    self.phase = Phase::Start;
                    if self.walk.advance(self.cfg.bars) {
                        self.sweeps = self.sweeps.wrapping_add(1);
                        self.sweep_ms = now.wrapping_sub(self.started).min(u16::MAX as u32) as u16;
                        self.started = now;
                        Some(Event::Sweep)
                    } else { Some(Event::Point) }
                }
            }),
            Phase::Held | Phase::Failed => return None,
        };
        match result {
            Ok(event) => event,
            Err(_) => { self.phase = Phase::Failed; Some(Event::Failed) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Rx { target: Freq10, complete: bool, reads: usize, tunes: usize, fail: bool }
    impl Receiver for Rx {
        type Error = ();
        fn tune(&mut self, f: Freq10) -> Result<(), ()> { self.target = f; self.tunes += 1; if self.fail { Err(()) } else { Ok(()) } }
        fn complete(&mut self) -> Result<bool, ()> { if self.fail { Err(()) } else { Ok(self.complete) } }
        fn level(&mut self) -> Result<u8, ()> { self.reads += 1; if self.fail { Err(()) } else { Ok(50) } }
    }
    #[test]
    fn waits_for_stc_then_metric_settling_and_reports_real_sweep_time() {
        let mut r = Run::new(710_000, HfScopeCfg::DEFAULT, 4, 0).unwrap();
        let mut io = Rx::default();
        r.tick(0, &mut io);
        for t in [10, 20, 30] { r.tick(t, &mut io); }
        assert_eq!(io.reads, 0);
        io.complete = true;
        r.tick(40, &mut io);
        r.tick(50, &mut io);
        r.tick(60, &mut io);
        assert_eq!(io.reads, 0);
        assert_eq!(r.tick(70, &mut io), Some(Event::Point));
        assert_eq!(r.progress().at, 1);
        for t in (80..=2100).step_by(10) { r.tick(t, &mut io); }
        assert!(r.progress().sweep_ms > 0);
        assert!(matches!(r.live(), ModeLive::Scope { sweeps: 1, .. }));
    }
    #[test]
    fn cancellation_drops_pending_point_and_returns_exact_frequency() {
        let mut r = Run::new(710_053, HfScopeCfg::DEFAULT, 4, u32::MAX - 40).unwrap();
        let mut io = Rx::default();
        r.tick(u32::MAX - 30, &mut io);
        r.listen(710_053, true, u32::MAX - 20);
        r.tick(u32::MAX - 10, &mut io);
        assert_ne!(io.target, 710_053, "the old tune completes before another starts");
        io.complete = true;
        for t in [0, 10, 20, 30, 40, 50] { r.tick(t, &mut io); }
        assert_eq!(io.target, 710_053);
        assert!(r.held() && r.returning);
        assert_eq!(r.progress().at, 0);
        assert!(matches!(r.live(), ModeLive::Scope { bars, listen: 710_053, .. } if bars == [0; SCOPE_BARS]));
    }
    #[test]
    fn timeout_and_bus_errors_stop_without_fabricated_samples() {
        for fail in [false, true] {
            let mut r = Run::new(710_000, HfScopeCfg::DEFAULT, 2, 0).unwrap();
            let mut io = Rx { fail, ..Rx::default() };
            r.tick(0, &mut io);
            r.tick(TUNE_TIMEOUT_MS, &mut io);
            assert!(r.progress().failed);
            assert_eq!(io.reads, 0);
            r.tick(10_000, &mut io);
            assert_eq!(io.tunes, 1);
        }
    }
    #[test]
    fn rejects_unsupported_receivers_and_normalises_raster() {
        for (f, m) in [(710_000, 0), (1_810_000, 2), (3_000_000, 3), (15_000, 2)] {
            assert!(Run::new(f, HfScopeCfg::DEFAULT, m, 0).is_none());
        }
        let c = HfScopeCfg { bars: 255, step: 150, settle_ms: 0 }.normalised();
        assert_eq!((c.bars, c.step, c.settle_ms), (30, 100, 10));
    }

    #[test]
    fn changed_span_drains_the_old_tune_and_clears_its_points() {
        let mut r = Run::new(710_000, HfScopeCfg::DEFAULT, 3, 0).unwrap();
        r.bars[..30].fill(70);
        let mut io = Rx::default();
        r.tick(0, &mut io);
        let cfg = HfScopeCfg { bars: 60, step: 100, settle_ms: 30 };
        assert!(r.recentre(711_000, cfg, 3, 10));
        r.tick(20, &mut io);
        assert_eq!(io.tunes, 1);
        io.complete = true;
        r.tick(30, &mut io);
        r.tick(40, &mut io);
        assert_eq!((io.tunes, io.target, io.reads), (2, 708_000, 0));
        assert!(matches!(r.live(), ModeLive::Scope { centre: 711_000, n: 60, bars, .. } if bars == [0; SCOPE_BARS]));
    }

    #[test]
    fn pan_reuses_frequency_matched_points_drains_old_work_and_measures_the_edge_first() {
        let cfg = HfScopeCfg::DEFAULT;
        let mut r = Run::new(710_000, cfg, 3, 0).unwrap();
        for (i, v) in r.bars.iter_mut().take(30).enumerate() { *v = 50 + i as u8; }
        r.sweeps = 7;
        let mut io = Rx::default();
        r.tick(0, &mut io);
        let centre = 710_000 + cfg.step as u32;
        assert!(r.recentre(centre, cfg, 3, 10));
        for (i, &v) in r.bars.iter().take(29).enumerate() { assert_eq!(v,51+i as u8); }
        assert_eq!(r.bars[29],0);
        assert_eq!(r.sweeps,7);
        io.complete = true;
        r.tick(20,&mut io); // the old tune completes, without contributing a sample
        r.tick(30,&mut io);
        assert_eq!(io.target,point(centre,cfg,29).unwrap());
        r.tick(40,&mut io);
        r.tick(60,&mut io);
        assert_eq!(r.tick(70,&mut io),Some(Event::Point));
        assert_eq!((r.bars[29],r.sweeps,r.progress().at),(50,7,0));
        assert_eq!(r.bars[0],51,"the old in-flight measurement was discarded");
        assert!(r.recentre(centre,cfg,4,80));
        assert!(r.bars.iter().all(|&v|v==0),"a different demodulator starts fresh");
    }
}
