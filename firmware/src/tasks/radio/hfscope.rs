//! Muted SI4732 survey inside resident HF mode. No power cycling or patch upload between points.

use super::*;
use ferrite_core::msg::{HfScopeCfg, HfScopeLive};
use ferrite_radio::hfscope::{self, Event, Receiver, Run};

struct SiSurvey<'a> {
    si: &'a mut Si4732<SiBus>,
    mode: u8,
    freq: Freq10,
    offset: i16,
}

impl Receiver for SiSurvey<'_> {
    type Error = si4732::Error;
    fn tune(&mut self, freq: Freq10) -> Result<(), Self::Error> {
        self.freq = freq;
        let (khz, usb, _) = ferrite_core::ssb::tune(freq, self.mode == 3, self.mode == 5);
        self.si.tune_start(if self.mode == 2 { (freq / 100) as u16 } else { khz },
            if usb { Sideband::Usb } else { Sideband::Lsb }, &mut BusyDelay)
    }
    fn complete(&mut self) -> Result<bool, Self::Error> {
        if self.si.tune_poll(&mut BusyDelay)?.is_none() { return Ok(false); }
        if self.mode != 2 {
            self.si.bfo(ferrite_core::ssb::manual_bfo(self.freq, self.mode == 3, self.mode == 5, self.offset), &mut BusyDelay)?;
        }
        Ok(true)
    }
    fn level(&mut self) -> Result<u8, Self::Error> {
        let q = self.si.rsq(&mut BusyDelay)?;
        // Same estimated front-end correction as the HF meter; zero is reserved for missing points.
        Ok((q.rssi as i16 - 107 - 20 + 160).clamp(1, 255) as u8)
    }
}

impl Radio {
    pub(super) fn hf_scope_config(&mut self, cfg: HfScopeCfg) {
        self.hf_scope_cfg = cfg.normalised();
    }

    pub(super) fn hf_scope(&mut self, centre: Freq10, on: bool) {
        let now = now_ms() as u32;
        let Some(h) = self.hf.filter(|h| h.si) else {
            self.live.hf_scope.failed = on;
            return;
        };
        if !on {
            if let Some(sc) = &mut self.hf_scope {
                sc.listen(h.freq, true, now);
                self.hf_scope_muted = true;
                if self.si.mute(true, &mut BusyDelay).is_err() { sc.fail(); speaker(false); }
            }
            return;
        }
        self.seek_cancel();
        if !hfscope::span_supported(centre, self.hf_scope_cfg, h.mode) || self.si.mode().is_none() {
            self.live.hf_scope.failed = true;
            return;
        }
        if self.si.mute(true, &mut BusyDelay).is_err() {
            self.hf_scope_muted = true;
            if let Some(sc) = &mut self.hf_scope { sc.fail(); }
            speaker(false);
            self.live.hf_scope.failed = true;
            return;
        }
        self.ssb_at = None;
        self.hf_scope_muted = true;
        if let Some(sc) = &mut self.hf_scope {
            sc.recentre(centre, self.hf_scope_cfg, h.mode, now);
        } else {
            self.hf_scope = Run::new(centre, self.hf_scope_cfg, h.mode, now);
        }
        self.live.hf_scope = HfScopeLive::default();
        if let Some(sc) = &self.hf_scope { self.live.mode = sc.live(); }
    }

    pub(super) fn hf_scope_listen(&mut self, freq: Freq10) {
        let Some(h) = self.hf else { return };
        if freq != 0 && !hfscope::supported(freq, h.mode) {
            self.live.hf_scope.failed = true;
            return;
        }
        if let Some(sc) = &mut self.hf_scope {
            self.hf_scope_muted = true;
            sc.listen(freq, false, now_ms() as u32);
            if self.si.mute(true, &mut BusyDelay).is_err() { sc.fail(); speaker(false); }
        }
    }

    pub(super) fn hf_scope_tick(&mut self) {
        let Some(mut sc) = self.hf_scope.take() else { return };
        let Some(h) = self.hf.filter(|h| h.si) else { return };
        let target = sc.tuned();
        let event = sc.tick(now_ms() as u32, &mut SiSurvey { si: &mut self.si, mode: h.mode,
            freq: target, offset: self.si_opts.bfo });
        self.live.hf_scope = sc.progress();
        if event == Some(Event::Listening) {
            if self.si.mute(false, &mut BusyDelay).is_err() {
                self.live.hf_scope.failed = true;
                speaker(false);
                return;
            }
            self.hf_scope_muted = false;
            speaker(!self.muted);
        }
        if sc.returning && (sc.held() || sc.failed()) {
            if sc.failed() {
                self.hf_audio.finish(false, self.muted, speaker);
                self.live.mode = ModeLive::Hf { freq: h.freq, rssi: -127, snr: 0, si4732: true, loading: 255 };
            } else {
                if h.mode != 2 {
                    let (khz, usb, _) = ferrite_core::ssb::tune(h.freq, h.mode == 3, h.mode == 5);
                    self.ssb_at = Some((khz, usb));
                }
                self.live.hf_scope = HfScopeLive::default();
                self.hf_poll();
            }
            return;
        }
        self.live.mode = sc.live();
        self.hf_scope = Some(sc);
    }
}
