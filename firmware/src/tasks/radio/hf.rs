//! HF mode on the SI4732.

use super::*;
use ferrite_core::msg::HfSeekState;

/// Progress updates need the full tune status; 10Hz is enough for the display without flooding I2C.
const HF_SEEK_POLL_MS: u32 = 100;
/// Named static keeps the range in fast flash: the interrupt-driven Radio task reads it for every update.
static HF_SEEK_RANGE: core::ops::RangeInclusive<u16> = 150..=18_000;
/// Bench-only RAM trace, readable with `mem32`: total records, then 16 slots of (Freq10, start_ms, end_ms).
/// The counter publishes complete records. These times describe commands, not AGC/audio settling.
#[cfg(feature = "bench")]
#[no_mangle]
pub static HF_TUNE_TRACE: [core::sync::atomic::AtomicU32; 49] = [const { core::sync::atomic::AtomicU32::new(0) }; 49];

#[cfg(feature = "bench")]
fn trace_tune(freq: Freq10, start: u32, end: u32) {
    use core::sync::atomic::Ordering::{Relaxed, Release};
    let n = HF_TUNE_TRACE[0].load(Relaxed);
    let at = 1 + (n as usize % 16) * 3;
    HF_TUNE_TRACE[at].store(freq, Relaxed);
    HF_TUNE_TRACE[at + 1].store(start, Relaxed);
    HF_TUNE_TRACE[at + 2].store(end, Relaxed);
    HF_TUNE_TRACE[0].store(n.wrapping_add(1), Release);
}
/// HF-15.1: the board's front end (an LNA before the SI4732's AM input) gain, estimated at 20 dB: the chip reads
/// 13-33 dBuV of indoor noise on the whip, which a receiver measured at the antenna shows as about S2-S5.
const SI_FRONT_DB: i16 = 20;
/// HF mode's modes as the UI sends them (`screens::hf`): USB, LSB, CW.
const MODE_USB: u8 = 3;
const MODE_LSB: u8 = 4;
const MODE_CW: u8 = 5;

/// A read of the SPI parts' range (`store::part_read`), tried again while the store writer has the chip, for up
/// to half a second.
async fn part_read_wait(addr: u32, buf: &mut [u8]) -> Result<(), si4732::Error> {
    for _ in 0..500 {
        if crate::store::part_read(addr, buf) {
            return Ok(());
        }
        Timer::after_millis(1).await;
    }
    Err(si4732::Error::Timeout)
}

