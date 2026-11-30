//! Bind an audio decision to the receiver setup that supplied its measurements.
use crate::chip::RxSetup;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Context {
    pub slot: u8,
    pub setup: RxSetup,
    pub limits: Option<(u16, u16)>,
}

pub fn unchanged(before: Option<Context>, now: Option<Context>) -> bool {
    now.is_some() && before == now
}

/// A scan can retune a chip after its squelch was read, within the same tick. Its old tone/squelch
/// decision cannot open the new frequency. Monitor deliberately bypasses the receive qualification.
pub fn audio_chip(slot: Option<u8>, monitor: bool, matched: [bool; 2], before: [Option<Context>; 2], now: [Option<Context>; 2]) -> Option<u8> {
    let slot = slot?;
    (0..2).find(|&n| now[n].is_some_and(|c| c.slot == slot)
        && (monitor || matched[n] && unchanged(before[n], now[n]))).map(|n| n as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferrite_core::softsq::{Limits, SoftSq};

    const CONTEXT: Context = Context { slot: 0, setup: RxSetup {
        freq: 14_652_000, narrow: false, am: true, rx_tone: 0, rx_tail: false, data: false,
    }, limits: Some((0x5955, 0x2827)) };

    #[test]
    fn a_qualified_carrier_cannot_open_the_next_scan_frequency() {
        let mut sq = SoftSq::DEFAULT;
        let limits = Limits::from_regs(CONTEXT.limits.unwrap());
        let mut matched = sq.step(&limits, 128, 10, true, 0);
        let old = [Some(CONTEXT), None];
        assert_eq!(audio_chip(Some(0), false, [matched, false], old, old), Some(0));
        let next = [Some(Context { setup: RxSetup { freq: 14_700_000, ..CONTEXT.setup }, ..CONTEXT }), None];
        assert_eq!(audio_chip(Some(0), false, [matched, false], old, next), None,
            "the scanner's old positive reading belongs to the previous frequency");
        sq = SoftSq::DEFAULT;
        matched = sq.step(&limits, 4, 120, true, 0);
        assert_eq!(audio_chip(Some(0), false, [matched, false], next, next), None);
        matched = sq.step(&limits, 128, 10, true, 10);
        assert_eq!(audio_chip(Some(0), false, [matched, false], next, next), Some(0));
    }

    #[test]
    fn same_frequency_different_demod_tone_or_thresholds_needs_its_own_reading() {
        let old = [Some(CONTEXT), None];
        for next in [
            Context { setup: RxSetup { am: false, ..CONTEXT.setup }, ..CONTEXT },
            Context { setup: RxSetup { rx_tone: 885, ..CONTEXT.setup }, ..CONTEXT },
            Context { limits: Some((0x635F, 0x2827)), ..CONTEXT },
        ] {
            assert_eq!(audio_chip(Some(0), false, [true, false], old, [Some(next), None]), None);
        }
    }

    #[test]
    fn monitor_bypasses_squelch_but_needs_a_receiver_on_the_requested_slot() {
        let next = [None, Some(Context { slot: 1, ..CONTEXT })];
        assert_eq!(audio_chip(Some(1), true, [false; 2], [None; 2], next), Some(1));
        assert_eq!(audio_chip(Some(0), true, [true; 2], [None; 2], next), None);
        assert_eq!(audio_chip(Some(0), true, [true; 2], [None; 2], [None; 2]), None);
    }
}
