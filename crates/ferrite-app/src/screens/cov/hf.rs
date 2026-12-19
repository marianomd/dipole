//! HF mode (chapter 20a): the SSB patch's load, the modes it brings, typing a frequency, the options page, chip
//! 1's range, and the readback.

use super::*;
use crate::screens::hf::{self, Hf};
use ferrite_core::freq::mhz;
use ferrite_core::msg::ModeLive;

fn hf_live(t: &mut T, loading: u8) {
    let f = t.app.set.hf.freq;
    t.live.mode = ModeLive::Hf { freq: f, rssi: -80, snr: 12, si4732: true, loading };
}

/// The Radio task's patch load after a sideband from AM (HF-19): its progress, then in.
fn patch_in(t: &mut T) {
    hf_live(t, 0);
    t.wait(100);
    hf_live(t, 255);
    t.wait(100);
}

/// HF mode open, with the SSB patch (loaded unless `loading` < 100).
fn open(loading: u8) -> T {
    let mut t = T::ready();
    t.dev.selftest.ssb_patch = true;
    t.draw();
    hf_live(&mut t, loading);
    t.open(Dest::HfMode);
    t.wait(100);
    assert_eq!(t.name(), "HF mode");
    t
}

#[test]
fn side1_waits_for_release_and_a_late_knob_turn_consumes_the_band_action() {
    for mode in hf::USB..=5 { // USB, LSB and CW
        let mut t = open(255);
        t.app.set.hf.mode = mode;
        t.app.set.hf.freq = 707_405;
        hf_live(&mut t, 255);
        t.cmds();
        t.down(Key::Side(1), true);
        t.wait(1000);
        assert_eq!(t.app.set.hf.freq, 707_405, "holding alone must leave room for the chord");
        assert_eq!(t.app.set.hf.mode, mode);
        t.knob(3);
        t.wait(1000);
        t.down(Key::Side(1), false);
        assert_eq!(t.app.set.hf.freq, 707_405);
        assert_eq!(t.app.set.hf.mode, mode);
        assert_eq!(t.app.set.hf.bfo, 75);
        assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. })));
    }
}

#[test]
fn side1_long_without_knob_changes_band_only_when_released() {
    let mut t = open(255);
    t.app.set.hf.mode = hf::USB;
    t.app.set.hf.freq = mhz(16);
    hf_live(&mut t, 255);
    t.down(Key::Side(1), true);
    t.wait(1000);
    assert_eq!(t.app.set.hf.freq, mhz(16));
    t.down(Key::Side(1), false);
    assert_eq!(t.app.set.hf.freq, 1_407_400);
}

#[test]
fn side1_knob_during_loading_does_not_change_band_when_loading_finishes() {
    let mut t = open(255);
    t.app.set.hf.mode = hf::USB;
    t.app.set.hf.freq = 707_405;
    hf_live(&mut t, 10);
    t.wait(100);
    t.down(Key::Side(1), true);
    t.wait(1000);
    t.knob(1);
    hf_live(&mut t, 255);
    t.wait(100);
    t.down(Key::Side(1), false);
    assert_eq!(t.app.set.hf.freq, 707_405);
}

#[test]
fn bfo_modifier_changes_pitch_without_tuning_or_changing_band_on_release() {
    let mut t = open(255);
    t.app.set.hf.mode = hf::USB;
    t.app.set.hf.freq = 707_405;
    hf_live(&mut t, 255);
    t.cmds();
    t.app.key_down(Key::Side(1), t.t, &t.s);
    t.knob(3);
    t.app.key_up(Key::Side(1), t.t + 1, &t.s);
    assert_eq!(t.app.set.hf.freq, 707_405);
    assert_eq!(t.app.set.hf.bfo, 75);
    let cmds = t.cmds();
    assert!(cmds.iter().any(|c| matches!(c, RadioCmd::SiOpts(o) if o.bfo == 75)));
    assert!(!cmds.iter().any(|c| matches!(c, RadioCmd::Hf { .. })), "no RF retune or patch upload");
    t.tap(Key::Side(1));
    assert_ne!(t.app.set.hf.freq, 707_405);
    assert_eq!(t.app.set.hf.bfo, 0, "a previously unused band starts without a manual correction");
    t.hold(Key::Side(1));
    assert_eq!(t.app.set.hf.freq, 707_405);
    assert_eq!(t.app.set.hf.bfo, 75, "returning to a band restores its independent correction");
    t.app.key_down(Key::Side(1), t.t, &t.s);
    t.knob(i8::MAX);
    t.app.key_up(Key::Side(1), t.t + 1, &t.s);
    assert_eq!(t.app.set.hf.bfo, 3000);
    t.hold(Key::Digit(2));
    assert_eq!(t.app.set.hf.bfo, 0);
    assert_eq!(t.app.set.hf.freq, 707_405);
    t.app.set.hf.mode = hf::AM;
    t.app.key_down(Key::Side(1), t.t, &t.s);
    t.knob(1);
    t.app.key_up(Key::Side(1), t.t + 1, &t.s);
    assert_eq!(t.app.set.hf.bfo, 0);
    assert_eq!(t.app.set.hf.freq, 707_405);
}

