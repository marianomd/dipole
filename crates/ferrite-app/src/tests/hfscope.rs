use super::*;
use crate::screens::{activity::Mode, nav::Dest, scope};
use ferrite_core::msg::{HfScopeLive, ModeLive};

fn open() -> T {
    let mut t = T::new();
    t.open(Dest::HfMode);
    t.wait(300);
    t.cmds();
    scope::open_hf(&mut t.app);
    t
}

#[test]
fn hf_scope_nests_without_powercycling_hf_and_restores_on_back() {
    let mut t = open();
    let saved = t.app.set.hf;
    assert!(matches!(t.app.screen(), Screen::Scope(s) if s.hf));
    assert_eq!(t.app.radio.mode, Mode::Hf);
    let commands = t.cmds();
    assert!(commands.contains(&RadioCmd::HfScopeCfg(t.app.hf_scope_cfg)));
    assert!(commands.contains(&RadioCmd::HfScope { centre: saved.freq, on: true }));
    assert!(!commands.iter().any(|c| matches!(c, RadioCmd::Hf { .. } | RadioCmd::Sweep { .. })));
    t.tap(Key::Right);
    t.tap(Key::Side(1));
    assert!(t.cmds().contains(&RadioCmd::HfScopeListen { freq: saved.freq + 500 }));
    t.tap(Key::PTT);
    assert!(matches!(t.app.screen(), Screen::Scope(s) if s.hf));
    assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Transmit { on: true, .. })));
    t.tap(Key::Exit);
    assert!(matches!(t.app.screen(), Screen::Scope(s) if s.hf && s.listen == 0));
    assert!(t.cmds().contains(&RadioCmd::HfScopeListen { freq: 0 }));
    t.tap(Key::Exit);
    assert!(matches!(t.app.screen(), Screen::Hf(_)));
    assert_eq!(t.app.set.hf, saved);
    let commands = t.cmds();
    assert!(commands.contains(&RadioCmd::HfScope { centre: 0, on: false }));
    assert!(!commands.iter().any(|c| matches!(c, RadioCmd::Hf { .. })));
}

#[test]
fn hf_scope_lease_restarts_both_layers_and_home_stops_hf() {
    let mut t = open();
    t.cmds();
    t.live.lease_drops = 1;
    t.wait(100);
    let commands = t.cmds();
    assert!(commands.iter().any(|c| matches!(c, RadioCmd::Hf { on: true, .. })));
    assert!(commands.iter().any(|c| matches!(c, RadioCmd::HfScope { on: true, .. })));
    t.hold(Key::Exit);
    assert!(t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { on: false, .. })));
    assert!(!t.app.radio.hf_scope_on);
}

#[test]
fn hf_scope_progress_errors_and_configuration_are_visible_and_safe() {
    let mut t = open();
    let c = t.app.radio.centre;
    let mut bars = [0; ferrite_core::msg::SCOPE_BARS];
    bars[..30].fill(45);
    bars[16] = 80;
    t.live.mode = ModeLive::Scope { centre: c, bars, n: 30, sweeps: 1, listen: 0, open: false };
    t.live.hf_scope = HfScopeLive { at: 20, sweep_ms: 3580, failed: false };
    t.wait(100);
    t.tap(Key::Side(2));
    assert!(t.cmds().contains(&RadioCmd::HfScopeListen { freq: c + 500 }));
    t.live.hf_scope.failed = true;
    let mut fb = FrameBuffer::new();
    t.render(&mut fb);
    let old = t.app.hf_scope_cfg;
    t.app.hf_scope_cfg.step = 50_000;
    t.app.hf_scope_cfg.bars = 120;
    scope::hf_settings_changed(&mut t.app);
    assert_eq!(t.app.hf_scope_cfg, old, "an unavailable span leaves the running acquisition coherent");
    t.app.hf_scope_cfg.bars = 60;
    scope::hf_settings_changed(&mut t.app);
    assert!(matches!(t.app.screen(), Screen::Scope(s) if s.hf && s.listen == 0));
    assert!(t.cmds().iter().any(|c| matches!(c, RadioCmd::HfScopeCfg(c) if c.bars == 60)));
}

#[test]
fn hf_scope_refuses_bk_and_unavailable_spans() {
    let mut t = T::new();
    t.open(Dest::HfMode);
    t.app.set.hf.freq = 2_840_000;
    t.app.set.hf.mode = 0;
    t.cmds();
    scope::open_hf(&mut t.app);
    assert!(!matches!(t.app.screen(), Screen::Scope(_)));
    assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::HfScope { on: true, .. })));
}

