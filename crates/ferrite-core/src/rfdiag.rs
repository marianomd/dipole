//! Receiver measurements and counters. Optional persistence is handled by the normal event store;
//! measurement never writes settings, calibration or receiver controls.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    pub at: u32,
    pub freq: u32,
    pub raw: u16,
    pub limits: (u16, u16),
    pub age: u16,
    pub lost: u16,
    pub tone: u16,
    pub slot: u8,
    pub chip: u8,
    pub noise: u8,
    pub sql: u8,
    /// Chip, detector, admitted carrier, audio gate, fresh pass, scan step, AM, software detector.
    pub flags: u8,
    pub mhz: u8,
    /// 0 receiver reading, 1/2 receiver transition/heartbeat, 3 boot, 4/5 scope transition/heartbeat,
    /// 6 scope reading, 7/8 adaptive regular/scope reading, 9 learned-reference checkpoint.
    pub kind: u8,
    /// Audio route flags; for kinds 7–9 the raw learned RSSI reference instead.
    pub route: u16,
    /// Actual REG_47 readback; 0xFFFF when that chip is not receiving. Kinds 7–9 hold adaptive RSSI gates.
    pub af: [u16; 2],
}

impl Sample {
    pub const EMPTY: Self = Self { at: 0, freq: 0, raw: 0, limits: (0, 0), age: 0, lost: 0, tone: 0, slot: 0, chip: 0, noise: 0, sql: 0, flags: 0, mhz: 0, kind: 0, route: 0, af: [u16::MAX; 2] };
}

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

pub static PERSIST: AtomicBool = AtomicBool::new(false);
/// Most recently scheduled normal receive poll; scope points have their own dwell.
pub static POLL_MS: AtomicU32 = AtomicU32::new(0);
static COUNTS: [AtomicU32; 11] = [const { AtomicU32::new(0) }; 11];
pub const STORE_LOST: usize = 9;
pub const QUEUE_LOST: usize = 10;

pub fn count(i: usize) { COUNTS[i].fetch_add(1, Relaxed); }
pub fn counts() -> [u32; 11] { core::array::from_fn(|i| COUNTS[i].load(Relaxed)) }

/// Volatile Fast AM diagnostics; never added to the persistent event log.
static FAST: [AtomicU32; 16] = [const { AtomicU32::new(0) }; 16];
pub const FAST_REACQUIRE: usize = 12;
pub const FAST_CACHE_WAIT: usize = 13;
pub const FAST_EXTEND: usize = 14;
pub fn fast_counts() -> [u32; 16] { core::array::from_fn(|i| FAST[i].load(Relaxed)) }
pub fn fast_count(i: usize) { if let Some(c) = FAST.get(i) { c.fetch_add(1, Relaxed); } }
pub fn fast_probe(reason: crate::scan::AmProbe) { fast_count(0); fast_count(reason as usize); }
pub fn fast_step(age: u32, dwell: u32, now: u32) {
    fast_count(if age < dwell { 8 } else { 9 });
    FAST[10].fetch_add(age, Relaxed);
    FAST[11].fetch_max(age, Relaxed);
    FAST[15].store(now, Relaxed);
}

/// Count decisions at their producer, even if a diagnostic queue is full.
pub fn level(before: u8, now: u8) {
    count(0);
    let rising = now & !before;
    if rising & 1 != 0 { count(1); }
    if rising & 2 != 0 { count(2); }
    if rising & 4 != 0 { count(3); }
    if rising & 8 != 0 { count(4); }
}

pub fn audio(before: u16, now: u16) {
    if before & 7 == 0 && now & 7 != 0 { count(5); }
    let rising = now & !before;
    if rising & (1 << 5) != 0 { count(6); }
    if rising & (1 << 7) != 0 { count(7); }
    if rising & (1 << 15) != 0 { count(8); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_scan_counts_separate_probe_reasons_from_completed_step_time() {
        let before = fast_counts();
        fast_probe(crate::scan::AmProbe::Quiet);
        fast_probe(crate::scan::AmProbe::Quiet);
        fast_probe(crate::scan::AmProbe::Rssi);
        fast_step(40, 50, 40);
        fast_step(50, 50, 100);
        fast_step(70, 50, 200);
        fast_count(FAST_CACHE_WAIT);
        let after = fast_counts();
        assert_eq!(after[0].wrapping_sub(before[0]), 3);
        assert_eq!(after[1].wrapping_sub(before[1]), 2);
        assert_eq!(after[2].wrapping_sub(before[2]), 1);
        assert_eq!(after[8].wrapping_sub(before[8]), 1);
        assert_eq!(after[9].wrapping_sub(before[9]), 2);
        assert_eq!(after[10].wrapping_sub(before[10]), 160);
        assert!(after[11] >= 70);
        assert_eq!(after[15], 200);
        assert_eq!(after[13].wrapping_sub(before[13]), 1);
    }

    #[test]
    fn producer_counts_distinguish_detector_admission_route_and_amplifier_edges() {
        let before = counts();
        level(0, 15);
        level(15, 15);
        let on = 7 | 32 | 128 | 0x8000;
        audio(0, on);
        audio(on, on);
        let after = counts();
        assert_eq!(after[0].wrapping_sub(before[0]), 2);
        for i in 1..=8 { assert_eq!(after[i].wrapping_sub(before[i]), 1, "counter {i}"); }
        assert_eq!(&after[9..], &before[9..]);
    }
}