impl Radio {
    /// HF mode on, retuned or off (HF-3, HF-4, HF-10, HF-11): the SI4732 below 18 MHz, and in USB, LSB and CW up to
    /// 30 MHz (HF-10.1); chip 1 through the energised relay from 18 MHz otherwise. Watch, scan and the other chip pause meanwhile (HF-8).
    pub(super) async fn hf(&mut self, freq: Freq10, mode: u8, on: bool) {
        let scope = self.hf_scope.take();
        let scope_muted = self.hf_scope_muted;
        self.live.hf_scope = Default::default();
        if on && scope.is_some_and(|sc| sc.awaiting_tune()) {
            let t0 = now_ms();
            while self.si.tune_poll(&mut BusyDelay).ok().flatten().is_none() {
                if now_ms() - t0 >= SI_TUNE_MAX_MS { break; }
                Timer::after_millis(10).await;
            }
        }
        self.seek_cancel(); // HF-31: a retune or off ends a seek
        if !on {
            self.hf_scope_muted = false;
            self.hf_audio.invalidate();
            // PWR-23.5, HF-19: the SI4732 powered down (and held in reset) on leaving, when HF's last tune was on it
            // or whenever it is up in SSB, so the next sideband streams the patch again
            let last_si = self.hf.take().is_some_and(|h| h.si);
            let down = radio_chip::hf_off_powers_down(last_si, self.si_up());
            if down {
                let _ = self.broadcast(BroadcastCmd::Off).await;
            }
            self.tuned = [None; 2];
            self.live.mode = ModeLive::Off;
            let f = self.slots[self.active as usize].freq;
            let mut s = Steps::default();
            let _ = self.path.rx(Rx::Bk(Sel::rx(f)), Cause::HfReceiver, now_ms() as u32, &mut s);
            self.run(&s).await;
            log(b"hf off, si4732 powered down ", down as u32); // PWR-23.5
            return;
        }
        #[cfg(feature = "bench")]
        let trace_start = now_ms() as u32;
        // HF-10.1 (decision 446): SSB and CW stay on the SI4732 to 30 MHz (chip 1 has no SSB), an experiment past 18
        let si = freq < mhz(18) || matches!(mode, MODE_USB | MODE_LSB | MODE_CW) && freq < mhz(30);
        let was = self.hf.replace(HfOn { freq, mode, si });
        if si && matches!(mode, MODE_USB | MODE_LSB | MODE_CW) && !self.si.patched() {
            // HF-3, HF-19: a load is coming (the power-up, the patch, the crystal's wait): its progress at 0 now, so
            // the screen shows the load through the power-up, not the tuned screen until the first records go
            self.live.mode = ModeLive::Hf { freq, rssi: -127, snr: 0, si4732: true, loading: 0 };
            LIVE.sender().send(self.live);
        }
        for n in 0..2u8 {
            if !(n == 1 && !si) {
                self.tune_chip(n, None).await;
            }
        }
        let up = match self.si.mode() {
            Some(SiMode::Am) => radio_chip::SiUp::Am,
            Some(SiMode::Ssb) => radio_chip::SiUp::Ssb,
            _ => radio_chip::SiUp::Other,
        };
        let continuous = radio_chip::hf_keeps_speaker(si, was.is_some_and(|h| h.si && h.mode == mode), up,
            matches!(mode, MODE_USB | MODE_LSB | MODE_CW))
            && self.path.rx_now() == Rx::Si && self.path.keyed().is_none();
        self.hf_audio.begin(mode, continuous, speaker);
        let mut s = Steps::default();
        let rx = if si { Rx::Si } else { Rx::Bk(Sel::rx(freq)) };
        let _ = self.path.rx(rx, Cause::HfReceiver, now_ms() as u32, &mut s);
        self.run(&s).await;
        if si && matches!(mode, MODE_USB | MODE_LSB | MODE_CW) {
            // HF-19: SSB and CW with the patch (the UI offers them only with one stored, HF-20)
            let ok = self.si_ssb(freq, mode).await;
            log(if ok.is_ok() { b"hf si ssb ok, khz " } else { b"hf si ssb FAILED, khz " }, freq / 100);
            self.hf_audio.finish(ok.is_ok(), self.muted, speaker);
        } else if si {
            self.ssb_at = None;
            let khz = (freq / 100) as u16;
            let ok = self.broadcast(BroadcastCmd::Am(khz)).await.is_ok();
            log(if ok { b"hf si am ok, khz " } else { b"hf si FAILED, khz " }, khz as u32);
            self.hf_audio.finish(ok, self.muted, speaker);
        } else {
            if was.is_some_and(|h| h.si) {
                let _ = self.broadcast(BroadcastCmd::Off).await;
            }
            self.tune_chip(1, Some((HF_SLOT, freq))).await;
            self.chip(1).af_out(AfOut::Normal);
            self.hf_audio.finish(true, self.muted, speaker);
        }
        log(b"hf khz ", freq / 100);
        if scope_muted && si {
            self.hf_scope_muted = self.si.mute(false, &mut BusyDelay).is_err();
            if self.hf_scope_muted { speaker(false); }
        }
        self.hf_poll();
        #[cfg(feature = "bench")]
        trace_tune(freq, trace_start, now_ms() as u32);
    }

    /// What the SI4732 is up in (HF-36, HF-19).
    fn si_up(&self) -> radio_chip::SiUp {
        match self.si.mode() {
            Some(SiMode::Am) => radio_chip::SiUp::Am,
            Some(SiMode::Ssb) => radio_chip::SiUp::Ssb,
            _ => radio_chip::SiUp::Other,
        }
    }

