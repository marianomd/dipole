mod common;
use common::Radio;
use ferrite_core::{freq::mhz, keys::Key, msg::ModeLive};

/// HF records at the end of a partly filled codeplug must not walk the empty tail for each list row.
/// The radio must keep servicing the receiver's 500 ms lease while this screen is visible.
#[test]
fn hf_memory_frames_bound_flash_reads_with_a_sparse_tail() {
    use ferrite_app::{chan::{channel, ChanWrite, ChannelStore}, slot::{SlotCfg, DEFAULT_CFG}};
    use std::{cell::RefCell, rc::Rc};
    let mut r = Radio::new();
    for num in 0..244 {
        let hf = num >= 239;
        let ch = channel(num, 0, if hf { 710_000 + (num as u32 - 239) * 100 } else { 14_652_000 },
            if hf { "HF memory" } else { "Local" }, SlotCfg { mode: if hf { 3 } else { 0 }, ..DEFAULT_CFG });
        assert!(r.sim.store().queue_write(ChanWrite::Put { ch, from: None }));
        r.wait(50);
    }
    r.wait(3000);
    let peak = Rc::new(RefCell::new(0u64));
    let reads = r.sim.store().nor().reads;
    let state = Rc::new(RefCell::new(reads));
    let (max, prev) = (peak.clone(), state.clone());
    r.rec = Some(Box::new(move |sim| {
        let reads = sim.store().nor().reads;
        let delta = reads - *prev.borrow();
        let peak = (*max.borrow()).max(delta);
        *max.borrow_mut() = peak;
        *prev.borrow_mut() = reads;
    }));
    r.run("menu 0 3 3; wait 3s; press VM; press VM; wait 3s; press OK; wait 3s");
    r.expect_screen("HF memories");
    eprintln!("HF memory peak flash reads per UI frame: {}", peak.borrow());
    assert!(*peak.borrow() < 4000, "a single UI frame performed {} flash reads", peak.borrow());
}

#[test]
fn hf_catalogue_arrows_tune_immediately_and_vm_keeps_the_tuned_station() {
    let mut r = Radio::new();
    r.sim.app_mut().settings_mut().tz = 11; // UTC-3, the radio's existing local-time setting
    r.sim.set_clock(ferrite_core::gps::unix_time(41226, 190600).unwrap() as u64);
    r.run("menu 0 3 3; wait 3s; hold 5");
    r.expect_screen("HF stations");
    r.expect_text("UTC-3");
    r.expect_text("Now");
    r.press(Key::Star); // choose All explicitly before testing unfiltered scrolling
    r.expect_text("UTC-3");
    r.wait(25_000); // the full catalogue is filtered in bounded background slices
    r.expect_no_text("Filtering stations...");
    let before = match r.sim.radio().live.mode { ModeLive::Hf { freq, .. } => freq, _ => panic!("HF receiver") };
    r.press(Key::Right); // one page of five visible stations
    // Several programmes can share a frequency; keep moving until the next actual frequency.
    for _ in 0..20 {
        r.press(Key::Down);
        if r.sim.app().settings().hf.freq != before { break; }
    }
    r.wait(3000);
    let scrolled = r.text();
    r.sim.app_mut().redraw_all();
    r.wait(20);
    assert_eq!(r.text(), scrolled, "scroll preserves both the displayed pixels and readable text positions");
    let selected = r.sim.app().settings().hf.freq;
    assert_ne!(selected, before, "arrows tune immediately, without an extra OK: {}", r.text());
    assert!(matches!(r.sim.radio().live.mode, ModeLive::Hf { freq, .. } if freq == selected));
    if let Some(dir) = std::env::var_os("FERRITE_HF_STATION_SHOTS") {
        let p = std::path::Path::new(&dir); std::fs::create_dir_all(p).unwrap();
        ferrite_sim::save_rgb(&r.sim.screen_rgb(), 240, 320, &p.join("hf-stations.png"));
    }
    r.press(Key::Star).wait(25_000);
    r.expect_text("Now");
    if let Some(dir) = std::env::var_os("FERRITE_HF_STATION_SHOTS") {
        ferrite_sim::save_rgb(&r.sim.screen_rgb(), 240, 320, &std::path::Path::new(&dir).join("hf-stations-now.png"));
    }
    r.press(Key::Menu).wait(600);
    assert!(matches!(r.sim.app().screen(), ferrite_app::Screen::Hf(h) if h.menu), "OK opens the tuned receiver's options");
    r.press(Key::Exit);
    r.expect_screen("HF stations");
    assert!(matches!(r.sim.radio().live.mode, ModeLive::Hf { .. }));
    let tuned = r.sim.app().settings().hf.freq;
    r.press(Key::VfoMem);
    r.expect_screen("HF memories");
    r.press(Key::VfoMem);
    r.expect_screen("HF mode");
    r.press(Key::VfoMem);
    r.expect_screen("HF stations");
    assert_eq!(r.sim.app().settings().hf.freq, tuned);
    r.hold(Key::Menu).press(Key::Exit);
    r.expect_screen("HF stations");
    r.press(Key::Exit);
    r.expect_screen("HF mode");
}

