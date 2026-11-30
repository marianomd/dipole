//! Shared learned-noise policy for regular receive, watch, scans and held scope reception.
use super::*;
use ferrite_core::adaptive_sql::{Reading, Vote};

impl Radio {
    pub(super) fn adaptive_on(&self) -> bool {
        !ferrite_core::softsq::chip_decides() && self.adaptive.config().profile == 1
    }
    pub(super) fn sql_sync(&mut self) {
        if let Some(config) = crate::chan::SQ_POLICY.try_take() { self.adaptive.configure(config); }
        let profile = if ferrite_core::softsq::chip_decides() { 0 } else { 1 + self.adaptive.config().profile };
        if self.sql_profile != profile {
            self.sql_profile = profile;
            self.sq_key = [None; 2];
            self.adaptive.retuned(0);
            self.adaptive.retuned(1);
            if let Some(sc) = self.scope.as_mut() { sc.sq.reset(); }
            for sl in &mut self.live.slots { sl.adaptive = Default::default(); }
        }
    }
    pub(super) fn sql_read(&mut self, chip: u8, slot: u8, freq: Freq10, level: u8, raw: u16, noise: u8, now: u32) -> Vote {
        let n = chip as usize;
        let rx = self.rx_set[n];
        let mode = chip << 2 | u8::from(rx.is_some_and(|r| r.am)) | u8::from(rx.is_some_and(|r| r.narrow)) << 1;
        let vote = self.adaptive.observe(n, Reading { now, freq, mode, level, raw, noise,
            seed: self.sqcal.rx_regs(freq, 1).0 >> 8, monitor: slot < 3 && self.monitor & 1 << slot != 0 });
        let sl = &mut self.live.slots[slot as usize % SLOTS];
        sl.adaptive = vote.live;
        sl.sq_threshold = (level != 0).then_some(vote.live.open as i16 / 2 - 160);
        vote
    }
    pub(super) fn sql_trace(sample: &mut ferrite_core::rfdiag::Sample, vote: Vote, scope: bool) {
        let v = vote.live;
        sample.kind = if vote.learned { 9 } else if scope { 8 } else { 7 };
        sample.route = v.floor;
        sample.af = [v.open, v.close];
        sample.limits = ((v.confidence as u16) << 8 | v.ceiling as u16,
            (v.noise_close as u16) << 8 | v.noise_open as u16);
    }
}
