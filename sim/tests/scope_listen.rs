mod common;
use common::Radio;
use ferrite_core::keys::Key;
use ferrite_core::msg::ModeLive;

#[test]
fn manual_listen_hears_a_quiet_marker_and_stops_on_request() {
    let mut r = Radio::new();
    // The marker has no synthetic carrier. Listen must still open, until explicitly stopped.
    r.run("hold 1; type 147200; wait 1s; press SIDE1; wait 3s");
    r.expect_screen("Scope").expect_text("Monitor");
    assert!(matches!(r.sim.radio().live.mode, ModeLive::Scope { listen: 14_720_000, open: true, .. }));
    if let Some(dir) = std::env::var_os("FERRITE_SCOPE_SHOTS") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        ferrite_sim::save_rgb(&r.sim.screen_rgb(), 240, 320, &dir.join("scope-monitor.png"));
    }
    r.press(Key::Side(1));
    assert!(matches!(r.sim.radio().live.mode, ModeLive::Scope { listen: 0, open: false, .. }));
}

#[test]
fn scope_listen_audio_menu_selects_original_squelch_or_open_audio() {
    let mut r = Radio::new();
    r.menu("0 3 1").expect_text("Listen audio").expect_text("Open");
    r.type_("7").knob(1).expect_text("Squelch");
    if let Some(dir) = std::env::var_os("FERRITE_SCOPE_SHOTS") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        ferrite_sim::save_rgb(&r.sim.screen_rgb(), 240, 320, &dir.join("scope-listen-audio.png"));
    }
    r.run("home; hold 1; type 147200; wait 1s; press SIDE1; wait 1s");
    r.expect_text("Quiet");
    assert!(matches!(r.sim.radio().live.mode, ModeLive::Scope { listen: 14_720_000, open: false, .. }));
    r.menu("0 3 1").type_("7").knob(1).expect_text("Open");
    r.run("home; hold 1; type 147200; wait 1s; press SIDE1; wait 1s");
    r.expect_text("Monitor");
    assert!(matches!(r.sim.radio().live.mode, ModeLive::Scope { listen: 14_720_000, open: true, .. }));
}