    /// HF-19: the SI4732 in SSB (USB, LSB; CW as USB [`ferrite_core::ssb::CW_PITCH_HZ`] low): powered up with the
    /// patch and the patch streamed in when it isn't in SSB yet (HF-3's progress), then tuned to its 28 kHz grid
    /// point with the rest on the BFO (HF-19.1); a move that keeps the grid point and sideband only sets the BFO.
    async fn si_ssb(&mut self, freq: Freq10, mode: u8) -> Result<(), si4732::Error> {
        let d = &mut BusyDelay;
        let (khz, usb, bfo) = ferrite_core::ssb::tune_with_offset(freq, mode == MODE_USB, mode == MODE_CW, self.si_opts.bfo);
        if !self.si.patched() {
            self.ssb_at = None;
            // A failed checksum/transfer needs a physical reset, never a continuation from the failed record.
            for fast in [true, false] {
                let result = self.ssb_start(freq, fast).await;
                if result.is_ok() { break; }
                self.si.reset_state();
                SI_RST.write(false);
                if !fast { return result; }
                log(b"hf ssb safe retry ", 1);
            }
        }
        if self.ssb_at != Some((khz, usb)) {
            self.si.tune_start(khz, if usb { Sideband::Usb } else { Sideband::Lsb }, d)?;
            let t0 = now_ms();
            while self.si.tune_poll(d)?.is_none() {
                if now_ms() - t0 > SI_TUNE_MAX_MS {
                    return Err(si4732::Error::Timeout);
                }
                Timer::after_millis(10).await;
            }
            self.ssb_at = Some((khz, usb));
            // HF-19.1: the gain again after a retune, as the ATS Mini's firmware does (ferrite#368)
            self.si.agc(SiOpts::agc_index(self.si_opts.am_agc, 37), d)?;
        }
        self.si.bfo(bfo, d)
    }

    /// Fresh SSB power-up and a complete upload. Both attempts use the installed, boot-validated patch.
    async fn ssb_start(&mut self, freq: Freq10, fast: bool) -> Result<(), si4732::Error> {
        let d = &mut BusyDelay;
        crate::chan::SSB_UI_FRAME.reset();
        self.live.mode = ModeLive::Hf { freq, rssi: -127, snr: 0, si4732: true, loading: 0 };
        LIVE.sender().send(self.live);
        if self.si.mode().is_some() {
            let _ = self.si.power_down(d); // the physical reset below also recovers a non-responsive mode
        }
        self.si.reset_state();
        si_input(SiMode::Ssb);
        SI_RST.write(false);
        Timer::after_millis(10).await;
        SI_RST.write(true);
        Timer::after_millis(10).await;
        self.si.power_up_start(SiMode::Ssb)?;
        let t0 = now_ms();
        while !self.si.ready()? {
            if now_ms() - t0 > SI_TUNE_MAX_MS {
                return Err(si4732::Error::Timeout);
            }
            Timer::after_millis(5).await;
        }
        // Overlap the crystal's settling time with drawing the loading frame and uploading the patch.
        let up = now_ms();
        // UI runs below this executor. Let the complete HF frame and any shortcut popup finish before
        // the upload occupies this executor. The signal usually arrives immediately; the bound also
        // allows a cold full-screen draw at the idle clock, and prevents a missing UI from blocking HF.
        let _ = embassy_time::with_timeout(
            embassy_time::Duration::from_millis(1000), crate::chan::SSB_UI_FRAME.wait(),
        ).await;
        self.ssb_patch(freq, fast).await?;
        self.si.patch_done();
        let settled = up + 550;
        if now_ms() < settled {
            self.sound_wait((settled - now_ms()) * 1_000).await;
        }
        self.si.volume(SI_VOLUME, d)?;
        si_apply(&mut self.si, self.si_opts)
    }