#[test]
fn ac_filter_is_live_saved_and_only_changes_si_am() {
    let mut t = open(255);
    t.hold(Key::Digit(8));
    assert!(t.app.receive_prefs.power_line);
    assert!(t.cmds().iter().any(|c| matches!(c, RadioCmd::SiOpts(o) if o.am_channel_filter() == 0x100)));
    t.app.set.hf.mode = hf::USB;
    t.hold(Key::Digit(8));
    assert!(t.app.receive_prefs.power_line, "SSB does not toggle an AM-only property");
    t.app.set.hf.mode = hf::AM;
    t.hold(Key::Digit(8));
    assert!(!t.app.receive_prefs.power_line);
    t.hold(Key::Menu);
    t.tap(Key::Digit(7));
    t.knob(1);
    assert!(t.app.receive_prefs.power_line);
    t.app.receive_prefs.am_fast = true;
    t.app.set.hf.bfo = 125;
    t.cmds();
    crate::screens::confirm::reset_settings(&mut t.app);
    assert_eq!(t.app.receive_prefs, crate::receive_prefs::ReceivePrefs::DEFAULT);
    assert_eq!(t.app.set.hf.bfo, 0);
    assert!(t.cmds().contains(&RadioCmd::ScanAmFast(false)), "reset reaches the running receiver too");
}

#[test]
fn ac_indicator_keeps_recent_visible_and_fits_with_fixed_gain() {
    let mut t = open(255);
    t.app.set.hf.recent[0] = 707_400 | 3 << 28;
    t.hold(Key::Digit(8));
    t.wait(3500); // the confirmation toast has gone
    for agc in 0..=crate::settings::AGC_MAX {
        t.app.set.hf.agc = agc;
        for freq in [958_000, 190_000, 1_130_000] {
            t.app.set.hf.freq = freq;
            hf_live(&mut t, 255);
            t.draw();
            t.shows("AC");
            t.shows("Recent");
            t.shows("7.074");
        }
    }
    t.hold(Key::Digit(8));
    t.wait(3500);
    t.shows("Recent");
}

#[test]
fn seek_at_a_completed_band_edge_restarts_only_on_the_next_press() {
    use ferrite_core::msg::{HfSeekLive, HfSeekState};
    let mut t = open(255);
    t.app.set.hf.freq = 111_000;
    t.app.set.hf.step = 3;
    hf_live(&mut t, 255);
    t.cmds();
    t.hold(Key::Digit(3));
    assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. })), "normal seek starts where it is");
    t.live.mode = ModeLive::Hf { freq: 171_000, rssi: -110, snr: 0, si4732: true, loading: 255 };
    t.live.hf_seek = HfSeekLive { generation: 1, state: HfSeekState::NoStation };
    t.wait(100);
    assert_eq!(t.app.set.hf.freq, 171_000);
    assert!(!t.app.radio.hf_seeking, "reaching the limit does not automatically wrap");
    t.cmds();
    t.hold(Key::Digit(3));
    let cmds = t.cmds();
    let tune = cmds.iter().position(|c| *c == RadioCmd::Hf { freq: 53_000, mode: hf::AM, on: true }).unwrap();
    let seek = cmds.iter().position(|c| *c == RadioCmd::HfSeek { up: true, lo: 530, hi: 1710, spacing: 10 }).unwrap();
    assert!(tune < seek, "the receiver must retune to the lower edge before starting another seek");
    assert_eq!(t.app.set.hf.freq, 53_000);
    assert!(t.app.radio.hf_seeking);
}

#[test]
fn seek_restart_keeps_the_band_raster_and_the_si_receiver_path() {
    for (from, up, step, to, lo, hi, spacing) in [
        (171_000, true, 2, 53_100, 531, 1710, 9),
        (53_100, false, 2, 171_000, 531, 1710, 9),
        (620_000, true, 0, 590_000, 5900, 6200, 5),
        (590_000, false, 0, 620_000, 5900, 6200, 5),
        (1_800_000, true, 0, 180_000, 1800, 18000, 5),
        (180_000, false, 0, 1_799_500, 1800, 18000, 5),
    ] {
        let mut t = open(255);
        t.app.set.hf.freq = from;
        t.app.set.hf.step = step;
        hf_live(&mut t, 255);
        t.cmds();
        t.hold(Key::Digit(if up { 3 } else { 1 }));
        let cmds = t.cmds();
        assert_eq!(t.app.set.hf.freq, to, "{from} / up={up}");
        assert!(cmds.contains(&RadioCmd::Hf { freq: to, mode: hf::AM, on: true }));
        assert!(cmds.contains(&RadioCmd::HfSeek { up, lo, hi, spacing }));
        assert!(to < mhz(18));
    }
}

