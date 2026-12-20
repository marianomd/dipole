//! A receive-only open-text terminal on the HF receiver. It borrows the hidden
//! Stations/Memories bitmap for text; leaving or returning rebuilds that bitmap.
use super::{Cx, Hints, View, shared::{Mix, R_TOP, R_HELP, R_ROW}};
use crate::{App, Screen, chan::ChannelStore, keys::{KeyEvent, Press}};
use ferrite_core::{keys::Key, msg::{LiveAll, ModeLive}, rtty::{self, Config, Text}};
use ferrite_ui::{assets::*, gfx::*, panel::Panel, text::Buf};
use ufmt::uwrite;

pub(crate) const VISIBLE: usize = 12;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rtty {
    pub(crate) config: Config, pub(crate) text: Text, detected: Config, high: u16,
    epoch: u16, menu: u8, setup: u8, status: rtty::Status, paused: bool, lost: bool,
}

pub fn open(app: &mut App) -> Screen {
    let opened = super::hf::open(app);
    if !matches!(opened, Screen::Hf(_)) { return opened; }
    if !matches!(app.set.hf.mode, super::hf::USB | super::hf::LSB) {
        super::hf::cycle_mode(app, &[super::hf::LSB, super::hf::USB]);
    }
    // A previous CW memory may have left the 0.5 kHz filter selected. Both FSK tones
    // must reach the ADC; select the receiver's widest SSB filter on entry.
    app.set.hf.bw = 0;
    app.send_si_opts();
    app.radio.hf_pick_at = app.now.max(1);
    app.hf_station_index.take_text();
    Screen::Rtty(Rtty { config: Config::NEW, text: Text::new(), detected: Config::NEW, high: 0,
        epoch: app.now as u16, menu: 0, setup: 0, status: rtty::Status::Searching, paused: false, lost: false })
}


impl App {
    pub fn rtty_active(&self) -> bool { matches!(self.screen, Screen::Rtty(_)) }
    pub fn rtty_capture(&self, live: &LiveAll) -> rtty::Capture {
        let Screen::Rtty(s) = self.screen else { return rtty::Capture::OFF; };
        let ready = !s.paused && matches!(self.set.hf.mode, super::hf::USB | super::hf::LSB)
            && matches!(live.mode, ModeLive::Hf { freq, loading, si4732: true, .. } if freq == self.set.hf.freq && loading >= 100)
            && !self.ssb_startup_pending(live)
            && self.now.wrapping_sub(self.radio.hf_pick_at) >= 200
            && self.radio.mode == super::activity::Mode::Hf && self.hf_station_index.text_owned();
        rtty::Capture { freq: self.set.hf.freq, config: Config::preset(s.setup, s.config), epoch: s.epoch, ready, automatic: s.setup == 0 }
    }
    pub fn rtty_heard(&mut self, epoch: u16, b: u8) {
        if let Screen::Rtty(mut s) = self.screen {
            if s.epoch == epoch && !s.paused && (s.setup != 0 || s.status == rtty::Status::Locked) && self.hf_station_index.text_owned() {
                s.text.push(&mut self.hf_station_index.bits, b); self.screen = Screen::Rtty(s);
            }
        }
    }
    pub fn rtty_overflow(&mut self) {
        if let Screen::Rtty(mut s) = self.screen { s.lost = true; self.screen = Screen::Rtty(s); }
    }
    pub fn rtty_event(&mut self, epoch: u16, event: u16) {
        if event < 256 { self.rtty_heard(epoch, event as u8); return; }
        if let Screen::Rtty(mut s) = self.screen {
            if s.epoch != epoch || s.paused || !self.hf_station_index.text_owned() { return; }
            match event & 0xf000 {
                rtty::FORMAT => s.detected = s.detected.with_format(event & 511),
                rtty::TONE => s.high = (event & 4095).clamp(500, 3000),
                rtty::STATE => s.status = rtty::Status::from_event(event),
                _ => return,
            }
            self.screen = Screen::Rtty(s);
        }
    }
}

