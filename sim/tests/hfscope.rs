mod common;
use common::Radio;
use ferrite_core::keys::Key;
use ferrite_core::msg::{ModeLive, RadioCmd};

fn capture(r: &Radio, name: &str) {
    if let Some(dir) = std::env::var_os("FERRITE_HFSCOPE_SHOTS") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        ferrite_sim::save_rgb(&r.sim.screen_rgb(), 240, 320, &dir.join(format!("{name}.png")));
    }
}

#[test]
fn hf_scope_sweeps_holds_and_returns_to_resident_hf() {
    let mut r = Radio::new();
    r.run("menu 0 3 3; wait 3s; hold OK");
    capture(&r, "hf-scope-options");
    r.run("type 8; press OK; expect screen \"HF scope\"");
    let saved = match r.sim.radio().live.mode {
        ModeLive::Scope { centre, .. } => centre,
        m => panic!("scope not running: {m:?}"),
    };
    r.take_cmds();
    r.wait(8000);
    assert!(matches!(r.sim.radio().live.mode, ModeLive::Scope { sweeps, bars, .. }
        if sweeps > 0 && bars[..30].iter().all(|b| *b > 0)));
    assert!(r.sim.radio().live.hf_scope.sweep_ms > 0);
    capture(&r, "hf-scope-sweep");
    r.press(Key::Right).press(Key::Side(1)).wait(400);
    assert!(matches!(r.sim.radio().live.mode, ModeLive::Scope { listen, open: true, .. } if listen == saved + 500));
    capture(&r, "hf-scope-listen");
    r.press(Key::Exit);
    r.expect_screen("HF scope");
    assert!(matches!(r.sim.radio().live.mode, ModeLive::Scope { listen: 0, .. }));
    r.press(Key::Exit).wait(400);
    r.expect_screen("HF mode");
    assert!(matches!(r.sim.radio().live.mode, ModeLive::Hf { freq, .. } if freq == saved));
    assert!(!r.take_cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. })), "the underlying HF receiver was retained");
}

#[test]
fn hf_scope_settings_keep_the_acquisition_and_back_path() {
    let mut r = Radio::new();
    r.run("menu 0 3 3; wait 3s; hold OK; type 8; press OK; hold OK");
    r.expect_screen("Settings group");
    // Hold MENU opens the scope's acquisition settings; BACK returns to its graph.
    assert!(!matches!(r.sim.radio().live.mode, ModeLive::Off));
    for _ in 0..3 { r.press(Key::Down); } // every acquisition row's help must fit too
    r.press(Key::Exit);
    r.expect_screen("HF scope");
    r.press(Key::Exit).wait(400);
    r.expect_screen("HF mode");
}

#[test]
fn hf_scope_menu_opens_from_home_with_a_resident_hf_receiver() {
    let mut r = Radio::new();
    r.take_cmds();
    r.run("menu 0 3 9 4; wait 3s; expect screen \"HF scope\"");
    assert_eq!(r.take_cmds().iter().filter(|c| matches!(c, RadioCmd::Hf { on: true, .. })).count(), 1);
    r.press(Key::Exit).wait(400);
    r.expect_screen("HF mode");
    assert!(!r.take_cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. })));
}