#[test]
fn seek_progress_is_painted_without_saving_each_search_frequency() {
    use ferrite_core::msg::{HfSeekLive, HfSeekState};
    let mut t = open(255);
    t.app.set.hf.freq = 111_000;
    t.app.set.hf.step = 3; // the explicitly selected 10kHz MW raster
    hf_live(&mut t, 255);
    t.live.hf_seek = HfSeekLive { generation: 250, state: HfSeekState::Found };
    t.wait(100);
    t.cmds();
    t.hold(Key::Digit(3));
    assert!(t.cmds().contains(&RadioCmd::HfSeek { up: true, lo: 530, hi: 1710, spacing: 10 }));
    assert!(t.app.radio.hf_seeking, "the old completion is ignored");
    t.live.hf_seek = HfSeekLive { generation: 251, state: HfSeekState::Up };
    t.live.mode = ModeLive::Hf { freq: 121_000, rssi: -127, snr: 0, si4732: true, loading: 255 };
    t.wait(200);
    assert_eq!(t.app.set.hf.freq, 111_000, "progress does not dirty the saved VFO");
    t.reads("hf freq=1.21000");
    t.reads("band=\"SEEK\"");
    t.shows("1.210");
    t.shows("SEEK");
    t.reads("Cancel seek");
    t.tap(Key::Exit);
    assert!(matches!(t.screen(), Screen::Hf(_)), "BACK cancels before leaving HF");
    assert!(t.cmds().contains(&RadioCmd::HfSeekCancel));
    t.live.hf_seek.state = HfSeekState::Cancelled;
    t.wait(100);
    assert!(!t.app.radio.hf_seeking);
    assert_eq!(t.app.set.hf.freq, 121_000, "cancel keeps where the receiver actually stopped");
}

#[test]
fn seek_can_finish_on_its_starting_frequency_and_generation_wraps() {
    use ferrite_core::msg::{HfSeekLive, HfSeekState};
    let mut t = open(255);
    hf_live(&mut t, 255);
    let start = t.app.set.hf.freq;
    t.live.hf_seek = HfSeekLive { generation: 255, state: HfSeekState::NoStation };
    t.wait(100);
    t.hold(Key::Digit(3));
    assert!(t.app.radio.hf_seeking);
    t.live.hf_seek = HfSeekLive { generation: 0, state: HfSeekState::Found };
    t.wait(100);
    assert!(!t.app.radio.hf_seeking);
    assert_eq!(t.app.set.hf.freq, start);
}

#[test]
fn unsuccessful_seek_has_a_reason_and_keeps_the_stopping_frequency() {
    use ferrite_core::msg::{HfSeekLive, HfSeekState};
    for (state, message) in [(HfSeekState::NoStation, "No station in band"),
        (HfSeekState::TimedOut, "Search timed out"), (HfSeekState::Failed, "Receiver error")] {
        let mut t = open(255);
        hf_live(&mut t, 255);
        t.hold(Key::Digit(3));
        t.live.mode = ModeLive::Hf { freq: 171_000, rssi: -110, snr: 0, si4732: true, loading: 255 };
        t.live.hf_seek = HfSeekLive { generation: 1, state };
        t.wait(100);
        assert!(!t.app.radio.hf_seeking);
        assert_eq!(t.app.set.hf.freq, 171_000);
        t.reads(&std::format!("toast \"Seek\" \"{message}\""));
    }
}

#[test]
fn held_hf_arrows_are_spaced_even_with_jitter_and_late_ui_ticks() {
    for key in [Key::Up, Key::Down] {
        let mut t = open(255);
        t.app.tuning.hf_repeat_ms = 200;
        t.app.set.hf.step = 0;
        let start = t.app.set.hf.freq as i32;
        let direction = if key == Key::Up { 1 } else { -1 };
        let began = t.t;
        t.app.key_down(key, began, &t.s);
        // Deadlines follow actual dispatch, not a separate100ms event source. A long stall emits just one step.
        for (elapsed, steps) in [(399, 0), (401, 1), (500, 1), (600, 1), (601, 2),
            (800, 2), (801, 3), (1000, 3), (1001, 4), (1350, 5), (1400, 5), (1549, 5), (1550, 6)] {
            t.t = began + elapsed;
            t.app.tick(t.t, &t.live, &t.s);
            assert_eq!(t.app.set.hf.freq as i32, start + direction * steps * 100,
                "{key:?} after {elapsed}ms: {steps} spaced repeats, no catch-up burst");
        }
        t.app.key_up(key, t.t + 1, &t.s);
        assert_eq!(t.app.set.hf.freq as i32, start + direction * 600, "no extra step on release");
    }
}