    /// HF-3, HF-19: the stored patch (SPI, `layout::SSB_PATCH`, checked at boot) to the chip, 8 bytes a record,
    /// read in 64-byte pieces; the progress goes to the screen as it goes ([`ModeLive::Hf`]'s `loading`).
    async fn ssb_patch(&mut self, freq: Freq10, fast: bool) -> Result<(), si4732::Error> {
        use ferrite_core::{layout::SSB_PATCH, ssb};
        let mut h = [0u8; ssb::HEADER];
        part_read_wait(SSB_PATCH.start, &mut h).await?;
        let p = ssb::stored(&h).ok_or(si4732::Error::Rejected)?;
        let at = SSB_PATCH.start + ssb::HEADER as u32;
        let mut buf = [0u8; 64];
        let live = LIVE.sender();
        let t0 = now_ms();
        // The fast profile meets the 400 kHz / 1.3 us low limits and actively drives transmitted high bits.
        // The fallback retains the previous 3 us, pull-up-based profile. Restore ordinary timing on every exit.
        use crate::hal::i2c::Timing;
        let timing = if fast { Timing::PatchFast } else { Timing::PatchSafe };
        let slow = self.si.bus_mut().0.set_timing(timing);
        let yield_bytes = if fast { 1024 } else { 256 };
        log(b"hf ssb patch fast ", fast as u32);
        let r = async {
                for off in (0..p.len).step_by(buf.len()) {
                let n = (p.len - off).min(buf.len() as u32) as usize;
                part_read_wait(at + off, &mut buf[..n]).await?;
                if off == 0 && buf[0] != 0x15 {
                    return Err(si4732::Error::Rejected); // not a patch's first record (ssb::records_ok)
                }
                for r in buf[..n].as_chunks::<8>().0 {
                    self.si.patch_record(r, &mut BusyDelay)?;
                }
                // Bound uninterrupted fast uploads to 128 records; the slower retry retains 32-record turns.
                if off % yield_bytes == 0 {
                    if off % 1024 == 0 {
                        let loading = (off as u64 * 100 / p.len as u64) as u8;
                        self.live.mode = ModeLive::Hf { freq, rssi: -127, snr: 0, si4732: true, loading };
                        live.send(self.live);
                    }
                    Timer::after_millis(1).await;
                }
            }
            Ok(())
        }
        .await;
        self.si.bus_mut().0.set_timing(slow);
        log(b"hf ssb patch ms ", (now_ms() - t0) as u32);
        r
    }

    pub(super) fn hf_poll(&mut self) {
        let Some(h) = self.hf else { return };
        if self.hf_scope_muted && self.hf_scope.is_none() {
            self.live.mode = ModeLive::Hf { freq: h.freq, rssi: -127, snr: 0, si4732: h.si, loading: 255 };
            return;
        }
        let (rssi, snr) = if h.si {
            match self.si.rsq(&mut BusyDelay) {
                Ok(q) => (q.rssi as i16 - 107 - SI_FRONT_DB, q.snr), // HF-15.1: dBuV at the chip to dBm at the antenna
                Err(_) => (-127, 0),
            }
        } else {
            (self.chip(1).rssi_dbm(), 0)
        };
        self.live.mode = ModeLive::Hf { freq: h.freq, rssi, snr, si4732: h.si, loading: 255 };
        // The cable log (TERM-28): the HF receiver's level once a second.
        static LOGGED: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
        let now = now_ms() as u32;
        if now.wrapping_sub(LOGGED.load(core::sync::atomic::Ordering::Relaxed)) >= 1000 {
            LOGGED.store(now, core::sync::atomic::Ordering::Relaxed);
            log(b"hf rssi -dbm ", (-(rssi as i32)).max(0) as u32);
            log(b"hf snr db ", snr as u32);
        }
    }

    /// HF-31: the SI4732's own seek from where it is (AM, below 18 MHz), started here and polled by the tick
    /// ([`Radio::seek_poll`]): the task keeps taking commands meanwhile (MODE-7), and the frequency it stops on is
    /// kept. A seek already running is cancelled first. The UI supplies its band and channel raster; it stops
    /// at the band edge rather than wrapping round.
    pub(super) fn hf_seek(&mut self, up: bool, lo: u16, hi: u16, spacing: u8) {
        self.seek_cancel();
        self.live.hf_seek.generation = self.live.hf_seek.generation.wrapping_add(1);
        self.live.hf_seek.state = HfSeekState::Failed;
        if self.hf.is_none_or(|h| !h.si || h.mode != 2)
            || lo < 150 || hi > 18_000 || lo > hi || !matches!(spacing, 1 | 5 | 9 | 10) {
            return;
        }
        let d = &mut BusyDelay;
        if self.si.am_seek_band(lo, hi, d)
            .and_then(|_| self.si.set_property(si4732::prop::AM_SEEK_FREQ_SPACING, spacing as u16, d))
            .and_then(|_| self.si.am_seek_start(up, false, lo >= 1800, d))
            .is_err()
        {
            return;
        }
        let now = now_ms() as u32;
        self.live.hf_seek.state = if up { HfSeekState::Up } else { HfSeekState::Down };
        self.seek = Some(SiSeek { hf: true, t0: now, poll_at: now.wrapping_add(HF_SEEK_POLL_MS) });
        log(b"hf seek start, up ", up as u32);
    }

