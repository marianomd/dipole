//! Optional receive policy based on a learned quiet RSSI reference. No calibration or flash writes.
use crate::freq::Freq10;

pub const CONFIG_LEN: usize = 18;
const REFERENCES: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// 0 calibrated software detector; 1 adaptive. The separate Chip/Software selector is retained.
    pub profile: u8,
    pub margin_db: u8,
    pub step_db: u8,
    pub rssi_hyst_db: u8,
    pub noise_open: u8,
    pub noise_close: u8,
    pub ceiling: u8,
    pub learn_noise: u8,
    pub settle_ms: u16,
    pub open_ms: u16,
    pub close_ms: u16,
    pub min_open_ms: u16,
    /// Quiet observation time, not wall time or number of scan visits.
    pub learn_ms: u16,
}

impl Config {
    pub const DEFAULT: Self = Self { profile: 0, margin_db: 3, step_db: 1, rssi_hyst_db: 3,
        noise_open: 34, noise_close: 44, ceiling: 60, learn_noise: 50,
        settle_ms: 20, open_ms: 50, close_ms: 40, min_open_ms: 0, learn_ms: 1000 };

    pub fn bytes(self) -> [u8; CONFIG_LEN] {
        let mut b = [0; CONFIG_LEN];
        b[..8].copy_from_slice(&[self.profile, self.margin_db, self.step_db, self.rssi_hyst_db,
            self.noise_open, self.noise_close, self.ceiling, self.learn_noise]);
        for (i, v) in [self.settle_ms, self.open_ms, self.close_ms, self.min_open_ms, self.learn_ms].into_iter().enumerate() {
            b[8 + i * 2..10 + i * 2].copy_from_slice(&v.to_le_bytes());
        }
        b
    }

    pub fn parse(b: &[u8]) -> Option<Self> {
        if b.len() != CONFIG_LEN { return None; }
        let u16_at = |n| u16::from_le_bytes([b[n], b[n + 1]]);
        let c = Self { profile: b[0], margin_db: b[1], step_db: b[2], rssi_hyst_db: b[3],
            noise_open: b[4], noise_close: b[5], ceiling: b[6], learn_noise: b[7],
            settle_ms: u16_at(8), open_ms: u16_at(10), close_ms: u16_at(12), min_open_ms: u16_at(14), learn_ms: u16_at(16) };
        (c.profile <= 1 && c.margin_db <= 20 && c.step_db <= 6 && c.rssi_hyst_db <= 12
            && c.noise_open < c.noise_close && c.noise_close <= c.ceiling && c.ceiling <= 127
            && c.learn_noise >= c.noise_close && c.learn_noise <= 127
            && c.settle_ms >= 10 && c.settle_ms <= 100 && c.settle_ms.is_multiple_of(5)
            && c.open_ms >= 10 && c.open_ms <= 250 && c.open_ms.is_multiple_of(10)
            && c.close_ms >= 10 && c.close_ms <= 500 && c.close_ms.is_multiple_of(10)
            && c.min_open_ms <= 1000 && c.min_open_ms.is_multiple_of(10)
            && c.learn_ms >= 100 && c.learn_ms <= 10_000 && c.learn_ms.is_multiple_of(100)).then_some(c)
    }
}