#[test]
fn held_hf_arrows_default_to_150ms_and_taps_and_dial_are_immediate() {
    let mut t = open(255);
    let start = t.app.set.hf.freq;
    t.app.set.hf.step = 0;
    let step = 100; // AM's 1kHz step, in 10Hz units
    t.press(Key::Up, 1500);
    assert_eq!(t.app.tuning.hf_repeat_ms, 150);
    assert_eq!(t.app.set.hf.freq, start + 8 * step, "400..1500ms: eight repeats, 150ms apart");
    t.tap(Key::Up);
    assert_eq!(t.app.set.hf.freq, start + 9 * step);
    t.knob(3);
    assert_eq!(t.app.set.hf.freq, start + 12 * step, "the dial is not rate-limited");
}

#[test]
fn hf_menu_exposes_a_saved_30ms_arrow_interval_without_changing_step() {
    let mut t = open(255);
    t.app.set.hf.step = 0;
    t.hold(Key::Menu);
    t.tap(Key::Digit(5));
    t.reads("row 5 \"Arrow repeat\" \"150 ms\" sel");
    t.knob(-20);
    assert_eq!(t.app.tuning.hf_repeat_ms, 30);
    t.tap(Key::Exit);
    let start = t.app.set.hf.freq;
    t.press(Key::Up, 900);
    assert_eq!(t.app.set.hf.freq, start + 17 * 100);
}

/// Tuning's paced Up/Down must not slow options navigation or Left/Right step selection.
#[test]
fn hf_options_and_step_arrows_keep_normal_keyboard_repeat() {
    let mut t = open(255);
    t.app.set.hf.step = 3;
    t.press(Key::Right, 650);
    assert_eq!(t.app.set.hf.step, 0, "Right repeats at400/500/600ms");
    t.hold(Key::Menu);
    t.press(Key::Down, 650);
    assert!(matches!(t.screen(), Screen::Hf(Hf { menu: true, row: 3, .. })), "options still repeat at100ms");
}

/// HF-3, HF-19: the SSB patch streams in behind a bar; BACK cancels, one level back.
#[test]
fn patch_loading() {
    let mut t = open(40);
    assert!(matches!(t.screen(), Screen::Hf(Hf { loaded: false, .. })));
    t.shows("Loading SSB patch");
    t.shows("40 %");
    t.reads("hints \"BACK\" \"Cancel\"");
    t.reads("hf");
    let f = t.app.set.hf.freq;
    t.knob(1);
    t.tap(Key::Up);
    assert_eq!(t.app.set.hf.freq, f, "nothing until it has loaded");
    t.tap(Key::Exit);
    assert_eq!(t.screen(), Screen::Home);
}

/// HF-3, HF-19: entering HF in a sideband with the patch shows the load from the first frame (`hf loading=0`),
/// before the Radio task's first report, and through the power-up and the crystal's wait, until the patch is in
/// (on black the tuned screen showed for a second first: the screen waited for the task's progress). The first
/// sideband after AM loads too; entering in AM, and USB, LSB and CW between them, don't. A load the task never
/// reports gives way after a few seconds.
#[test]
fn sideband_entry_loads_from_the_first_frame() {
    let mut t = T::ready();
    t.dev.selftest.ssb_patch = true;
    t.draw();
    (t.app.set.hf.freq, t.app.set.hf.mode) = (707_400, 4); // 7.074 MHz LSB
    t.live.mode = ModeLive::Off; // the Radio task hasn't had the command yet
    t.open(Dest::HfMode);
    t.reads("hf loading=0");
    t.shows("Loading SSB patch");
    hf_live(&mut t, 0); // the task's 0 as the power-up starts
    t.wait(500);
    t.reads("hf loading=0");
    hf_live(&mut t, 84);
    t.wait(100);
    t.reads("hf loading=84");
    hf_live(&mut t, 255); // in
    t.wait(100);
    t.reads("hf freq=7.07400");
    // USB, LSB, CW between them: no load
    t.tap(Key::Side(2)); // CW
    assert_eq!(hf::mode_name(t.app.set.hf.mode), "CW");
    t.wait(100);
    t.reads("hf freq=7.07400");
    // AM, then the first sideband after it loads, the stale "in" from before still reported
    t.tap(Key::Side(2));
    assert_eq!(hf::mode_name(t.app.set.hf.mode), "AM");
    t.wait(100);
    t.reads("hf freq=");
    t.tap(Key::Side(2));
    assert_eq!(hf::mode_name(t.app.set.hf.mode), "USB");
    t.reads("hf loading=0");
    t.wait(3_000);
    t.reads("hf freq="); // never reported: the tuned screen after the wait
    // entering in AM: no load
    t.hold(Key::Exit);
    t.live.mode = ModeLive::Off;
    t.app.set.hf.mode = hf::AM;
    t.open(Dest::HfMode);
    t.reads("hf freq=");
}

