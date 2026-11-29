//! A bounded receiver-event ring, queried over the link. Readback does not change RF or reset the ring.
use ferrite_core::rfdiag::Sample;
use crate::term::cmd::Line;
use ufmt::uwrite;

const LEN: usize = 32;
pub(crate) struct Ring { entries: [Sample; LEN], pub total: u32, len: u8 }

impl Ring {
    pub const fn new() -> Self { Self { entries: [Sample::EMPTY; LEN], total: 0, len: 0 } }
    pub fn push(&mut self, sample: Sample) {
        self.total = self.total.wrapping_add(1);
        self.entries[self.total as usize % LEN] = sample;
        self.len = self.len.saturating_add(1).min(LEN as u8);
    }
    pub fn line(&self, end: u32, i: u16, out: &mut Line) -> bool {
        if i == 0 {
            let _ = uwrite!(out, "rfdiag end={} retained={} capacity={} volatile=1", end, self.len, LEN);
            return true;
        }
        let seq = end.wrapping_sub(i as u32 - 1);
        if i as usize > LEN || self.total.wrapping_sub(seq) >= self.len as u32 { return false; }
        let p = self.entries[seq as usize % LEN];
        let _ = uwrite!(out, "rf seq={} at={} freq10={} age_ms={} slot={} chip={} raw={} noise={} sql={} flags={} mhz={} ro={} rc={} no={} nc={} tone={} lost={}",
            seq, p.at, p.freq, p.age, p.slot, p.chip, p.raw, p.noise, p.sql, p.flags, p.mhz,
            p.limits.0 >> 8, p.limits.0 & 255, p.limits.1 & 127, (p.limits.1 >> 8) & 127, p.tone, p.lost);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frozen_sequence_readback_and_wrapping_ring_do_not_mutate_measurements() {
        let mut ring = Ring::new();
        for at in 1..=40 { ring.push(Sample { at, ..Sample::EMPTY }); }
        let end = ring.total;
        ring.push(Sample { at: 41, ..Sample::EMPTY });
        let mut line = Line::new();
        assert!(ring.line(end, 1, &mut line));
        assert!(line.as_bytes().starts_with(b"rf seq=40 at=40 "));
        assert_eq!(ring.total, 41);
        ring.total = u32::MAX;
        ring.push(Sample { at: 99, ..Sample::EMPTY });
        line.clear();
        assert!(ring.line(0, 1, &mut line));
        assert!(line.as_bytes().starts_with(b"rf seq=0 at=99 "));
    }
}
