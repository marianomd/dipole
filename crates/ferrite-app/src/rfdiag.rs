//! A bounded receiver-event ring, queried over the link. Readback does not change RF or reset the ring.
use ferrite_core::rfdiag::Sample;
use crate::term::cmd::Line;
use crate::data::{Event, Src};
use ferrite_ui::text::Buf;
use ufmt::uwrite;

const LEN: usize = 32;
pub(crate) struct Ring {
    entries: [Sample; LEN], pub total: u32, len: u8,
    latest: [Option<Sample>; 3], persisted_hold: u32,
}

impl Ring {
    pub const fn new() -> Self { Self { entries: [Sample::EMPTY; LEN], total: 0, len: 0, latest: [None; 3], persisted_hold: 0 } }
    /// Keep admitted/audio edges apart from quiet polls. Return whether the optional SPI recorder should append.
    pub fn push(&mut self, sample: Sample) -> bool {
        let i = if matches!(sample.kind, 0 | 6..=9) { (sample.chip as usize).min(1) } else { 2 };
        let before = self.latest[i];
        self.latest[i] = Some(sample);
        let important = matches!(sample.kind, 1 | 4 | 9) || matches!(sample.kind, 0 | 6..=8) && {
            let old = before.unwrap_or(Sample::EMPTY);
            (old.flags ^ sample.flags) & 12 != 0 || sample.flags & 12 != 0
                && (old.freq, old.slot, old.sql, old.flags & 192) != (sample.freq, sample.slot, sample.sql, sample.flags & 192)
        };
        if important {
            self.total = self.total.wrapping_add(1);
            self.entries[self.total as usize % LEN] = sample;
            self.len = self.len.saturating_add(1).min(LEN as u8);
        }
        let hold = matches!(sample.kind, 2 | 5) && sample.route & (7 | 128 | 0x8000) != 0
            && sample.at.wrapping_sub(self.persisted_hold) >= 5000;
        if important || hold { self.persisted_hold = sample.at; }
        important || hold
    }
    pub fn line(&self, end: u32, i: u16, out: &mut Line) -> bool {
        if i == 0 {
            let _ = uwrite!(out, "rfdiag end={} retained={} capacity={} persist={}", end, self.len, LEN,
                ferrite_core::rfdiag::PERSIST.load(core::sync::atomic::Ordering::Relaxed) as u8);
            let _ = uwrite!(out, " base_poll_ms={}", ferrite_core::rfdiag::POLL_MS.load(core::sync::atomic::Ordering::Relaxed));
            return true;
        }
        if i > self.len as u16 {
            let j = (i - self.len as u16 - 1) as usize;
            if let Some(p) = self.latest.iter().flatten().nth(j) {
                let _ = uwrite!(out, "rf latest={} ", p.kind);
                sample_line(out, p);
                return true;
            }
            match j.saturating_sub(self.latest.iter().flatten().count()) {
                0 => {
                    let c = ferrite_core::rfdiag::counts();
                    let _ = uwrite!(out, "rf counters reads={} chip={} det={} admit={} cand={} route={} spk_req={} spk_pin={} mismatch={} spi_lost={} queue_lost={}",
                        c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7], c[8], c[9], c[10]);
                }
                1 => {
                    let c = ferrite_core::rfdiag::fast_counts();
                    let _ = uwrite!(out, "rf fast probes={} quiet={} rssi={} carrier={} pending={} settle={} unknown={} sql0={}",
                        c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]);
                }
                2 => {
                    let c = ferrite_core::rfdiag::fast_counts();
                    let _ = uwrite!(out, "rf steps short={} full={} ms={} max_ms={} reacquire={} cache_wait={} extend={} at_ms={}",
                        c[8], c[9], c[10], c[11], c[12], c[13], c[14], c[15]);
                }
                _ => return false,
            }
            return true;
        }
        let seq = end.wrapping_sub(i as u32 - 1);
        if i as usize > LEN || self.total.wrapping_sub(seq) >= self.len as u32 { return false; }
        let p = self.entries[seq as usize % LEN];
        let _ = uwrite!(out, "rf seq={} ", seq);
        sample_line(out, &p);
        true
    }
}