/// HF-3, HF-19: the readback taken right after the key that opens HF mode in a sideband (MENU 0 3, then 3), before
/// any tick or draw, already says the load (`hf loading=0`), and keeps saying it while the Radio task's last
/// report is still the previous session's "in" (on black the readback 0.05 s after the key showed the tuned screen
/// with that report's S3); a progress report from before the command (a load left part way) doesn't end it either:
/// only the task's progress seen, then its end.
#[test]
fn sideband_entry_reads_loading_before_any_tick() {
    for stale in [255, 40] {
        let mut t = T::ready();
        t.dev.selftest.ssb_patch = true;
        t.draw();
        (t.app.set.hf.freq, t.app.set.hf.mode) = (707_400, 4); // 7.074 MHz LSB
        t.live.mode = ModeLive::Off;
        t.taps(&[Key::Menu, Key::Digit(0), Key::Digit(3)]);
        hf_live(&mut t, stale); // the task's last word, from before this entry
        t.app.key_down(Key::Digit(3), t.t, &t.s);
        t.app.key_up(Key::Digit(3), t.t + 50, &t.s);
        let u = t.ui();
        assert!(u.contains("screen Hf"), "{u}");
        let want = if stale < 100 { "hf loading=40" } else { "hf loading=0" };
        assert!(u.contains(want), "stale {stale}, before any tick: {u}");
        t.wait(500);
        t.reads(want);
        hf_live(&mut t, 0); // the task's 0 as the power-up starts
        t.wait(1000);
        t.reads("hf loading=0");
        hf_live(&mut t, 255);
        t.wait(100);
        t.reads("hf freq=7.07400");
    }
}

/// HF-20: with the patch, * goes through AM, USB, LSB, CW (FM only from 18 MHz); SSB shows its BFO, steps and
/// filters.
#[test]
fn ssb_modes() {
    let mut t = open(255);
    assert_eq!(t.screen().mockup(), Some("HfMode.png"));
    t.reads("title=\"HF\"");
    t.shows("SI4732");
    t.shows("SNR 12");
    // HF-12 (decision 349): SIDE2 steps the mode, its row shown a moment
    for (m, step) in [("USB", "5 kHz"), ("LSB", "5 kHz"), ("CW", "5 kHz")] {
        t.tap(Key::Side(2));
        if m == "USB" {
            patch_in(&mut t); // HF-19: the first sideband after AM loads the patch
        }
        assert_eq!(hf::mode_name(t.app.set.hf.mode), m);
        t.shows(m);
        t.shows("MODE   SIDE2 next");
        t.shows(step);
        t.shows("3 kHz");
        t.reads(m);
    }
    t.tap(Key::Side(2));
    assert_eq!(hf::mode_name(t.app.set.hf.mode), "AM", "no FM below 18 MHz");
}

/// VFO-24, HF-12: digits type a frequency in kHz, * puts a point (MHz), * again after a digit past it enters;
/// out of range says so.
#[test]
fn typing_a_frequency() {
    let mut t = open(255);
    for d in [7, 0, 7, 4] {
        t.tap(Key::Digit(d));
    }
    t.shows("Go to 7074 kHz");
    t.reads("hints \"*\" \"Point\" \"OK\" \"Go\" \"BACK\" \"Cancel\"");
    t.tap(Key::Menu);
    assert_eq!(t.app.set.hf.freq, 707_400);
    t.tap(Key::Digit(1));
    t.tap(Key::Digit(4));
    t.tap(Key::Star);
    t.tap(Key::Digit(2));
    t.tap(Key::Digit(5));
    t.shows("Go to 14.25 MHz");
    t.reads("hints \"*/OK\" \"Go\" \"BACK\" \"Cancel\"");
    t.tap(Key::Star);
    assert_eq!(t.app.set.hf.freq, mhz(14) + 25_000);
    t.tap(Key::Digit(9));
    t.tap(Key::Digit(9));
    t.tap(Key::Star);
    t.tap(Key::Menu); // 99. : out of range
    assert_eq!(t.toast(), "HF mode / 0.15 to 64 MHz");
    t.tap(Key::Digit(3));
    t.tap(Key::Left); // cancels
    assert!(matches!(t.screen(), Screen::Hf(Hf { n: 0, .. })));
}