/// A coherent part of the radio snapshot, interpreted by views without affecting reception.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Live {
    pub freq: Freq10,
    pub floor: u16,
    pub open: u16,
    pub close: u16,
    pub noise: u8,
    pub noise_open: u8,
    pub noise_close: u8,
    pub ceiling: u8,
    pub margin_db: u8,
    pub confidence: u8,
    /// 0 inactive, 1 provisional, 2 learning, 3 learned.
    pub state: u8,
    pub learning: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Reading {
    pub now: u32,
    pub freq: Freq10,
    /// Chip and demodulator/bandwidth identity; changing it never shares a reference.
    pub mode: u8,
    pub level: u8,
    pub raw: u16,
    pub noise: u8,
    pub seed: u16,
    pub monitor: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Vote {
    pub open: bool,
    pub fresh: bool,
    pub pending: bool,
    pub learned: bool,
    pub settled: bool,
    pub live: Live,
}

#[derive(Clone, Copy)]
struct Reference { freq: Freq10, touched: u32, floor: u16, quiet_ms: u16, fraction: u16, mode: u8 }
impl Reference {
    const EMPTY: Self = Self { freq: 0, touched: 0, floor: 0, quiet_ms: 0, fraction: 0, mode: 0 };
}

#[derive(Clone, Copy)]
struct Gate {
    key: Option<(Freq10, u8)>, since: u32, at: u32, level: u8,
    good_at: Option<u32>, good_reads: u8, bad_ms: u16, bad_reads: u8,
    opened: u32, open: bool, quiet_ms: u16, quiet_raw: u16, recheck: bool,
}
impl Gate {
    const EMPTY: Self = Self { key: None, since: 0, at: 0, level: 0, good_at: None, good_reads: 0,
        bad_ms: 0, bad_reads: 0, opened: 0, open: false, quiet_ms: 0, quiet_raw: 0, recheck: false };
    fn close(&mut self) { self.open = false; self.good_at = None; self.good_reads = 0; self.bad_ms = 0; self.bad_reads = 0; }
}

pub struct Detector { config: Config, references: [Reference; REFERENCES], gates: [Gate; 2], serial: u32 }

impl Detector {
    pub const fn new() -> Self { Self { config: Config::DEFAULT, references: [Reference::EMPTY; REFERENCES], gates: [Gate::EMPTY; 2], serial: 0 } }
    pub fn config(&self) -> Config { self.config }
    pub fn reset(&mut self) { self.references = [Reference::EMPTY; REFERENCES]; self.gates = [Gate::EMPTY; 2]; }
    pub fn retuned(&mut self, chip: usize) { self.gates[chip] = Gate::EMPTY; }
    pub fn pending(&self, chip: usize) -> bool { !self.gates[chip].open && self.gates[chip].good_at.is_some() }
    pub fn can_extend(&self, chip: usize, now: u32, dwell_ms: u32) -> bool {
        now.wrapping_sub(self.gates[chip].since) <= dwell_ms + self.config.settle_ms as u32 + self.config.open_ms as u32 + 20
    }

    pub fn configure(&mut self, config: Config) {
        if Config::parse(&config.bytes()) != Some(config) { return; }
        if config == self.config { return; }
        if config.profile != self.config.profile { self.gates = [Gate::EMPTY; 2]; }
        else {
            for g in &mut self.gates { g.recheck = true; g.good_at = None; g.good_reads = 0; }
        }
        if config.learn_noise != self.config.learn_noise { self.reset(); }
        if config.learn_ms != self.config.learn_ms { for r in &mut self.references { r.fraction = 0; } }
        self.config = config;
    }

    fn reference(&mut self, r: Reading) -> usize {
        self.serial = self.serial.wrapping_add(1);
        // Quiet neighbours can train a busy channel in the same MHz. Thirty-two entries cover
        // the entire airband without allocating a reference for each memory in a large zone.
        let bucket = r.freq / 100_000 * 100_000;
        let i = self.references.iter().position(|v| v.freq == bucket && v.mode == r.mode).unwrap_or_else(|| {
            let i = self.references.iter().position(|v| v.freq == 0).unwrap_or_else(|| {
                (0..REFERENCES).max_by_key(|&n| self.serial.wrapping_sub(self.references[n].touched)).unwrap_or(0)
            });
            self.references[i] = Reference { freq: bucket, mode: r.mode, floor: r.seed.clamp(30, 255) * 16, ..Reference::EMPTY };
            i
        });
        self.references[i].touched = self.serial;
        i
    }

    pub fn observe(&mut self, chip: usize, r: Reading) -> Vote {
        let c = self.config;
        let i = self.reference(r);
        let g = &mut self.gates[chip];
        if g.key != Some((r.freq, r.mode)) {
            *g = Gate { key: Some((r.freq, r.mode)), since: r.now, at: r.now, level: r.level, ..Gate::EMPTY };
        }
        let gap = r.now.wrapping_sub(g.at);
        if gap > 25 { g.good_at = None; g.good_reads = 0; g.bad_ms = 0; g.bad_reads = 0; g.quiet_ms = 0; }
        let dt = if gap <= 25 { gap.min(20) as u16 } else { 0 };
        g.at = r.now;
        let settled = r.now.wrapping_sub(g.since) >= c.settle_ms as u32;
        let reference = &mut self.references[i];
        let was_learned = reference.quiet_ms >= c.learn_ms;
        // Only stable, quiet, settled observations count. Neither time away from the frequency,
        // an admitted transmission, an opening candidate, nor monitor/SQL0 can move the reference.
        let quiet = !g.open && g.good_at.is_none() && !r.monitor && r.level != 0
            && r.noise >= c.learn_noise && r.raw >= 30 && r.raw <= 255;
        if quiet && dt != 0 {
            if g.quiet_ms == 0 || g.quiet_raw.abs_diff(r.raw) > 4 { g.quiet_ms = dt; }
            else { g.quiet_ms = g.quiet_ms.saturating_add(dt); }
            g.quiet_raw = r.raw;
        } else { g.quiet_ms = 0; }
        let learning = settled && quiet && g.quiet_ms >= 20 && dt != 0;
        if learning {
            let target = r.raw * 16;
            if target < reference.floor {
                reference.floor -= (reference.floor - target).div_ceil(4);
                reference.fraction = 0;
            } else {
                let n = (target - reference.floor) as u32 * dt as u32 + reference.fraction as u32;
                reference.floor += (n / c.learn_ms as u32) as u16;
                reference.fraction = (n % c.learn_ms as u32) as u16;
            }
            reference.quiet_ms = reference.quiet_ms.saturating_add(dt).min(c.learn_ms);
        }
        let floor = reference.floor.div_ceil(16);
        let margin_db = c.margin_db.saturating_add(c.step_db.saturating_mul(r.level.saturating_sub(1).min(8)));
        let ro = floor.saturating_add(margin_db as u16 * 2).min(511);
        let rc = ro.saturating_sub(c.rssi_hyst_db as u16 * 2);
        let fresh = settled && r.raw >= ro && r.noise <= c.noise_open;
        if g.level != r.level { g.recheck = true; g.good_at = None; g.good_reads = 0; g.level = r.level; }
        if g.recheck { if !fresh { g.close(); } g.recheck = false; }
        if r.level == 0 { g.open = true; }
        else if !settled || r.noise >= c.ceiling { g.close(); }
        else if g.open {
            if r.raw < rc || r.noise >= c.noise_close {
                if dt != 0 { g.bad_ms = g.bad_ms.saturating_add(dt); g.bad_reads = g.bad_reads.saturating_add(1); }
                if g.bad_ms >= c.close_ms && g.bad_reads >= 2 && r.now.wrapping_sub(g.opened) >= c.min_open_ms as u32 { g.close(); }
            } else { g.bad_ms = 0; g.bad_reads = 0; }
        } else if fresh {
            let first = *g.good_at.get_or_insert(r.now);
            if dt != 0 { g.good_reads = g.good_reads.saturating_add(1); }
            if g.good_reads >= 3 && r.now.wrapping_sub(first) >= c.open_ms as u32 {
                g.open = true; g.opened = r.now; g.good_at = None; g.good_reads = 0;
            }
        } else { g.good_at = None; g.good_reads = 0; }
        let confidence = (reference.quiet_ms as u32 * 100 / c.learn_ms as u32).min(100) as u8;
        Vote { open: g.open, fresh, pending: !g.open && g.good_at.is_some(),
            learned: !was_learned && reference.quiet_ms >= c.learn_ms, settled,
            live: Live { freq: r.freq, floor, open: ro, close: rc, noise: r.noise, noise_open: c.noise_open,
                noise_close: c.noise_close, ceiling: c.ceiling, margin_db, confidence, learning,
                state: if confidence == 100 { 3 } else if confidence != 0 { 2 } else { 1 } } }
    }
}

impl Default for Detector { fn default() -> Self { Self::new() } }

#[cfg(test)]
mod tests {
    use super::*;
    fn reading(now: u32, raw: u16, noise: u8) -> Reading {
        Reading { now, freq: 14_652_000, mode: 1, level: 4, raw, noise, seed: 90, monitor: false }
    }
    fn detector() -> Detector { let mut d = Detector::new(); d.configure(Config { profile: 1, ..Config::DEFAULT }); d }

    #[test]
    fn tagged_config_is_validated_as_a_whole() {
        let c = Config::DEFAULT;
        assert_eq!(Config::parse(&c.bytes()), Some(c));
        for invalid in [Config { profile: 2, ..c }, Config { noise_open: c.noise_close, ..c },
            Config { ceiling: c.noise_close - 1, ..c }, Config { learn_noise: 0, ..c },
            Config { learn_ms: 0, ..c }, Config { open_ms: 15, ..c }] {
            assert_eq!(Config::parse(&invalid.bytes()), None);
        }
        assert_eq!(Config::parse(&c.bytes()[..17]), None);
    }

    #[test]
    fn settling_and_repeated_timestamps_cannot_learn_or_open() {
        let mut d = detector();
        for now in [0, 0, 10, 10] {
            let v = d.observe(0, reading(now, 4, 120));
            assert!(!v.open && v.live.confidence == 0 && v.live.floor == 90);
        }
        for _ in 0..20 { assert!(!d.observe(0, reading(20, 150, 10)).open); }
    }

    #[test]
    fn quiet_reference_learns_but_candidates_transmissions_and_monitor_do_not() {
        let mut d = detector();
        for now in (0..=1200).step_by(10) { d.observe(0, reading(now, 100, 60)); }
        let before = d.observe(0, reading(1210, 100, 60));
        assert_eq!(before.live.confidence, 100);
        assert!((96..=100).contains(&before.live.floor));
        for now in (1220..=1400).step_by(10) { d.observe(0, reading(now, 150, 10)); }
        let signal = d.observe(0, reading(1410, 150, 10));
        assert!(signal.open);
        assert_eq!(signal.live.floor, before.live.floor);
        for now in (1420..=1800).step_by(10) { d.observe(0, Reading { monitor: true, ..reading(now, 160, 80) }); }
        assert_eq!(d.observe(0, reading(1810, 160, 10)).live.floor, before.live.floor);
    }

    #[test]
    fn ceiling_closes_despite_minimum_open_and_noise_bursts_do_not_open() {
        let mut d = detector();
        d.configure(Config { profile: 1, min_open_ms: 1000, ..Config::DEFAULT });
        for now in (0..=100).step_by(10) { d.observe(0, reading(now, 150, 10)); }
        assert!(!d.observe(0, reading(110, 150, 100)).open);
        for start in [200, 400, 600] {
            d.observe(0, reading(start, 150, 60));
            for now in (start + 10..=start + 30).step_by(10) { assert!(!d.observe(0, reading(now, 150, 10)).open); }
            assert!(!d.observe(0, reading(start + 40, 150, 60)).open);
        }
    }

    #[test]
    fn references_are_isolated_bounded_and_retune_time_never_counts_as_learning() {
        let mut d = detector();
        for now in (0..=1200).step_by(10) { d.observe(0, reading(now, 130, 65)); }
        let learned = d.observe(0, reading(1210, 130, 65));
        assert_eq!(learned.live.confidence, 100);
        let other = d.observe(0, Reading { mode: 0, ..reading(1220, 80, 65) });
        assert_eq!(other.live.confidence, 0);
        for n in 1..=REFERENCES as u32 {
            d.retuned(0);
            let v = d.observe(0, Reading { freq: 14_652_000 + n * 100_000, ..reading(50_000 + n * 1000, 80, 65) });
            assert_eq!(v.live.confidence, 0);
        }
        assert_eq!(d.observe(0, reading(100_000, 80, 65)).live.confidence, 0);
        assert!(d.references.iter().all(|r| r.freq != 0));
    }

    #[test]
    fn tightening_sensitivity_rechecks_live_without_discarding_the_noise_reference() {
        let mut d = detector();
        for now in (0..=1200).step_by(10) { d.observe(0, reading(now, 100, 60)); }
        for now in (1210..=1400).step_by(10) { d.observe(0, reading(now, 130, 10)); }
        assert!(d.observe(0, reading(1410, 130, 10)).open);
        d.configure(Config { profile: 1, margin_db: 20, ..Config::DEFAULT });
        let tightened = d.observe(0, reading(1420, 130, 10));
        assert!(!tightened.open);
        assert_eq!(tightened.live.confidence, 100);
    }

    #[test]
    fn quiet_neighbour_in_the_same_mhz_trains_the_reference_without_sharing_admission() {
        let mut d = detector();
        for now in (0..=1200).step_by(10) { d.observe(0, reading(now, 100, 65)); }
        let next = d.observe(0, Reading { freq: 14_655_000, ..reading(1210, 150, 10) });
        assert_eq!(next.live.confidence, 100);
        assert!(!next.open && !next.settled);
    }

    #[test]
    fn missing_observations_break_opening_confirmation() {
        let mut d = detector();
        for now in (0..=50).step_by(10) { assert!(!d.observe(0, reading(now, 150, 10)).open); }
        assert!(!d.observe(0, reading(1000, 150, 10)).open);
        assert!(!d.observe(0, reading(1010, 150, 10)).open);
    }
}