fn sample_line(out: &mut Line, p: &Sample) {
    if matches!(p.kind, 7..=9) {
        let _ = uwrite!(out, "at={} freq10={} age_ms={} slot={} chip={} raw={} noise={} sql={} flags={} kind={} base={} ro={} rc={} no={} nc={} ceiling={} confidence={} lost={}",
            p.at, p.freq, p.age, p.slot, p.chip, p.raw, p.noise, p.sql, p.flags, p.kind,
            p.route, p.af[0], p.af[1], p.limits.1 & 127, p.limits.1 >> 8,
            p.limits.0 & 127, p.limits.0 >> 8, p.lost);
        return;
    }
    let _ = uwrite!(out, "at={} freq10={} age_ms={} slot={} chip={} raw={} noise={} sql={} flags={} mhz={} ro={} rc={} no={} nc={} tone={} lost={} kind={} route={} af0={} af1={}",
        p.at, p.freq, p.age, p.slot, p.chip, p.raw, p.noise, p.sql, p.flags, p.mhz,
        p.limits.0 >> 8, p.limits.0 & 255, p.limits.1 & 127, (p.limits.1 >> 8) & 127, p.tone, p.lost, p.kind, p.route, p.af[0], p.af[1]);
}

pub(crate) fn event(p: Sample) -> Event {
    let (mut name, mut text) = (Buf::<20>::new(), Buf::<64>::new());
    let lost = ferrite_core::rfdiag::counts()[ferrite_core::rfdiag::STORE_LOST].min(u16::MAX as u32);
    if p.kind == 3 {
        name.set(b"RF boot");
        let _ = uwrite!(text, "{} {} receiver trace", ferrite_core::VERSION, ferrite_core::build());
    } else if matches!(p.kind, 7..=9) {
        name.set(if p.kind == 9 { b"RF base learned" } else { b"RF adaptive gate" });
        let _ = uwrite!(text, "f={} b={} r={}/{} n={}/{} c={} q={} d={}/{}", p.flags, p.route,
            p.af[0], p.af[1], p.limits.1 & 127, p.limits.1 >> 8, p.limits.0 & 127,
            p.limits.0 >> 8, p.lost, lost);
    } else if matches!(p.kind, 0 | 6) {
        if p.kind == 6 { let _ = uwrite!(name, "RF scope gate c{}", p.chip); }
        else { let _ = uwrite!(name, "RF gate c{}", p.chip); }
        let _ = uwrite!(text, "f={} r={}/{} n={}/{} a={} t={} d={}/{}", p.flags, p.limits.0 >> 8, p.limits.0 & 255,
            p.limits.1 & 127, (p.limits.1 >> 8) & 127, p.age, p.tone, p.lost, lost);
    } else {
        name.set(match p.kind { 1 => b"RF audio", 4 => b"RF scope", 5 => b"RF scope hold", _ => b"RF hold" });
        let _ = uwrite!(text, "f={} g={} af={}/{} r={}/{} n={}/{} d={}/{}", p.flags, p.route, p.af[0], p.af[1],
            p.limits.0 >> 8, p.limits.0 & 255, p.limits.1 & 127, (p.limits.1 >> 8) & 127, p.lost, lost);
    }
    Event { part: 0, src: Src::Rf, ago_s: 0, freq: p.freq, slot: p.slot, unread: false, id: p.at,
        x: p.raw, y: (p.noise as u16) << 8 | p.sql as u16, pos: None, name, text }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_diagnostics_follow_existing_readback_without_changing_the_ring() {
        let ring = Ring::new();
        let mut line = Line::new();
        for (i, prefix) in [(1, b"rf counters ".as_slice()), (2, b"rf fast ".as_slice()), (3, b"rf steps ".as_slice())] {
            line.clear();
            assert!(ring.line(0, i, &mut line));
            assert!(line.as_bytes().starts_with(prefix));
        }
        line.clear();
        assert!(!ring.line(0, 4, &mut line));
        assert_eq!(ring.total, 0);
    }
    #[test]
    fn frozen_sequence_readback_and_wrapping_ring_do_not_mutate_measurements() {
        let mut ring = Ring::new();
        for at in 1..=40 { ring.push(Sample { at, flags: if at % 2 == 1 { 4 } else { 0 }, ..Sample::EMPTY }); }
        let end = ring.total;
        ring.push(Sample { at: 41, flags: 4, ..Sample::EMPTY });
        let mut line = Line::new();
        assert!(ring.line(end, 1, &mut line));
        assert!(line.as_bytes().starts_with(b"rf seq=40 at=40 "));
        assert_eq!(ring.total, 41);
        ring.total = u32::MAX;
        ring.push(Sample { at: 99, flags: 0, ..Sample::EMPTY });
        line.clear();
        assert!(ring.line(0, 1, &mut line));
        assert!(line.as_bytes().starts_with(b"rf seq=0 at=99 "));
    }

    #[test]
    fn quiet_readings_do_not_evict_audio_edges_and_only_open_holds_are_persisted() {
        let mut ring = Ring::new();
        assert!(ring.push(Sample { at: 1, flags: 12, ..Sample::EMPTY }));
        assert!(ring.push(Sample { at: 2, ..Sample::EMPTY }));
        for at in 3..=1000 { assert!(!ring.push(Sample { at, flags: 224, ..Sample::EMPTY })); }
        assert_eq!(ring.total, 2);
        let mut line = Line::new();
        assert!(ring.line(2, 2, &mut line));
        assert!(line.as_bytes().starts_with(b"rf seq=1 at=1 "));
        assert!(!ring.push(Sample { at: 6000, kind: 2, ..Sample::EMPTY }));
        assert!(ring.push(Sample { at: 7000, kind: 2, route: 128, ..Sample::EMPTY }));
        assert!(!ring.push(Sample { at: 8000, kind: 2, route: 128, ..Sample::EMPTY }));
        assert_eq!(ring.total, 2);
    }

    #[test]
    fn large_trace_values_keep_the_register_readbacks_and_loss_fields() {
        let p = Sample { at: u32::MAX, freq: u32::MAX, raw: u16::MAX, age: u16::MAX,
            limits: (u16::MAX, u16::MAX), lost: u16::MAX, tone: u16::MAX, slot: 255,
            chip: 1, noise: 255, sql: 255, flags: 255, mhz: 255, kind: 1,
            route: u16::MAX, af: [u16::MAX; 2] };
        let e = event(p);
        assert!(e.text.as_bytes().ends_with(b"d=65535/0"));
        let mut ring = Ring::new();
        assert!(ring.push(p));
        let mut line = Line::new();
        assert!(ring.line(ring.total, 1, &mut line));
        assert!(line.as_bytes().ends_with(b"af1=65535"));
    }

    #[test]
    fn scope_controls_are_recorded_separately_from_regular_receive() {
        let mut ring = Ring::new();
        assert!(ring.push(Sample { at: 10, kind: 4, route: 160, ..Sample::EMPTY }));
        assert_eq!(event(Sample { kind: 4, ..Sample::EMPTY }).name.as_bytes(), b"RF scope");
        assert!(!ring.push(Sample { at: 1000, kind: 5, route: 160, ..Sample::EMPTY }));
        assert!(ring.push(Sample { at: 5010, kind: 5, route: 160, ..Sample::EMPTY }));
        assert!(ring.push(Sample { at: 5020, kind: 4, ..Sample::EMPTY }));
        assert_eq!(ring.total, 2);
    }
}