/// HF-14: the options page: step, bandwidth and AGC turn with \u{25c0}\u{25b6} or OK; the recent list opens with OK
/// and # clears it; 0 is the full menu.
#[test]
fn options_page() {
    let mut t = open(255);
    t.hold(Key::Menu);
    assert!(matches!(t.screen(), Screen::Hf(Hf { menu: true, row: 0, .. })));
    t.shows("Full menu");
    t.reads("hints \"Knob\" \"Change\" \"0\" \"Full menu\" \"BACK\" \"Back\"");
    let h0 = t.app.set.hf;
    t.tap(Key::Menu); // the step, one on
    assert_eq!(t.app.set.hf.step, (h0.step + 1) % 4);
    t.tap(Key::Down);
    t.tap(Key::Right);
    assert_eq!(t.app.set.hf.bw, (h0.bw + 1) % 4);
    t.shows("4 kHz");
    t.tap(Key::Digit(3));
    t.knob(1);
    assert_eq!(t.app.set.hf.agc, (h0.agc + 1) % (crate::settings::AGC_MAX + 1));
    t.tap(Key::Up);
    t.tap(Key::Up);
    t.tap(Key::Up); // wraps to Stations
    t.tap(Key::Up); // HF scope
    t.tap(Key::Up); // AC filter
    t.tap(Key::Up); // BFO
    t.tap(Key::Up); // Arrow repeat
    t.tap(Key::Up); // recent list
    assert!(matches!(t.screen(), Screen::Hf(Hf { row: 3, .. })));
    t.tap(Key::Right); // nothing to turn
    t.app.set.hf.recent[0] = 707_400 | 3 << 28;
    t.tap(Key::Hash);
    assert!(matches!(t.screen(), Screen::Confirm(_)), "HF-28.1: asked first");
    t.tap(Key::Menu);
    assert_eq!(t.toast(), "Recent list / cleared");
    assert!(hf::recent(&t.app.set.hf).next().is_none());
    t.tap(Key::Menu);
    assert_eq!(t.name(), Dest::HfRecent.name());
    t.tap(Key::Exit);
    t.hold(Key::Menu);
    t.tap(Key::Digit(0));
    assert_eq!(t.name(), Dest::Advanced.name());
}

/// HF-9, HF-10: from 18 MHz in FM, chip 1 receives: its tag, an S-meter; PTT transmits there; the bandwidth is
/// wide or narrow.
#[test]
fn chip1_range() {
    let mut t = open(255);
    t.app.set.hf.freq = mhz(29) + 60_000;
    t.app.set.hf.mode = hf::FM;
    t.app.set.hf.bw = 0;
    t.wait(100);
    t.shows("chip 1"); // on the step line (HF-15, decision 349)
    t.shows("Wide");
    t.reads("CHIP 1");
    t.hold(Key::Menu);
    t.tap(Key::Down);
    t.tap(Key::Right);
    t.tap(Key::Right); // two bandwidths: back to wide
    assert_eq!(t.app.set.hf.bw, 0);
}

/// HF-10.1 (decision 446): on 15 m, SIDE2 reaches USB on the SI4732 past 18 MHz; going into it says it's an
/// experiment, and the receiver shows as one; PTT refuses there (receive only); past 30 MHz USB isn't offered.
#[test]
fn ssb_past_18_mhz_is_the_si4732_experiment() {
    let mut t = open(255);
    t.app.set.hf.freq = 2_107_400;
    t.app.set.hf.mode = hf::AM;
    t.wait(100);
    t.reads("CHIP 1");
    for _ in 0..4 {
        if t.app.set.hf.mode == hf::USB {
            break;
        }
        t.tap(Key::Side(2));
    }
    assert_eq!(t.app.set.hf.mode, hf::USB, "SIDE2 offers USB on 15 m");
    assert_eq!(t.toast(), "HF >18 MHz / Experimental SSB/CW");
    patch_in(&mut t); // HF-19: the SI4732 in a sideband after chip 1
    t.shows("SI4732 exp");
    t.reads("SI4732 EXP");
    // 1 MHz steps up (SIDE2 held, the knob) to 30 MHz: USB isn't offered there, chip 1 takes it in FM
    t.app.key_down(Key::Side(2), t.t, &t.s);
    t.knob(9);
    t.app.key_up(Key::Side(2), t.t, &t.s);
    assert!(t.app.set.hf.freq >= mhz(30));
    assert_eq!(t.app.set.hf.mode, hf::FM);
    t.wait(100);
    t.reads("CHIP 1");
}

/// NAV-3: SIDE2 held, the knob steps 1 MHz in HF mode too.
#[test]
fn side2_knob_big_step() {
    let mut t = open(255);
    let f = t.app.set.hf.freq;
    t.app.key_down(Key::Side(2), t.t, &t.s);
    t.knob(1);
    t.app.key_up(Key::Side(2), t.t, &t.s);
    assert_eq!(t.app.set.hf.freq, f + 100_000);
}