impl Rtty {
    fn put(self, app: &mut App) { app.screen = Screen::Rtty(self); }
    pub(crate) fn line<'a>(&self, app: &'a App, row: usize) -> &'a [u8] { self.text.line(&app.hf_station_index.bits, row, VISIBLE) }
    pub(crate) fn manual(self) -> bool { self.setup == rtty::MANUAL }
    fn shown_config(self) -> Config { if self.setup == 0 { self.detected } else { Config::preset(self.setup, self.config) } }
    pub(crate) fn value(self, row: u8) -> Buf<24> {
        if row == 5 { return Buf::from(rtty::SETUPS[self.setup as usize]); }
        if self.setup == 0 && matches!(self.status, rtty::Status::Searching | rtty::Status::Tones) { return Buf::from(b"Auto"); }
        let c = self.shown_config(); let mut b = Buf::new();
        match row {
            0 if c.baud() == 45_450 => b.push(b"45.45 baud"),
            0 => { let _ = uwrite!(b, "{} baud", c.baud() / 1000); }
            1 => { let _ = uwrite!(b, "{} Hz", c.shift()); }
            2 => { let _ = uwrite!(b, "{} Hz", if self.setup == 0 { self.high } else { c.mark() }); }
            3 => b.push(if c.reverse() { b"Low = mark" } else { b"High = mark" }),
            _ => b.push(match c.alphabet() { 1 => b"ASCII 7N1", 2 => b"ASCII 8N1", _ => b"ITA2 / Baudot" }),
        } b
    }
    pub(crate) fn status(self, app: &App, live: &LiveAll) -> &'static [u8] {
        if self.paused { b"Paused - arrows scroll" }
        else if !matches!(app.set.hf.mode, super::hf::USB | super::hf::LSB) { b"SIDE2: select USB / LSB" }
        else if !app.rtty_capture(live).ready { b"Waiting for HF receiver" }
        else if self.lost { b"Text lost - clear to reset" }
        else if self.setup != 0 { if self.manual() { b"Manual - listening" } else { b"Preset - listening" } }
        else { match self.status {
            rtty::Status::Tones => b"Two tones - testing formats",
            rtty::Status::Possible => b"Possible RTTY",
            rtty::Status::Locked => b"RTTY framing locked",
            _ => b"Searching for RTTY",
        } }
    }
    fn changed(mut self, app: &mut App, d: i32) {
        if self.menu == 6 {
            let setup = (self.setup as i32 + d).rem_euclid(rtty::SETUPS.len() as i32) as u8;
            if setup != self.setup {
                if setup == rtty::MANUAL {
                    self.config = if self.setup == 0 && matches!(self.status, rtty::Status::Possible | rtty::Status::Locked) { self.detected.with_mark(self.high) }
                        else { Config::preset(self.setup, self.config) };
                }
                self.setup = setup; self.epoch = self.epoch.wrapping_add(1);
                self.status = rtty::Status::Searching;
            }
            self.put(app); return;
        }
        if !self.manual() { app.show_toast(b"RTTY/FSK", b"Choose Setup: Manual", false); return; }
        let next = self.config.changed(self.menu.saturating_sub(1), d);
        if next != self.config { self.config = next; self.epoch = self.epoch.wrapping_add(1); }
        self.put(app);
    }
    fn pause(mut self, app: &mut App) {
        self.paused = !self.paused; self.epoch = self.epoch.wrapping_add(1);
        if !self.paused { self.text.scroll = 0; self.status = rtty::Status::Searching; }
        self.put(app);
    }
}