#[test]
fn hf_scope_keeps_sideband_bfo_and_receive_preferences() {
    for mode in 3..=5 {
        let mut t = T::new();
        t.open(Dest::HfMode);
        t.app.radio.ssb_patch = true;
        t.app.set.hf.freq = 710_053;
        t.app.set.hf.mode = mode;
        t.app.set.hf.bfo = -275;
        t.app.set.hf.agc = 4;
        t.app.set.hf.bw = 2;
        let saved = t.app.set.hf;
        scope::open_hf(&mut t.app);
        t.cmds();
        t.tap(Key::Side(1));
        t.tap(Key::Side(1));
        t.tap(Key::Exit);
        assert_eq!(t.app.set.hf, saved);
        assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. } | RadioCmd::SiOpts(_))));
    }
}

#[test]
fn hf_scope_numeric_centre_uses_hf_range_without_changing_the_listening_vfo() {
    let mut t = open();
    let saved = t.app.set.hf.freq;
    t.cmds();
    for key in [Key::Digit(0), Key::Digit(7), Key::Star, Key::Digit(1), Key::Digit(1), Key::Menu] { t.tap(key); }
    assert!(matches!(t.app.screen(), Screen::Scope(s) if s.hf));
    assert_eq!(t.app.radio.centre, 711_000);
    assert_eq!(t.app.set.hf.freq, saved);
    assert!(t.cmds().contains(&RadioCmd::HfScope { centre: 711_000, on: true }));
}

#[test]
fn hf_scope_gain_and_shortcuts_keep_the_hf_receiver_and_settings() {
    let mut t = open();
    let saved = t.app.set.hf;
    let cfg = t.app.hf_scope_cfg;
    t.cmds();
    t.tap(Key::Up);
    assert!(matches!(t.app.screen(), Screen::Scope(s) if s.hf && s.lo != 0));
    t.tap(Key::Digit(2));
    t.tap(Key::Digit(5));
    t.tap(Key::Digit(9));
    assert!(matches!(t.app.screen(), Screen::Scope(s) if s.hf && s.lo == 0));
    t.tap(Key::Digit(1));
    assert_ne!(t.app.hf_scope_cfg.bars, cfg.bars);
    t.tap(Key::Digit(3));
    assert_ne!(t.app.hf_scope_cfg.step, cfg.step);
    assert_eq!(t.app.set.hf, saved);
    assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. } | RadioCmd::Sweep { .. })));
}

#[test]
fn hf_scope_direct_destination_starts_hf_once_and_has_one_back_level() {
    let mut t = T::new();
    t.open(Dest::HfScope);
    assert!(matches!(t.app.screen(), Screen::Scope(s) if s.hf));
    let commands = t.cmds();
    assert_eq!(commands.iter().filter(|c| matches!(c, RadioCmd::Hf { on: true, .. })).count(), 1);
    t.tap(Key::Exit);
    assert!(matches!(t.app.screen(), Screen::Hf(_)));
    assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. })));
    t.tap(Key::Exit);
    assert!(matches!(t.app.screen(), Screen::Home));
    assert_eq!(t.cmds().iter().filter(|c| matches!(c, RadioCmd::Hf { on: false, .. })).count(), 1);
}

#[test]
fn hf_scope_ignores_previous_bk_scope_while_the_receiver_starts() {
    let mut t = open();
    let mut bars = [0; ferrite_core::msg::SCOPE_BARS];
    bars[20] = 100;
    t.live.mode = ModeLive::Scope { centre: 14_652_000, bars, n: 60, sweeps: 12, listen: 0, open: false };
    t.wait(100);
    assert!(matches!(t.app.screen(), Screen::Scope(s) if s.hf && s.peak == 255));
    t.tap(Key::Side(2));
    assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::HfScopeListen { freq } if *freq != 0)));
}

#[test]
fn hf_scope_open_from_its_settings_reuses_the_graph() {
    let mut t = open();
    t.open(Dest::Sub(3, 9));
    t.cmds();
    t.open(Dest::HfScope);
    assert!(matches!(t.app.screen(), Screen::Scope(s) if s.hf));
    assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::HfScope { .. })));
    t.tap(Key::Exit);
    assert!(matches!(t.app.screen(), Screen::Hf(_)), "one BACK returns to HF");
}

#[test]
fn hf_screen_above_scope_stops_survey_and_back_restarts_sweeping() {
    let mut t = open();
    t.tap(Key::Side(1));
    t.open(Dest::HfMode);
    assert!(!t.app.radio.hf_scope_on);
    assert!(t.cmds().contains(&RadioCmd::HfScope { centre: 0, on: false }));
    t.tap(Key::Exit);
    assert!(matches!(t.app.screen(), Screen::Scope(s) if s.hf && s.listen == 0));
    assert!(t.cmds().iter().any(|c| matches!(c, RadioCmd::HfScope { on: true, .. })));
}