/// HF-32: hold SIDE1 outside any band in USB goes to the amateur band below.
#[test]
fn band_down_from_outside_the_bands() {
    let mut t = open(255);
    t.tap(Key::Side(2)); // USB
    t.app.set.hf.freq = mhz(16);
    t.hold(Key::Side(1));
    assert_eq!(t.app.set.hf.freq, 1_407_400, "20 m's start");
}

/// CHAN-26: an HF channel recalled while in HF mode tunes there and says so.
#[test]
fn recall_in_hf_mode() {
    let mut t = open(255);
    let c = crate::chan::channel(40, 0, 707_400, "FT8 40", crate::slot::DEFAULT_CFG);
    hf::recall(&mut t.app, &c);
    assert_eq!(t.app.set.hf.freq, 707_400);
    assert_eq!(t.name(), "HF mode");
    assert!(t.toast().starts_with("HF mode / "), "{}", t.toast());
}

/// SAFE-22.1 (decision 510, ferrite#94): the relay guard refused a switch: the screen says so, once per refusal,
/// and nothing is sent again on its own.
#[test]
fn relay_guard_says_why() {
    let mut t = open(255);
    t.cmds();
    t.live.relay_held = t.live.relay_held.wrapping_add(1);
    t.wait(100);
    assert_eq!(t.toast(), "Relay / wait a moment, then retune");
    assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. })), "no retune of its own");
    t.wait(4000);
    assert_ne!(t.toast(), "Relay / wait a moment, then retune", "shown once");
}

#[test]
fn station_catalogue_arrows_tune_and_ok_opens_receiver_options() {
    let mut t = open(255);
    let before = t.app.set.hf.freq;
    t.cmds();
    t.hold(Key::Digit(5));
    assert!(matches!(t.screen(), Screen::Stations(_)));
    t.shows("Date/time not set"); // first open defaults to Now, including before the clock is available
    t.tap(Key::Star); t.wait(25_000); // build the All + receiver-mode filter for this session
    for _ in 0..3 { t.tap(Key::Down); }
    let Screen::Stations(list) = t.screen() else { panic!() };
    let chosen = list.selected_freq(&t.app).unwrap();
    assert!(t.app.hf_station_index.tuned.is_some(), "arrows choose a playing entry, including shared frequencies");
    assert_eq!(t.app.set.hf.freq, chosen);
    let cmds = t.cmds();
    if chosen != before { assert!(cmds.iter().any(|c| matches!(c, RadioCmd::Hf { .. }))); }
    hf_live(&mut t, 255); t.wait(100);
    t.tap(Key::Menu);
    assert!(matches!(t.screen(), Screen::Hf(Hf { menu: true, .. })));
    t.tap(Key::Exit);
    assert!(matches!(t.screen(), Screen::Stations(_)), "options return to the resident list");
    assert_eq!(t.app.set.hf.freq, chosen);
    hf_live(&mut t, 255); t.wait(100);
    t.tap(Key::VfoMem);
    assert_eq!(t.name(), "HF memories");
    t.tap(Key::VfoMem);
    assert!(matches!(t.screen(), Screen::Hf(Hf { menu: false, .. })));
    t.tap(Key::VfoMem);
    let Screen::Stations(restored) = t.screen() else { panic!() };
    t.hides("Date/time not set"); // the explicit All choice survives a view switch
    assert_eq!(restored.selected_freq(&t.app), Some(chosen), "view switches preserve the tuned row and viewport");
    t.hold(Key::Menu);
    assert!(matches!(t.screen(), Screen::Hf(Hf { menu: true, .. })));
    t.tap(Key::Exit);
    assert!(matches!(t.screen(), Screen::Stations(_)), "options return to the list");
    t.hold(Key::Menu); t.tap(Key::Digit(9)); t.tap(Key::Menu);
    assert!(matches!(t.screen(), Screen::Stations(_)), "HF options row 9 opens the same list");
    t.tap(Key::Exit);
    assert!(matches!(t.screen(), Screen::Hf(_)));
}

#[test]
fn hf_view_switches_do_not_grow_the_back_stack_or_restart_the_receiver() {
    let mut t = open(255);
    let back = t.app.back;
    t.cmds();
    for _ in 0..12 {
        t.tap(Key::VfoMem);
        assert!(matches!(t.screen(), Screen::Stations(_)));
        t.tap(Key::VfoMem);
        assert_eq!(t.name(), "HF memories");
        t.tap(Key::VfoMem);
        assert!(matches!(t.screen(), Screen::Hf(_)));
    }
    assert_eq!(t.app.back, back);
    assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. })), "view switches must not interrupt reception");
    t.tap(Key::Exit);
    assert!(!hf::in_hf(&t.app));
}