impl View for Rtty {
    fn name(self) -> &'static str { "RTTY/FSK" }
    fn title(self, _: &App, b: &mut Buf<10>) { b.set(b"RTTY"); }
    fn own_arrows(self) -> bool { true }
    fn own_side1(self) -> bool { true }
    fn options(mut self, app: &mut App) -> bool { self.menu = 6; self.put(app); true }
    fn ptt(self, app: &mut App, down: bool) { if down { app.show_toast(b"RTTY/FSK", b"Receive only", false); } }
    fn key(mut self, app: &mut App, e: KeyEvent, _: &impl ChannelStore) {
        if self.menu == 7 {
            match (e.key, e.press) {
                (Key::Menu, Press::Short) => { self.text.clear(&mut app.hf_station_index.bits); self.lost = false; self.epoch = self.epoch.wrapping_add(1); self.menu = 0; self.put(app); }
                (Key::Exit, Press::Short) => { self.menu = 0; self.put(app); }
                _ => {}
            } return;
        }
        if self.menu != 0 {
            match (e.key, e.press) {
                (Key::Up | Key::Down, Press::Short | Press::Repeat) => { self.menu = (self.menu as i32 - 1 + if e.key == Key::Up { -1 } else { 1 }).rem_euclid(6) as u8 + 1; self.put(app); }
                (Key::Left | Key::Right, Press::Short | Press::Repeat) => self.changed(app, if e.key == Key::Left { -1 } else { 1 }),
                (Key::Digit(n @ 1..=6), Press::Short) => { self.menu = n; self.put(app); }
                (Key::Exit | Key::Menu, Press::Short) => { self.menu = 0; self.put(app); }
                _ => {}
            } return;
        }
        match (e.key, e.press) {
            (Key::Menu, Press::Short) => self.pause(app),
            (Key::Up | Key::Down | Key::Left | Key::Right, Press::Short | Press::Repeat) => {
                if !self.paused { self.paused = true; self.epoch = self.epoch.wrapping_add(1); }
                let d = match e.key { Key::Up => 1, Key::Down => -1, Key::Left => VISIBLE as i32, _ => -(VISIBLE as i32) };
                self.text.moved(d, VISIBLE); self.put(app);
            }
            (Key::Star, Press::Short) => { self.menu = 7; self.put(app); }
            (Key::Side(2), Press::Short) => {
                if super::hf::cycle_mode(app, &[super::hf::USB, super::hf::LSB]) { self.epoch = self.epoch.wrapping_add(1); self.status = rtty::Status::Searching; self.high = 0; }
                else { app.show_toast(b"RTTY/FSK", if app.radio.ssb_patch { b"SSB below 30 MHz" } else { b"Install SSB support" }, false); }
                self.put(app);
            }
            (Key::Exit, Press::Short) => { app.hf_station_index.release_text(); app.back(); }
            _ => {}
        }
    }
    fn knob(mut self, app: &mut App, d: i32, _: &impl ChannelStore) {
        if d == 0 || self.menu == 7 { return; }
        if self.menu != 0 { return self.changed(app, d); }
        let step = if app.keys.is_held(Key::Side(1)) { 1 } else { 10 };
        let f = (app.set.hf.freq as i64 + d as i64 * step).clamp(15_000, 2_999_999) as u32;
        let mode = app.set.hf.mode; super::hf::tune_recent(app, f, mode);
        app.radio.hf_pick_at = app.now.max(1);
        self.epoch = self.epoch.wrapping_add(1);
        self.status = rtty::Status::Searching; self.high = 0;
        self.text.push(&mut app.hf_station_index.bits, b'\n'); self.put(app);
    }
    fn tick(mut self, app: &mut App, live: &LiveAll) {
        super::hf::patch_wait(app, live);
        // Custom menu shortcuts can leave and later return here; never read a rebuilt filter as text.
        if !app.hf_station_index.text_owned() { app.hf_station_index.take_text(); self.text = Text::new(); self.epoch = self.epoch.wrapping_add(1); }
        self.put(app);
    }
    fn hints(self, _: &App) -> Hints {
        if self.menu == 7 { crate::hints!("OK" "Clear", "BACK" "Cancel") }
        else if self.menu != 0 { crate::hints!("Knob" "Change", "BACK" "Keep") }
        else if self.paused { crate::hints!("OK" "Resume", "*" "Clear", "MENU" "Options") }
        else { crate::hints!("OK" "Pause", "*" "Clear", "MENU" "Options") }
    }
    fn render(self, app: &mut App, lcd: &mut impl Panel, cx: &Cx<impl ChannelStore>) {
        let page = if self.menu == 7 { 2 } else { (self.menu != 0) as u32 };
        app.new_page(lcd, page << 1);
        if self.menu == 7 {
            if app.dirty(R_TOP, 1) {
                lcd.text4(8, 70, b"Clear received text?", &UI_15B, TEXT, BG);
                lcd.text4(8, 100, b"Only this RAM buffer.", &UI_12, DIM, BG);
            } return;
        }
        if self.menu != 0 {
            for (i, label) in rtty::LABELS.iter().enumerate() {
                let val = self.value(i as u8); let selected = self.menu as usize == i + 1;
                let colour = if i < 5 && !self.manual() { DIM } else if selected { BLUE } else { TEXT };
                if app.dirty(R_ROW + i, Mix::new().b(val.as_bytes()).h(&selected).h(&self.manual()).get()) {
                    ferrite_ui::canvas::banded(lcd, 0, 25 + i as i32 * 35, 240, 35, BG, |lcd| {
                        let mut title = Buf::<24>::new(); let _ = uwrite!(title, "{} ", i + 1); title.push(label);
                        lcd.text4(8, 39 + i as i32 * 35, title.as_bytes(), &UI_12, if selected { BLUE } else { DIM }, BG);
                        lcd.text4(20, 57 + i as i32 * 35, val.as_bytes(), &UI_15B, colour, BG);
                    });
                }
            }
            if app.dirty(R_HELP, 1) {
                lcd.text4(8, 255, b"6 Setup: Auto, preset, Manual", &UI_12, DIM, BG);
                lcd.text4(8, 275, b"Manual enables fine tuning", &UI_12, DIM, BG);
            } return;
        }
        let mut freq = Buf::<16>::new(); super::lists::mhz_text(app.set.hf.freq, &mut freq);
        let mode: &[u8] = if app.set.hf.mode == super::hf::USB { b"USB" } else if app.set.hf.mode == super::hf::LSB { b"LSB" } else { b"--" };
        let c = self.shown_config();
        let mut summary = Buf::<48>::new();
        let identifying = self.setup == 0 && matches!(self.status, rtty::Status::Searching | rtty::Status::Tones);
        if identifying { summary.push(b"Auto - finding signal"); }
        else { summary.push(self.value(4).as_bytes()); summary.push(b"  "); summary.push(self.value(0).as_bytes()); }
        let mut tones = Buf::<48>::new();
        if identifying { tones.push(b"Baud, shift and polarity: Auto"); }
        else {
            let high = if self.setup == 0 { self.high } else { c.mark() };
            let _ = uwrite!(tones, "{}/{} Hz  ", high, high.saturating_sub(c.shift())); tones.push(if c.reverse() { b"Reverse" } else { b"Normal" });
        }
        if app.dirty(R_TOP, Mix::new().h(&app.set.hf.freq).b(summary.as_bytes()).b(tones.as_bytes()).h(&app.set.hf.mode).get()) {
            ferrite_ui::canvas::banded(lcd, 0, 20, 240, 62, BG, |lcd| {
                lcd.text4(8, 38, freq.as_bytes(), &UI_15B, TEXT, BG);
                lcd.text4(196, 38, mode, &UI_12B, BLUE, BG);
                lcd.text4(8, 56, summary.as_bytes(), &UI_12, TEXT, BG);
                lcd.text4(8, 73, tones.as_bytes(), &UI_12, DIM, BG);
            });
        }
        let state = self.status(app, cx.live);
        if app.dirty(R_HELP, Mix::new().b(state).get()) {
            ferrite_ui::canvas::banded(lcd, 0, 82, 240, 20, BG, |lcd| { lcd.text4(8, 96, state, &UI_12, if self.paused { AMBER } else { BLUE }, BG); });
        }
        for i in 0..VISIBLE {
            let line = if self.text.revision == 0 { match i {
                0 => b"Waiting for supported RTTY...".as_slice(),
                1 if self.setup == 0 => b"Auto tests the text formats.",
                1 => b"Hold MENU for options.",
                2 => b"Other modes need other decoders.",
                _ => b"",
            } } else { self.line(app, i) };
            let line = Buf::<32>::from(line);
            if app.dirty(R_ROW + i, Mix::new().b(line.as_bytes()).h(&(self.text.revision == 0)).get()) {
                ferrite_ui::canvas::banded(lcd, 0, 105 + i as i32 * 15, 240, 15, BG, |lcd| {
                    lcd.text4_rows(8, 117 + i as i32 * 15, line.as_bytes(), &UI_12, if self.text.revision == 0 { DIM } else { TEXT }, BG, 105 + i as i32 * 15, 120 + i as i32 * 15);
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::{cov::T, nav::Dest};

    fn receiver() -> T {
        let mut t = T::ready(); t.dev.selftest.ssb_patch = true; t.draw();
        t.app.set.hf.freq = 704_500; t.app.set.hf.mode = super::super::hf::USB;
        t.open(Dest::HfStations); t.wait(300); t.tap(Key::Hash);
        t.live.mode = ModeLive::Hf { freq: 704_500, rssi: -85, snr: 20, si4732: true, loading: 0 };
        t.wait(100); assert!(!t.app.rtty_capture(&t.live).ready);
        assert!(t.app.ssb_startup_pending(&t.live));
        t.live.mode = ModeLive::Hf { freq: 704_500, rssi: -85, snr: 20, si4732: true, loading: 255 };
        t.wait(300); t
    }
    #[test]
    fn stations_shortcut_and_menu_share_a_receive_only_terminal() {
        let mut t = receiver(); assert_eq!(t.name(), "RTTY/FSK");
        assert!(t.app.rtty_capture(&t.live).ready);
        assert_eq!(t.app.settings().hf.freq, 704_500);
        while t.app.pop_cmd().is_some() {}
        t.ptt(true); assert!(t.app.radio.keyed.is_none()); t.ptt(false);
        t.tap(Key::Exit); assert_eq!(t.name(), "HF stations");
        assert_eq!(t.app.rtty_capture(&t.live), rtty::Capture::OFF);
        assert!(!t.app.hf_station_index.text_owned());
        t.open(Dest::Rtty); t.wait(300); assert_eq!(t.name(), "RTTY/FSK");
    }
    #[test]
    fn pause_configuration_retune_and_clear_reject_stale_characters() {
        let mut t = receiver(); let first = t.app.rtty_capture(&t.live);
        t.app.rtty_event(first.epoch, rtty::STATE | rtty::Status::Locked as u16);
        t.app.rtty_heard(first.epoch, b'A'); t.draw(); t.shows("A");
        t.tap(Key::Menu); assert!(!t.app.rtty_capture(&t.live).ready);
        t.app.rtty_heard(first.epoch, b'X');
        let Screen::Rtty(s) = t.screen() else { panic!() }; assert_eq!(s.line(&t.app, 0)[0..2], *b"A ");
        t.tap(Key::Menu); t.app.rtty_heard(first.epoch, b'X');
        t.hold(Key::Menu); t.knob(-1); t.tap(Key::Digit(1)); t.knob(1);
        let after = t.app.rtty_capture(&t.live); assert_ne!(after.config, first.config); assert!(!after.automatic);
        t.tap(Key::Exit); t.knob(1); assert_eq!(t.app.settings().hf.freq, 704_510);
        assert!(!t.app.rtty_capture(&t.live).ready, "old receiver frequency is not decoded");
        t.tap(Key::Star); t.tap(Key::Exit); // cancellation retains the old text
        let Screen::Rtty(s) = t.screen() else { panic!() }; assert!(s.text.revision != 0);
        t.tap(Key::Star); t.tap(Key::Menu);
        let Screen::Rtty(s) = t.screen() else { panic!() }; assert_eq!(s.text.revision, 0);
        t.app.rtty_heard(after.epoch, b'X');
        let Screen::Rtty(s) = t.screen() else { panic!() }; assert_eq!(s.text.revision, 0);
    }
    #[test]
    fn full_width_text_and_all_options_fit_and_returning_reclaims_shared_memory() {
        let mut t = receiver(); let epoch = t.app.rtty_capture(&t.live).epoch;
        t.app.rtty_event(epoch, rtty::STATE | rtty::Status::Locked as u16);
        for _ in 0..48 { for &b in b"ABCDEFGHIJKLMNOPQRSTUVWXYZ123456\r\n" { t.app.rtty_heard(epoch, b); } }
        t.draw(); t.tap(Key::Up); t.tap(Key::Left); t.tap(Key::Down); t.tap(Key::Right);
        t.hold(Key::Menu);
        t.knob(-1); // Manual enables the five fine adjustments.
        for n in 1..=6 { t.tap(Key::Digit(n)); t.knob(1); t.knob(-1); }
        t.tap(Key::Exit); t.app.rtty_overflow(); t.draw();
        t.open(Dest::Status); assert!(!t.app.hf_station_index.text_owned());
        t.tap(Key::Exit); t.wait(100); assert!(t.app.hf_station_index.text_owned());
        let Screen::Rtty(s) = t.screen() else { panic!() }; assert_eq!(s.text.revision, 0);
        t.app.go_home(); assert!(!t.app.hf_station_index.text_owned());
        assert_eq!(t.app.rtty_capture(&t.live), rtty::Capture::OFF);
    }
    #[test]
    fn auto_is_default_reports_are_session_scoped_and_manual_starts_from_detection() {
        let mut t = receiver(); let capture = t.app.rtty_capture(&t.live);
        assert!(capture.automatic); t.shows("Searching for RTTY");
        t.app.rtty_heard(capture.epoch, b'X');
        let Screen::Rtty(s) = t.screen() else { panic!() }; assert_eq!(s.text.revision, 0, "unqualified characters stay hidden");
        t.hold(Key::Menu); t.shows("6 Setup"); t.shows("Auto");
        t.tap(Key::Digit(1)); t.knob(1);
        assert_eq!(t.app.rtty_capture(&t.live).config, capture.config, "Auto's fine adjustments are disabled");
        t.tap(Key::Exit); t.wait(3100);
        let detected = Config::NEW.changed(0, 1).changed(1, 3).changed(3, 1);
        t.app.rtty_event(capture.epoch, rtty::FORMAT | detected.format());
        t.app.rtty_event(capture.epoch, rtty::TONE | 2200);
        t.app.rtty_event(capture.epoch, rtty::STATE | rtty::Status::Possible as u16);
        t.draw(); t.shows("Possible RTTY");
        t.app.rtty_event(capture.epoch, rtty::STATE | rtty::Status::Locked as u16);
        t.draw(); t.shows("RTTY framing locked");
        t.hold(Key::Menu); t.knob(-1); // Auto -> Manual, retaining the measured format.
        let manual = t.app.rtty_capture(&t.live);
        assert!(!manual.automatic); assert_eq!(manual.config, detected.with_mark(2200));
        t.app.rtty_event(capture.epoch, rtty::STATE | rtty::Status::Searching as u16);
        let Screen::Rtty(s) = t.screen() else { panic!() };
        assert_eq!(s.config, manual.config, "old reports cannot replace manual settings");
    }
}
