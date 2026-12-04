//! The band scope and the home strip.

use super::*;

impl Radio {
    /// SCOPE-4, SCOPE-13: the scope on (the centre's chip sweeps, the other sleeps, the relay stays) or off (the
    /// engines retune on the next tick).
    pub(super) async fn scope(&mut self, centre: Freq10, step: u16, on: bool) {
        self.bcast_audio(now_ms() as u32, false); // the speaker off, or the broadcast's alone (MODE-5)
        if !on {
            self.sweep_hold.clear();
            self.tuned = [None; 2];
            for n in 0..2u8 {
                if self.has(n) {
                    self.chip(n).af_out(AfOut::Mute);
                }
            }
            self.scope = None;
            self.live.mode = ModeLive::Off;
            log(b"scope ", 0);
            return;
        }
        let chip = Sel::rx(centre).chip();
        let (n, tenths, strip) = self.scope_cfg;
        let home = strip.then_some(self.active);
        let n = n.clamp(1, ferrite_core::msg::SCOPE_BARS as u8);
        let keep = self.scope.as_ref().filter(|sc| sc.step == step as Freq10 && sc.n == n
            && sc.chip == chip && sc.home == home && Sel::rx(sc.centre).relay() == Sel::rx(centre).relay());
        let mut last = keep.map_or([0; ferrite_core::msg::SCOPE_BARS], |sc| sc.last);
        let mut bars = match (&self.live.mode, keep) {
            (ModeLive::Scope { bars, .. }, Some(_)) => *bars,
            _ => last,
        };
        let shifted = keep.and_then(|sc| {
            ferrite_core::scopepan::shift(&mut last[..n as usize], sc.centre, centre, step as Freq10);
            ferrite_core::scopepan::shift(&mut bars[..n as usize], sc.centre, centre, step as Freq10)
        });
        let sweeps = keep.filter(|_| shifted.is_some()).map_or(0, |sc| sc.sweeps);
        let mode = keep.map_or(0,|sc|sc.mode);
        let continuing = home.is_none() && shifted.is_some() && keep.is_some_and(|sc| sc.listen == 0
            && Sel::rx(sc.centre) == Sel::rx(centre));
        self.adaptive.retuned(chip as usize);
        self.scope = Some(ScopeRun {
            chip,
            centre,
            step: step as Freq10,
            n,
            dwell_us: tenths.max(1) as u32 * 100,
            walk: ferrite_core::scopepan::Pass::new(n, shifted),
            last,
            sweeps,
            started: now_ms() as u32,
            listen: 0,
            mode: if continuing {mode} else {0},
            threshold: 0,
            squelch: false,
            line_gate: ferrite_core::scopegate::Gate::NEW,
            home,
            look: 0,
            since: 0,
            closed: 0,
            sq: ferrite_core::softsq::ScopeSq::NEW,
            look_at: now_ms() as u32,
        });
        self.live.mode = ModeLive::Scope { centre, bars, n, sweeps, listen: 0, open: false };
        if continuing {
            // The receiver is already surveying this path. A pan is an ordinary next point, not a
            // full receive restart. Keep the input hold too: it gives the UI and the tuned point time.
            self.scope_point();
            return;
        }
        self.sweep_hold.clear();
        self.tuned = [None; 2];
        if self.has(1 - chip) {
            self.tune_chip(1 - chip, None).await;
        }
        // The chip's full receive setup once on the centre (filter, demod, squelch), muted; the path asked for with
        // Cause::Auto, so the relay never moves (SCOPE-5). The strip's is its slot's own (tone, squelch level).
        self.tune_chip(chip, Some((home.unwrap_or(SCOPE_SLOT), centre))).await;
        self.chip(chip).af_out(AfOut::Mute);
        self.select_rx(centre, Cause::Auto).await;
        self.scope_point();
        log(b"scope points ", n as u32);
    }