#[test]
fn hf_memory_tabs_keep_listening_while_browsing_zones_and_saving() {
    use ferrite_app::{chan::{channel, ChanWrite, ChannelStore, NO_ZONE}, slot::{SlotCfg, DEFAULT_CFG}};
    let mut r = Radio::new();
    for (num, zone, freq, mode, name) in [(100, 0, 607_000, 2, "Shortwave"), (101, 2, 707_400, 4, "Evening net"), (102, NO_ZONE, 90900, 2, "Medium wave")] {
        assert!(r.sim.store().queue_write(ChanWrite::Put { ch: channel(num, zone, freq, name, SlotCfg { mode, ..DEFAULT_CFG }), from: None }));
        r.wait(500);
    }
    r.run("menu 0 3 3; wait 3s; hold 5; press VM; wait 1s");
    r.expect_screen("HF memories"); r.expect_text("Shortwave"); r.expect_text("Evening net");
    let before = r.sim.app().settings().hf.freq;
    r.press(Key::Down); assert_eq!(r.sim.app().settings().hf.freq, before);
    r.press(Key::Menu).wait(600);
    assert_eq!((r.sim.app().settings().hf.freq, r.sim.app().settings().hf.mode), (707_400, 4));
    r.expect_text("Evening net RX");
    r.press(Key::Star).knob(2).press(Key::Menu).wait(600);
    r.expect_screen("HF memories"); r.expect_no_text("Shortwave");
    assert_eq!(r.sim.app().settings().hf.freq, 707_400);
    r.knob(1); r.expect_text("Evening net");
    if let Some(dir) = std::env::var_os("FERRITE_HF_STATION_SHOTS") {
        let p = std::path::Path::new(&dir); std::fs::create_dir_all(p).unwrap();
        ferrite_sim::save_rgb(&r.sim.screen_rgb(), 240, 320, &p.join("hf-memories.png"));
        r.press(Key::Star);
        ferrite_sim::save_rgb(&r.sim.screen_rgb(), 240, 320, &p.join("hf-memory-zones.png"));
        r.press(Key::Exit);
    }
    r.hold(Key::Digit(9)); r.expect_screen("Save as channel"); r.expect_text("Evening net");
    r.press(Key::Up).press(Key::Menu).wait(500); r.expect_screen("HF memories");
    r.press(Key::VfoMem); r.expect_screen("HF mode"); r.expect_text("Evening net");
    r.press(Key::VfoMem); r.expect_screen("HF stations");
    r.press(Key::VfoMem); r.expect_screen("HF memories");
    r.press(Key::Hash); r.expect_screen("HF memories");
    assert_eq!(r.sim.app().settings().hf.freq, 707_400);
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
fn hf_memory_editor_moves_a_record_with_abc_and_keeps_the_receiver_and_home_slot() {
    use ferrite_app::{chan::{channel, ChanWrite, ChannelStore}, slot::{SlotCfg, DEFAULT_CFG}};
    let mut r = Radio::new();
    r.sim.app_mut().settings_mut().menu_timeout = 1;
    let original = channel(100, 0, 607_000, "Shortwave", SlotCfg { mode: 2, ..DEFAULT_CFG });
    assert!(r.sim.store().queue_write(ChanWrite::Put { ch: original, from: None })); r.wait(500);
    let original = r.sim.store().get(100).unwrap(); // compare the actual stored representation
    let home = r.sim.app().slot_state(0).freq;
    r.run("menu 0 3 3; wait 3s; press VM; press VM; press OK"); r.expect_screen("HF memories");
    let heard = r.sim.app().settings().hf.freq;
    r.hold(Key::Slot); r.expect_screen("Channel editor");
    r.knob(1).wait(500);
    assert_eq!(r.sim.store().get(100), Some(ferrite_app::chan::Channel { zone: 1, ..original }));
    assert_eq!(r.sim.app().slot_state(0).freq, home);
    assert_eq!(r.sim.app().settings().hf.freq, heard);
    if let Some(dir) = std::env::var_os("FERRITE_HF_STATION_SHOTS") {
        let p = std::path::Path::new(&dir); std::fs::create_dir_all(p).unwrap();
        ferrite_sim::save_rgb(&r.sim.screen_rgb(), 240, 320, &p.join("hf-memory-editor.png"));
    }
    r.wait(3000); r.expect_screen("Channel editor");
    r.wait(8000); r.expect_screen("HF memories");
    assert!(matches!(r.sim.radio().live.mode, ModeLive::Hf { freq, .. } if freq == heard));
    r.press(Key::VfoMem); r.expect_screen("HF mode");
    r.press(Key::VfoMem); r.expect_screen("HF stations");
    r.press(Key::VfoMem); r.expect_screen("HF memories");
    let image = r.sim.flash_image();
    let reloaded = Radio::with(ferrite_sim::simcore::Stored::Image(image));
    assert_eq!(reloaded.sim.store().get(100), Some(ferrite_app::chan::Channel { zone: 1, ..original }));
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