    /// FM broadcast's seek (BCR-18), the same way: started here, polled by the tick.
    pub(super) async fn bcast_seek(&mut self, up: bool) {
        self.seek_cancel();
        if self.hf.is_some() || self.broadcast(BroadcastCmd::Seek { up }).await.is_err() {
            return log(b"si FAILED, cmd ", 3);
        }
        let now = now_ms() as u32;
        self.seek = Some(SiSeek { hf: false, t0: now, poll_at: now.wrapping_add(SEEK_POLL_MS) });
    }

    /// A seek running is stopped where it is (FM_TUNE_STATUS with CANCEL): any HF or broadcast command, a new seek,
    /// power off.
    pub(super) fn seek_cancel(&mut self) {
        if let Some(sk) = self.seek.take().filter(|_| self.si.mode().is_some()) {
            let result = self.si.seek_cancel(&mut BusyDelay);
            if sk.hf {
                self.live.hf_seek.state = if result.is_ok() { HfSeekState::Cancelled } else { HfSeekState::Failed };
                if let Ok(t) = result { self.hf_seek_tuned(t, false); }
            }
            log(b"si seek cancelled", 0);
        }
    }

    fn hf_seek_tuned(&mut self, t: si4732::Tune, settled: bool) {
        let Some(h) = self.hf.filter(|h| h.si) else { return };
        if !HF_SEEK_RANGE.contains(&t.freq) { return; }
        let freq = t.freq as Freq10 * 100;
        self.hf = Some(HfOn { freq, ..h });
        self.live.mode = ModeLive::Hf { freq,
            rssi: if settled { t.rssi as i16 - 107 - SI_FRONT_DB } else { -127 },
            snr: if settled { t.snr } else { 0 }, si4732: true, loading: 255 };
    }

    /// The tick's turn for a seek (every [`SEEK_POLL_MS`]): done, it is kept as HF mode's frequency or the
    /// broadcast's station; with nothing found in [`SEEK_MAX_MS`] it is cancelled where it got to.
    pub(super) fn seek_poll(&mut self) {
        let Some(sk) = self.seek else { return };
        let now = now_ms() as u32;
        if now.wrapping_sub(sk.poll_at) > u32::MAX / 2 {
            return; // not due
        }
        let d = &mut BusyDelay;
        if sk.hf {
            if now.wrapping_sub(sk.t0) >= SEEK_MAX_MS {
                if let Ok(t) = self.si.seek_cancel(d) { self.hf_seek_tuned(t, false); }
                self.seek = None;
                self.live.hf_seek.state = HfSeekState::TimedOut;
                return;
            }
            match self.si.seek_status(d) {
                Ok(s) => {
                    self.hf_seek_tuned(s.tune, s.complete);
                    if s.complete {
                        self.seek = None;
                        self.live.hf_seek.state = if s.tune.valid { HfSeekState::Found } else { HfSeekState::NoStation };
                    } else {
                        self.seek = Some(SiSeek { poll_at: now.wrapping_add(HF_SEEK_POLL_MS), ..sk });
                    }
                }
                Err(_) => {
                    let _ = self.si.seek_cancel(d);
                    self.seek = None;
                    self.live.hf_seek.state = HfSeekState::Failed;
                }
            }
            return;
        }
        let found = match self.si.tune_poll(d) {
            Ok(None) if now.wrapping_sub(sk.t0) < SEEK_MAX_MS => {
                self.seek = Some(SiSeek { poll_at: now.wrapping_add(SEEK_POLL_MS), ..sk });
                return;
            }
            Ok(None) => {
                log(b"si seek timed out", 0);
                self.si.seek_cancel(d).ok().map(|t| t.freq)
            }
            Ok(Some(t)) => Some(t.freq),
            Err(_) => None,
        };
        self.seek = None;
        if let Some(f) = found.filter(|_| self.hf.is_none()) {
            self.fm = Some(FmRx { freq: f, rds: si4732::rds::Rds::init(), poll_at: 0, rds_turn: false });
            if matches!(self.live.mode, ModeLive::Fm { .. }) {
                self.live.mode = ModeLive::Off; // nothing of the last station's RDS carries over
            }
            log(b"si seek ok, 10 khz ", f as u32);
        }
    }
}