    /// SCOPE-11: listen on `freq` with the scope's mode (the path set first); 0 goes back to sweeping.
    pub(super) async fn scope_listen(&mut self, freq: Freq10, mode: u8, threshold: u8, squelch: bool) {
        let Some(sc) = self.scope.as_mut() else { return };
        (sc.listen, sc.mode) = (freq, mode);
        sc.threshold = threshold;
        sc.squelch = squelch;
        sc.line_gate = ferrite_core::scopegate::Gate::NEW;
        sc.sq.reset();
        sc.look_at = now_ms() as u32;
        let chip = sc.chip;
        self.adaptive.retuned(chip as usize);
        let back = sc.centre;
        self.tuned[chip as usize] = None;
        self.tune_chip(chip, Some((SCOPE_SLOT, if freq != 0 { freq } else { back }))).await;
        self.chip(chip).af_out(AfOut::Mute);
        self.open_delay(chip, false); // SQL-17: listening is ordinary receive
        if freq != 0 {
            self.select_rx(freq, Cause::Auto).await;
        } else {
            speaker(false);
            self.scope_point();
        }
    }

    /// The frequency of point `i`, or None when it needs the other chip or relay state (SCOPE-5) or no chip
    /// receives it.
    fn scope_freq(sc: &ScopeRun, i: u8) -> Option<Freq10> {
        let low = sc.centre as i64 - sc.step as i64 * sc.n as i64 / 2;
        let f = low + sc.step as i64 * i as i64;
        let f = Freq10::try_from(f).ok()?;
        let (here, centre) = (Sel::rx(f), Sel::rx(sc.centre));
        (here.chip() == centre.chip() && here.relay() == centre.relay() && freq::receivable(f)).then_some(f)
    }

    /// Tune the scope's chip to its current point: stock's per-point sequence, frequency then the REG_30 retune.
    pub(super) fn scope_point(&mut self) {
        let Some(sc) = self.scope.as_ref() else { return };
        if let Some(f) = Self::scope_freq(sc, sc.walk.at) {
            let chip = sc.chip;
            let w = self.sqcal.rx_word(f); // CAL-12
            let mut bk = self.chip(chip);
            bk.set_freq(w * 10);
            bk.rx_on();
        }
    }

    /// Observe only the frequency currently held for listening, never a swept neighbour. The selected
    /// detector and ordinary AM qualification are independent of which scope view requested this look.
    fn scope_read(&mut self, now: u32, sc: &mut ScopeRun) -> (bk4829::Status, u16, ferrite_core::softsq::ScopeVote) {
        let n = sc.chip as usize;
        let mut bk = self.chip(sc.chip);
        let (st, raw, noise) = (bk.status(), bk.rssi(), bk.noise());
        let level = self.slots[sc.home.unwrap_or(self.active) as usize % SLOTS].sq;
        let regs = self.sq_regs[n];
        let cfg = ferrite_core::softsq::ScopeCfg {
            regs: regs.unwrap_or((0, 0)), level,
            am: self.rx_set[n].is_some_and(|rx| rx.am),
            software: !ferrite_core::softsq::chip_decides() && regs.is_some(),
        };
        let slot = sc.home.unwrap_or(self.active);
        let freq = if sc.listen != 0 { sc.listen } else { self.slots[slot as usize % SLOTS].rx_freq() };
        let use_sql = sc.home.is_some() || sc.squelch;
        let adaptive = (use_sql && cfg.software && self.adaptive_on()).then(|| self.sql_read(sc.chip, slot, freq, level, raw, noise, now));
        if use_sql && adaptive.is_none() {
            self.live.slots[slot as usize % SLOTS].adaptive = Default::default();
            self.live.slots[slot as usize % SLOTS].sq_threshold = self.sqcal.open_dbm(freq, level);
        }
        let vote = if !use_sql {
            let open = sc.line_gate.step(now, raw, sc.threshold);
            ferrite_core::softsq::ScopeVote { open, detected: open, fresh: open }
        } else {
            adaptive.map_or_else(|| sc.sq.step(now, cfg, raw, noise, st.squelch_open), |v| {
                ferrite_core::softsq::ScopeVote { open: v.open, detected: v.open, fresh: v.fresh }
            })
        };
        #[cfg(feature = "rf-trace")]
        {
            use core::sync::atomic::Ordering::Relaxed;
            let slot = sc.home.unwrap_or(255);
            let monitored = slot < 3 && self.monitor & 1 << slot != 0;
            let matched = if slot < 3 { self.slots[slot as usize].toned(vote.open, &st) } else { vote.open };
            let flags = u8::from(st.squelch_open) | (u8::from(vote.detected) << 1)
                | (u8::from(vote.open) << 2) | (u8::from(matched || monitored) << 3)
                | (u8::from(vote.fresh) << 4) | (u8::from(cfg.am) << 6) | (u8::from(cfg.software) << 7);
            ferrite_core::rfdiag::level(self.rf_diag_flags[n], flags);
            if (flags ^ self.rf_diag_flags[n]) & 31 != 0 || adaptive.is_some_and(|v| v.learned) || now.wrapping_sub(self.rf_diag_sent[n]) >= 1000 {
                self.rf_diag_sent[n] = now;
                let mut sample = ferrite_core::rfdiag::Sample {
                    at: now, freq: if sc.listen != 0 { sc.listen } else { self.slots[slot as usize % SLOTS].rx_freq() },
                    raw, noise, sql: level, limits: cfg.regs, chip: sc.chip, slot, flags, kind: 6,
                    age: now.wrapping_sub(sc.look_at).min(u16::MAX as u32) as u16,
                    lost: crate::chan::RF_DIAG_LOST.load(Relaxed).min(u16::MAX as u32) as u16,
                    mhz: crate::hal::clock::mhz() as u8, ..ferrite_core::rfdiag::Sample::EMPTY
                };
                if let Some(v) = adaptive { Self::sql_trace(&mut sample, v, true); }
                if crate::chan::RF_DIAG.try_send(sample).is_err() {
                    crate::chan::RF_DIAG_LOST.fetch_add(1, Relaxed);
                    ferrite_core::rfdiag::count(ferrite_core::rfdiag::QUEUE_LOST);
                }
            }
            self.rf_diag_flags[n] = flags;
        }
        (st, raw, vote)
    }

