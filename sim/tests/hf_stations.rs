mod common;
use common::Radio;
use ferrite_core::{freq::mhz, keys::Key, msg::ModeLive};

#[test]
fn hf_catalogue_browses_without_retune_and_ok_tunes_only_the_chosen_entry() {
    let mut r = Radio::new();
    r.sim.app_mut().settings_mut().tz = 11; // UTC-3, the radio's existing local-time setting
    r.sim.set_clock(ferrite_core::gps::unix_time(41226, 190600).unwrap() as u64);
    r.run("menu 0 3 3; wait 3s; hold 5");
    r.expect_screen("HF stations");
    r.expect_text("UTC-3");
    r.expect_text("Now");
    r.press(Key::Star); // choose All explicitly before testing unfiltered scrolling
    r.expect_text("local");
    let before = match r.sim.radio().live.mode { ModeLive::Hf { freq, .. } => freq, _ => panic!("HF receiver") };
    r.knob(8);
    r.wait(3000);
    let scrolled = r.text();
    r.sim.app_mut().redraw_all();
    r.wait(20);
    assert_eq!(r.text(), scrolled, "scroll preserves both the displayed pixels and readable text positions");
    assert!(matches!(r.sim.radio().live.mode, ModeLive::Hf { freq, .. } if freq == before), "browsing must not retune the receiver");
    if let Some(dir) = std::env::var_os("FERRITE_HF_STATION_SHOTS") {
        let p = std::path::Path::new(&dir); std::fs::create_dir_all(p).unwrap();
        ferrite_sim::save_rgb(&r.sim.screen_rgb(), 240, 320, &p.join("hf-stations.png"));
    }
    r.press(Key::Star).wait(6000);
    r.expect_text("Now");
    if let Some(dir) = std::env::var_os("FERRITE_HF_STATION_SHOTS") {
        ferrite_sim::save_rgb(&r.sim.screen_rgb(), 240, 320, &std::path::Path::new(&dir).join("hf-stations-now.png"));
    }
    r.press(Key::Menu).wait(600);
    r.expect_screen("HF stations");
    assert!(matches!(r.sim.radio().live.mode, ModeLive::Hf { .. }));
    let tuned = r.sim.app().settings().hf.freq;
    r.press(Key::VfoMem);
    r.expect_screen("HF mode");
    r.press(Key::VfoMem);
    r.expect_screen("HF stations");
    assert_eq!(r.sim.app().settings().hf.freq, tuned);
    r.hold(Key::Menu).press(Key::Exit);
    r.expect_screen("HF stations");
    r.run("hold OK; type 9; press OK");
    r.expect_screen("HF stations");
    r.press(Key::Exit);
    r.expect_screen("HF mode");
}

#[test]
fn keyboard_low_band_stays_on_the_home_beken_vfo() {
    let mut r = Radio::new();
    r.run("type 6*000; wait 400ms");
    r.expect_screen("Home");
    assert_eq!(r.sim.app().slot_state(0).freq, mhz(6));
    assert!(!matches!(r.sim.radio().live.mode, ModeLive::Hf { .. }));
    r.run("menu 0 2 1; press UP; press OK");
    assert!(matches!(r.sim.app().screen(), ferrite_app::Screen::Browse(b) if b.view == 9));
}

#[test]
fn hf_station_name_has_its_own_line_and_follows_the_current_schedule() {
    let mut r = Radio::new();
    r.sim.app_mut().settings_mut().tz = 11;
    r.sim.set_clock(ferrite_core::gps::unix_time(41226, 190600).unwrap() as u64);
    r.run("menu 0 3 3; wait 3s; type 1*620; press OK; wait 11s; type 6*000; press OK; wait 11s; type 1*620; press OK");
    r.expect_text("Radio Rebelde");
    r.expect_text("Recent");
    if let Some(dir) = std::env::var_os("FERRITE_HF_STATION_SHOTS") {
        ferrite_sim::save_rgb(&r.sim.screen_rgb(), 240, 320, &std::path::Path::new(&dir).join("hf-station-name.png"));
    }
    r.hold(Key::Digit(5));
    r.expect_screen("HF stations");
    r.expect_text("24 h");
    r.expect_text("Now");
    r.expect_no_text("21:00-21:00");
    if let Some(dir) = std::env::var_os("FERRITE_HF_STATION_SHOTS") {
        r.wait(12000); // finish the Now index and fill the receiver history for the documentation capture
        ferrite_sim::save_rgb(&r.sim.screen_rgb(), 240, 320, &std::path::Path::new(&dir).join("hf-stations-24h.png"));
        ferrite_sim::save_rgb(&r.sim.screen_rgb(), 240, 320, &std::path::Path::new(&dir).join("hf-stations-playing.png"));
    }
    r.press(Key::Exit);
    r.run("type 1*602; press OK");
    r.expect_no_text("Scandinavian Weekend R.");
    r.sim.set_clock(ferrite_core::gps::unix_time(51226, 100000).unwrap() as u64);
    r.wait(600);
    r.expect_text("Scandinavian Weekend R.");
}
