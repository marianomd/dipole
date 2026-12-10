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

/// Apply the shared audio-routing policy only to measurements from the receiver still tuned now.
/// Monitor bypasses qualification on its heard chip, including that chip's decoder route.
pub fn home(h: &ferrite_core::audioout::Home, before: [Option<Context>; 2], now: [Option<Context>; 2]) -> ferrite_core::audioout::Out {
    let fresh: [bool; 2] = core::array::from_fn(|n| unchanged(before[n], now[n]));
    let qualified = ferrite_core::audioout::Home {
        toned: core::array::from_fn(|n| h.toned[n] && fresh[n]),
        hold: h.hold.filter(|&n| fresh[n as usize]),
        aprs_arming: h.aprs_arming.filter(|&n| fresh[n as usize]),
        ..*h
    };
    ferrite_core::audioout::home(&qualified)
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
        freq: 14_652_000, narrow: false, am: true, rx_tone: 0, rx_tail: false, data: false, voice_off: 0,
    }, limits: Some((0x5955, 0x2827)) };

    #[test]
    fn shared_audio_routing_rejects_stale_voice_and_decoder_measurements() {
        let h = ferrite_core::audioout::Home {
            tuned: [Some(0), None], toned: [true; 2], watch_audio: Some(0), ..Default::default()
        };
        let before = [Some(CONTEXT), None];
        let after = [Some(Context { setup: RxSetup { freq: 14_700_000, ..CONTEXT.setup }, ..CONTEXT }), None];
        assert_eq!(home(&h, before, before), ferrite_core::audioout::Out { audio_chip: Some(0), decode_chip: Some(0) });
        assert_eq!(home(&h, before, after), ferrite_core::audioout::Out::default());
        let decoder = ferrite_core::audioout::Home { watch_audio: None, hold: Some(0), ..h };
        assert_eq!(home(&decoder, before, before).decode_chip, Some(0));
        assert_eq!(home(&decoder, before, after).decode_chip, None);
        let other = Context { slot: 1, ..CONTEXT };
        let both = ferrite_core::audioout::Home { tuned: [Some(0), Some(1)], hold: Some(1), ..h };
        let after = [after[0], Some(other)];
        let routed = home(&both, [before[0], Some(other)], after);
        assert_eq!(routed.audio_chip, None, "stale voice remains silent");
        assert_eq!(routed.decode_chip, Some(1), "a fresh decoder on the other chip still receives");
    }

    #[test]
    fn shared_audio_routing_keeps_monitor_independent_of_squelch() {
        let h = ferrite_core::audioout::Home {
            tuned: [Some(0), None], monitor: 1, ..Default::default()
        };
        assert_eq!(home(&h, [None; 2], [Some(CONTEXT), None]),
            ferrite_core::audioout::Out { audio_chip: Some(0), decode_chip: Some(0) });
        assert_eq!(home(&ferrite_core::audioout::Home { user_mute: 1, ..h }, [None; 2], [Some(CONTEXT), None]),
            ferrite_core::audioout::Out::default());
    }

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