#[test]
fn hf_station_now_explains_a_missing_clock_and_clears_the_notice_when_time_arrives() {
    let mut t = open(255);
    t.app.sat_clock(None, false, None);
    t.hold(Key::Digit(5));
    t.shows("Date/time not set");
    t.shows("Now needs a valid clock.");
    t.shows("Hold MENU, then 0 6 6");
    t.reads("Date/time not set");
    t.app.sat_clock(Some(ferrite_core::gps::unix_time(41226, 225356).unwrap()), false, None);
    t.wait(1000);
    t.hides("Date/time not set");
    let picture = t.fb.px.clone();
    t.app.redraw_all(); t.draw();
    assert_eq!(t.fb.px, picture, "restored rows must erase every pixel of the empty notice");
    t.app.sat_clock(None, false, None);
    t.wait(100);
    t.shows("Date/time not set");
    t.tap(Key::Star);
    t.hides("Date/time not set");
}

#[test]
fn hf_rf_history_survives_both_readback_modes_and_fits_a_ble_live_line() {
    let mut t = open(255);
    t.wait(600);
    let radio = t.readback().into_iter().find(|l| l.starts_with("hfrf ")).unwrap();
    assert!(radio.contains(" y=73 "));
    t.hold(Key::Menu);
    assert!(!t.readback().iter().any(|l| l.starts_with("hfrf ")), "options must not be covered by the graph");
    t.tap(Key::Exit);
    t.hold(Key::Digit(5)); t.wait(600);
    let structured = t.readback().into_iter().find(|l| l.starts_with("hfrf ")).unwrap();
    let data = structured.split_whitespace().find(|w| w.starts_with("data=")).unwrap();
    assert!(data.starts_with("data=p"));
    assert!(data.len() > 6, "real receiver samples must be available");
    assert!(data[6..].bytes().all(|b| b == b'b'), "-80 dBm is the actual receiver history");
    let mut compact = [0u8; 256];
    let n = ferrite_core::liveview::compact(structured.as_bytes(), &mut compact);
    assert_eq!(core::str::from_utf8(&compact[..n]).unwrap(), structured, "no graph metadata may be truncated for BLE");
    let mut line = crate::term::cmd::Line::new();
    let mut found = false;
    for i in 0..48 {
        if !crate::uistate::line_all(&mut t.app, &t.s, &t.dev, &t.live, true, i, &mut line) { break; }
        if line.as_bytes().starts_with(b"hfrf ") { assert_eq!(line.as_bytes(), structured.as_bytes()); found = true; }
    }
    assert!(found, "the text-based Console mirror needs the same history snapshot");
}

/// HF-3, HF-19: every entry on a sideband shows the load from the first readback, before any tick or draw: enter
/// in LSB, the load, leave (hold BACK, as the link presses it), enter again in LSB. On black (bbf98b6) the second
/// entry's first readback showed the tuned screen while the Radio task streamed the patch.
#[test]
fn sideband_reentry_reads_loading_before_any_tick() {
    use crate::remote::Press;
    let mut t = T::ready();
    t.dev.selftest.ssb_patch = true;
    t.draw();
    (t.app.set.hf.freq, t.app.set.hf.mode) = (710_000, 4); // 7.1 MHz LSB
    for round in 0..3 {
        t.live.mode = ModeLive::Off;
        t.taps(&[Key::Menu, Key::Digit(0), Key::Digit(3)]);
        t.app.key_down(Key::Digit(3), t.t, &t.s);
        t.app.key_up(Key::Digit(3), t.t + 50, &t.s);
        let u = t.ui();
        assert!(u.contains("hf loading=0"), "entry {round}, before any tick: {u}");
        patch_in(&mut t);
        t.wait(500);
        t.reads("hf freq=7.10000");
        t.app.remote_press(9, Press::Long, 1, t.t, &t.s).unwrap(); // hold BACK over the link
        for _ in 0..15 {
            t.t += 100;
            let l = t.live;
            t.app.tick(t.t, &l, &t.s);
        }
        assert_eq!(t.screen(), Screen::Home, "round {round}: home");
        t.draw();
    }
}

#[test]
fn catalogue_sideband_entry_starts_at_five_khz_and_same_mode_tunes_keep_the_selected_step() {
    let mut t = open(255);
    for mode in [hf::USB, hf::LSB, 5] {
        hf::tune_recent(&mut t.app, 710_000, mode);
        patch_in(&mut t);
        t.reads("step=\"5 kHz\"");
        t.app.set.hf.step = 2; // an explicit 100 Hz selection
        hf::tune_recent(&mut t.app, 710_100, mode);
        hf_live(&mut t, 255); t.wait(100);
        t.reads("step=\"100 Hz\"");
    }
}