    /// The scope's tick: manual Listen monitors, automatic Listen uses its red line, and the home strip
    /// keeps ordinary squelch. While sweeping, the point tuned at the
    /// last wait is read (after the dwell) and the next is tuned. Each sweep's time goes to the bring-up log.
    /// In slow flash (memory.x): once a point, at least 2 ms apart; the chip's writes it calls stay fast.
    #[inline(never)]
    pub(super) fn scope_tick(&mut self, now: u32) {
        let Some(mut sc) = self.scope.take() else { return };
        let chip = sc.chip;
        // SQL-9.4: a latched or held monitor on the strip's slot holds it there, open, as on home without the strip
        // (it was ignored: monitor worked only once a menu stopped the strip). Not while the slot is muted or off.
        // SQL-13.2: level 0 likewise (always open: the strip stays on the slot, as on home without it).
        let silenced = |s: u8| (self.user_mute | self.user_off) & 1 << s != 0;
        let monitored = sc.home.is_some_and(|s| self.monitor & 1 << s != 0 && !silenced(s));
        let held = sc.home.is_some_and(|s| ferrite_core::softsq::strip_held(self.monitor & 1 << s != 0, self.slots[s as usize % SLOTS].sq, silenced(s)));
        if sc.listen != 0 {
            let (st, raw, vote) = self.scope_read(now, &mut sc);
            let rssi = raw as i16 / 2 - 160;
            let open = vote.open || held;
            let mut heard = open;
            if let Some(s) = sc.home {
                // MODE-5: the strip held on its slot's frequency: that slot's tone and quick mute (HOME-15) decide
                // the audio, its card shows it; HOLD_CLOSED closed polls and the sweep goes on where it was.
                let i = s as usize % SLOTS;
                // SQL-13.2: level 0 holds the strip here (in `held`), open, its tone still deciding the audio
                heard = monitored || self.slots[i].toned(open, &st) && self.user_mute & 1 << s == 0;
                sc.closed = if open { 0 } else { sc.closed + 1 };
                if sc.closed >= HOLD_CLOSED {
                    sc.listen = 0;
                }
                let l = &mut self.live.slots[i];
                // SQL-12.4: home's meter shows the level while open or monitored, else empty; the squelch screen
                // reads `rssi_raw`, the level as read (SQL-12.1). Level 0 is in `open`.
                let shown = if open || monitored { rssi } else { rssi.min(-121) };
                (l.squelch_open, l.rssi, l.rssi_raw) = (open, shown, rssi);
                l.carrier = vote.detected;
            }
            self.chip(chip).af_out(if heard { AfOut::Normal } else { AfOut::Mute });
            self.bcast_audio(now, heard); // BCR-24: a call heard mutes the broadcast, which returns 2 s after
            #[cfg(feature = "rf-trace")]
            self.trace_scope_audio(now, &sc, heard);
            if let ModeLive::Scope { listen, open: o, bars, .. } = &mut self.live.mode {
                (*listen, *o) = (sc.listen, open);
                if sc.home.is_none() {
                    let i = (sc.listen as i64 - sc.centre as i64) / sc.step.max(1) as i64 + sc.n as i64 / 2;
                    if (0..sc.n as i64).contains(&i) { bars[i as usize] = (raw / 2).clamp(1, 255) as u8; }
                }
            }
            let back = sc.listen == 0;
            self.scope = Some(sc);
            if back {
                self.scope_point();
            }
            return;
        }
        self.bcast_audio(now, false); // the broadcast's 2 s return after a hold (BCR-24)
        #[cfg(feature = "rf-trace")]
        self.trace_scope_audio(now, &sc, false);
        if self.sweep_hold.held(now) {
            self.scope = Some(sc);
            return; // SCOPE-14: the UI first
        }
        if sc.look > 0 {
            // MODE-5: the strip on its slot's own frequency: a carrier there holds the sweep.
            sc.look -= 1;
            let (_, _, vote) = self.scope_read(now, &mut sc);
            let back = if held || vote.open {
                (sc.listen, sc.closed, sc.look) = (self.slots[sc.home.unwrap_or(0) as usize % SLOTS].rx_freq(), 0, 0);
                self.open_delay(chip, false); // SQL-17: held on the call, ordinary receive
                false
            } else {
                let elapsed = now.wrapping_sub(sc.look_at);
                let minimum = if self.adaptive_on() {
                    ferrite_core::softsq::ScopeSq::LOOK_MS.max(self.adaptive.config().settle_ms as u32 + 20)
                } else { ferrite_core::softsq::ScopeSq::LOOK_MS };
                let confirming = if self.adaptive_on() {
                    self.adaptive.pending(chip as usize) && self.adaptive.can_extend(chip as usize, now, minimum)
                } else { sc.sq.pending() && elapsed < minimum + ferrite_core::softsq::ScanConfirm::MAX_EXTRA_MS };
                let finished = sc.look == 0 && elapsed >= minimum && !confirming;
                if !finished && sc.look == 0 { sc.look = 1; }
                finished
            };
            self.scope = Some(sc);
            if back {
                self.scope_point();
            }
            return;
        }
        let i = sc.walk.at as usize;
        let valid = Self::scope_freq(&sc, sc.walk.at).is_some();
        let reading = valid.then(|| ferrite_core::scopepan::bk_reading(self.chip(chip).rssi(), sc.last[i])).flatten();
        if let ModeLive::Scope { bars, listen, open, .. } = &mut self.live.mode {
            if let Some((level, bar)) = reading {
                sc.last[i] = level;
                bars[i] = bar;
            } else if !valid {
                sc.last[i] = 0;
                bars[i] = 0;
            } // An empty RSSI register never becomes a -159 dBm floor or erases a known measurement.
            (*listen, *open) = (0, false);
        }
        if sc.walk.advance(sc.n) {
            sc.sweeps = sc.sweeps.wrapping_add(1);
            if let ModeLive::Scope { sweeps, .. } = &mut self.live.mode {
                *sweeps = sc.sweeps;
            }
            log(b"scope sweep ms ", now.wrapping_sub(sc.started));
            sc.started = now;
        }
        if let Some(s) = sc.home {
            sc.since += 1;
            if sc.since >= LOOK_EVERY || held {
                // MODE-5: back to the slot's own frequency for a look, then on from the next point.
                (sc.since, sc.look) = (0, LOOK_WAITS);
                sc.sq.reset();
                self.adaptive.retuned(chip as usize);
                sc.look_at = now;
                let f = self.slots[s as usize % SLOTS].rx_freq();
                self.scope = Some(sc);
                self.open_delay(chip, true); // SQL-17: the look hears a carrier at once
                let w = self.sqcal.rx_word(f); // CAL-12
                let mut bk = self.chip(chip);
                bk.set_freq(w * 10);
                bk.rx_on();
                return;
            }
        }
        self.scope = Some(sc);
        self.scope_point();
    }
}
