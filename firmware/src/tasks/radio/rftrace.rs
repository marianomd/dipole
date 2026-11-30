//! Optional readback of the final receiver audio controls. Never changes a receiver or its decision.
use super::*;
use core::sync::atomic::Ordering::Relaxed;
use ferrite_core::rfdiag::{self, Sample};

impl Radio {
    /// Route bits: RX slot mask 0..2; decoder chip mask 3..4; speaker request 5; PB8/PE4 inputs 6..7;
    /// monitor mask 8..10; path mute 11; broadcast heard 12; accessory 13; accessory route 14; mismatch 15.
    pub(super) fn trace_audio(&mut self, now: u32, audio: Option<u8>, chip: Option<u8>, decode: Option<u8>) {
        self.trace_controls(now, audio, chip, decode, None);
    }

    pub(super) fn trace_scope_audio(&mut self, now: u32, sc: &ScopeRun, heard: bool) {
        self.trace_controls(now, sc.home.filter(|_| heard), heard.then_some(sc.chip), heard.then_some(sc.chip),
            Some((sc.home.unwrap_or(255), sc.listen)));
    }

    fn trace_controls(&mut self, now: u32, audio: Option<u8>, chip: Option<u8>, decode: Option<u8>, scope: Option<(u8, u32)>) {
        let audio = audio.filter(|_| chip.is_some());
        let mut route = audio.filter(|&s| s < 3).map_or(0, |s| 1u16 << s)
            | decode.map_or(0, |n| 1 << (3 + n))
            | ((SPEAKER_ON.load(Relaxed) as u16) << 5)
            | ((AMP_EN[0].read() as u16) << 6) | ((AMP_EN[1].read() as u16) << 7)
            | (((self.monitor & 7) as u16) << 8) | ((self.muted as u16) << 11)
            | ((self.si_heard as u16) << 12)
            | (((crate::chan::ACCESSORY.load(Relaxed) & ferrite_core::acc::ON != 0) as u16) << 13)
            | ((ACC_ROUTE.read() as u16) << 14);
        let context = chip.and_then(|n| {
            if let Some((s, f)) = scope {
                let slot = if (s as usize) < SLOTS { self.rx_slot(s as usize) }
                    else { SlotRx { sq: self.slots[self.active as usize % SLOTS].sq, ..SlotRx::DEFAULT } };
                self.rx_set[n as usize].map(|rx| (n, s, f, SlotRx {
                    freq: f, am: rx.am, narrow: rx.narrow, rx_tone: rx.rx_tone, rx_tail: rx.rx_tail, ..slot
                }))
            } else {
                self.tuned[n as usize].filter(|&(s, _)| (s as usize) < SLOTS)
                    .map(|(s, f)| (n, s, f, self.rx_slot(s as usize)))
            }
        });
        let frequency = context.map_or(0, |c| c.2);
        let sql = context.map_or(0, |c| c.3.sq);
        let software = !ferrite_core::softsq::chip_decides();
        let mode = context.map_or(0, |c| u8::from(c.3.am)) | (u8::from(software) << 1) | (u8::from(scope.is_some()) << 2);
        let (old, at, old_freq, old_sql, old_mode) = self.rf_audio;
        let changed = (old & 0x7FFF, old_freq, old_sql, old_mode) != (route, frequency, sql, mode);
        if !changed && now.wrapping_sub(at) < 1000 { return; }
        let mut af = [u16::MAX; 2];
        for n in 0..2u8 {
            if self.tuned[n as usize].is_some() {
                af[n as usize] = self.chip(n).read(bk4829::reg::AF_OUT);
                let wanted = if decode == Some(n) { 1 } else { 0 };
                if (af[n as usize] >> 8) & 15 != wanted { route |= 1 << 15; }
            }
        }
        if (route >> 5 & 1) != (route >> 7 & 1) { route |= 1 << 15; }
        let mut p = Sample {
            at: now, freq: if frequency != 0 { frequency } else { old_freq },
            slot: audio.unwrap_or(255), chip: 255, noise: 127, route, af,
            kind: if changed || old != route { 1 } else { 2 },
            lost: crate::chan::RF_DIAG_LOST.load(Relaxed).min(u16::MAX as u32) as u16,
            mhz: crate::hal::clock::mhz() as u8, ..Sample::EMPTY
        };
        if let Some((n, s, f, rx)) = context {
            let expected = self.sq_regs[n as usize].unwrap_or((0, 0));
            let mut bk = self.chip(n);
            p.raw = bk.rssi();
            p.noise = bk.noise();
            p.flags = u8::from(bk.status().squelch_open) | (u8::from(rx.am) << 6)
                | (u8::from(software) << 7);
            let limits = (bk.read(0x78), bk.read(0x4F));
            (p.freq, p.slot, p.chip, p.sql, p.tone, p.limits) = (f, s, n, rx.sq, rx.rx_tone, limits);
            if limits.0 != expected.0 || (limits.1 ^ expected.1) & 0x7F7F != 0 { p.route |= 1 << 15; }
        }
        p.kind = if changed || old != p.route { 1 } else { 2 };
        if scope.is_some() { p.kind += 3; }
        rfdiag::audio(old, p.route);
        let final_route = p.route;
        if crate::chan::RF_DIAG.try_send(p).is_err() {
            crate::chan::RF_DIAG_LOST.fetch_add(1, Relaxed);
            rfdiag::count(rfdiag::QUEUE_LOST);
        }
        self.rf_audio = (final_route, now, frequency, sql, mode);
    }
}
