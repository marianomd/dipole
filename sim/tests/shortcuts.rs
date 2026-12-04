//! LP-1 to LP-3: assign long presses with the real menus, save through the flash store, and use them after
//! a cold boot. Incremental drawing is checked against a full repaint throughout the editing journey.

mod common;

use common::Radio;
use ferrite_core::keys::Key;
use ferrite_sim::simcore::Stored;

#[test]
fn assigned_layout_path_cycles_in_place_without_opening_display_settings() {
    let mut r = Radio::new();
    r.run("menu 0 9 1 3; press 8; press RIGHT; press 7; press 2; home");
    let original = r.sim.app().settings().layout;
    for step in 1..=3 {
        r.hold(Key::Digit(8));
        r.expect_screen("Home");
        assert_eq!(r.sim.app().settings().layout, (original + step) % 3);
        r.expect_text("Layout");
    }
}

#[test]
fn zone_after_rx_menu_persists_and_its_shortcut_cycles_return_and_stay() {
    let mut r = Radio::new();
    r.sim.check_repaint(true);
    r.run("menu 0 1 6 9; expect text \"Zone after RX\"; expect text \"Return\"");
    screenshot(&r, "zone-after-rx-return");
    r.run("press RIGHT; expect text \"Stay\"");
    screenshot(&r, "zone-after-rx-stay");
    r.home();
    r.wait(3500);
    let image = r.sim.flash_image();
    assert!(r.sim.repaint_misses.is_empty(), "{:?}", r.sim.repaint_misses);
    drop(r);
    let mut r = Radio::with(Stored::Image(image));
    r.run("menu 0 1 6 9; expect text \"Stay\"; home");
    r.run("menu 0 9 1 3; press 8; press RIGHT; press 1; press 6; press 9; home");
    r.hold(Key::Digit(8));
    r.expect_screen("Home");
    r.expect_text("Return");
    r.hold(Key::Digit(8));
    r.expect_screen("Home");
    r.expect_text("Stay");
}

#[test]
fn assigned_theme_cycles_in_place_and_persists_after_reboot() {
    let mut r = Radio::new();
    r.sim.check_repaint(true);
    r.run("menu 0 9 1 3; press 6; press RIGHT; press 7; press 1; home");
    let start = ferrite_ui::theme::index(r.sim.app().settings().theme);
    for step in 1..=ferrite_ui::theme::IDS.len() {
        r.hold(Key::Digit(6));
        r.expect_screen("Home");
        assert_eq!(r.sim.app().settings().theme, ferrite_ui::theme::id(start + step));
    }
    r.hold(Key::Digit(6));
    let selected = r.sim.app().settings().theme;
    r.wait(3500);
    let image = r.sim.flash_image();
    assert!(r.sim.repaint_misses.is_empty(), "{:?}", r.sim.repaint_misses);
    drop(r);
    let mut r = Radio::with(Stored::Image(image));
    assert_eq!(r.sim.app().settings().theme, selected);
    r.hold(Key::Digit(6));
    assert_eq!(r.sim.app().settings().theme, ferrite_ui::theme::id(start + 2));
    r.expect_screen("Home");
}

/// Optional inspection artifacts from the same end-to-end journey, without affecting ordinary test runs.
fn screenshot(r: &Radio, name: &str) {
    let Some(dir) = std::env::var_os("LP_SCREENSHOT_DIR") else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let path = std::path::Path::new(&dir).join(format!("{name}.png"));
    let pixels = r.sim.screen_rgb();
    let mut rgb = Vec::with_capacity(480 * 640 * 3);
    for y in 0..640 {
        for x in 0..480 {
            let p = pixels[(y / 2) * 240 + x / 2];
            rgb.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8]);
        }
    }
    let mut png = png::Encoder::new(std::fs::File::create(path).unwrap(), 480, 640);
    png.set_color(png::ColorType::Rgb);
    png.write_header().unwrap().write_image_data(&rgb).unwrap();
}

/// LP-1, LP-2, LP-3: LP8 opens HF after a real flash-store reload. Restoring the factory assignment is
/// persisted too. The editor, the list and both cold boots leave no stale drawing behind.
#[test]
fn assign_lp8_save_reboot_and_restore() {
    let mut r = Radio::new();
    r.sim.check_repaint(true);
    r.run("menu 0 9 1 3; press 8; wait 2s; expect screen \"Shortcut map\"");
    screenshot(&r, "01-long-press-list");
    r.run("press RIGHT; expect screen \"Assign shortcut\"; press 3");
    screenshot(&r, "02-pick-menu-item");
    r.run("press 3; wait 2s; expect screen \"Shortcut map\"; expect text \"LP 8: MENU 0 3 3\"");
    screenshot(&r, "03-lp8-assigned-hf");
    r.wait(2500); // ordinary autosave, without an explicit flush before the simulated power cut
    let image = r.sim.flash_image();
    assert!(r.sim.repaint_misses.is_empty(), "{:?}", r.sim.repaint_misses);
    drop(r);

    let mut r = Radio::with(Stored::Image(image));
    r.sim.check_repaint(true);
    r.run("hold 8; wait 2s; expect screen \"HF mode\"");
    screenshot(&r, "04-lp8-opens-hf");
    r.home();
    r.run("menu 0 9 1 3; press 8; press HASH; wait 2s; expect text \"LP 8: factory action\"");
    r.wait(2500);
    let image = r.sim.flash_image();
    assert!(r.sim.repaint_misses.is_empty(), "{:?}", r.sim.repaint_misses);
    drop(r);

    let mut r = Radio::with(Stored::Image(image));
    r.hold(Key::Digit(8));
    r.expect_screen("Frequency entry");
}

/// LP-1, LP-2: browsing and cancelling a nested target doesn't change the binding or any menu value;
/// a saved option shortcut toggles in place after a cold boot.
#[test]
fn nested_setting_and_cancel_after_reboot() {
    let mut r = Radio::new();
    r.sim.check_repaint(true);
    let before = r.sim.app().settings().key_beep;
    r.run("menu 0 9 1 3; press 5; press RIGHT; press 7; press 5; press 1; home; hold 5");
    assert_eq!(r.sim.app().settings().key_beep, !before);
    r.expect_screen("Home");
    r.home();
    r.sim.flush();
    let image = r.sim.flash_image();
    assert!(r.sim.repaint_misses.is_empty(), "{:?}", r.sim.repaint_misses);
    drop(r);
    let mut r = Radio::with(Stored::Image(image));
    r.run("menu 0 9 1 3; press 5; press RIGHT; press 3; press BACK; press BACK; home; hold 5");
    r.expect_screen("Home");
    assert_eq!(r.sim.app().settings().key_beep, before);
}

/// The identified Dipole record saves Zone Watch and LP assignments together through the actual flash store.
#[test]
fn zone_watch_survives_cold_boot_without_overwriting_the_reference_or_lp_map() {
    let mut r = Radio::new();
    // The sample starts an unrelated C range scan for its mock-up; it must not own RF in this journey.
    r.sim.radio_mut().cmd(ferrite_core::msg::RadioCmd::Scan { slot: 2, on: false });
    r.wait(100);
    r.sim.app_mut().set_channel(0, 1, 0, &ferrite_app::sample::Sample::new());
    r.wait(100);
    r.sim.check_repaint(true);
    let reference = *r.sim.app().slot(0);
    r.run("menu 0 9 1 3; press 8; press RIGHT; press 3; press 3; home");
    r.run("menu 0 1 1");
    r.knob(1); // sample starts at A+B+C
    r.expect_text("A+B+C+Zone");
    r.home();
    r.wait(2500);
    assert_eq!(r.sim.app().watch(), 3);
    assert!(r.sim.radio().live.slots[0].scanning);
    assert_eq!(*r.sim.app().slot(0), reference);
    let image = r.sim.flash_image();
    assert!(r.sim.repaint_misses.is_empty(), "{:?}", r.sim.repaint_misses);
    drop(r);

    let mut r = Radio::with(Stored::Image(image));
    r.sim.check_repaint(true);
    assert_eq!(r.sim.app().watch(), 3);
    assert!(r.sim.radio().live.slots[0].scanning, "cold boot actually restarts the borrowed scanner");
    assert_eq!(*r.sim.app().slot(0), reference);
    for mode in [0, 3, 0, 3] {
        r.hold(Key::Digit(4));
        r.wait(500);
        assert_eq!(r.sim.app().watch(), mode);
        assert_eq!(*r.sim.app().slot(0), reference, "on/off keeps the saved reference");
        assert_eq!(r.sim.radio().live.slots[0].scanning, mode >= 3, "zone scans start and stop with the chosen mode");
    }
    r.run("hold 8; wait 2s; expect screen \"HF mode\"");
    assert!(r.sim.repaint_misses.is_empty(), "{:?}", r.sim.repaint_misses);
}

/// Zone Watch is not the Scan tool. SD2 keeps its original tool and never replaces the chosen watch;
/// factory LP4 toggles; an explicitly assigned MENU 0 1 1 cycles the modes.
#[test]
fn zone_watch_stays_background_and_scan_does_not_replace_lp4_selection() {
    let mut r = Radio::new();
    r.sim.radio_mut().cmd(ferrite_core::msg::RadioCmd::Scan { slot: 2, on: false });
    r.wait(100);
    r.sim.app_mut().set_channel(0, 1, 0, &ferrite_app::sample::Sample::new());
    r.wait(100);
    r.sim.check_repaint(true);
    r.run("menu 0 1 1");
    r.knob(1);
    r.home();
    r.wait(500);
    r.run("expect text \"ZW\"; expect no text \"SCN\"; expect no text \"scanning\"");
    r.run("press SIDE2; expect screen \"Scan\"");
    assert_eq!(r.sim.app().watch(), 3);
    r.run("press SIDE2; home; wait 500ms; expect text \"ZW\"; expect no text \"SCN\"");
    assert_eq!(r.sim.app().watch(), 3);
    r.hold(Key::Digit(4));
    assert_eq!(r.sim.app().watch(), 0);
    r.hold(Key::Digit(4));
    assert_eq!(r.sim.app().watch(), 3);
    r.run("menu 0 9 1 3; press 4; press RIGHT; press 1; press 1; home; hold 4");
    r.expect_text("Zone only");
    assert_eq!(r.sim.app().watch(), 4);
    assert!(r.sim.repaint_misses.is_empty(), "{:?}", r.sim.repaint_misses);
}

#[test]
fn zone_only_cold_boot_lp4_and_sd2_preserve_mode_and_reference() {
    let mut r = Radio::new();
    r.sim.radio_mut().cmd(ferrite_core::msg::RadioCmd::Scan { slot: 2, on: false });
    r.wait(100);
    r.sim.app_mut().set_channel(0, 1, 0, &ferrite_app::sample::Sample::new());
    r.wait(100);
    r.sim.check_repaint(true);
    let references = core::array::from_fn::<_, 3, _>(|s| *r.sim.app().slot(s as u8));
    r.run("menu 0 9 1 3; press 8; press RIGHT; press 3; press 3; home");
    r.run("menu 0 1 1");
    r.knob(2);
    r.expect_text("Zone only");
    r.run("home; wait 2500ms; expect text \"ZO\"; expect no text \"SCN\"");
    let image = r.sim.flash_image();
    assert!(r.sim.repaint_misses.is_empty(), "{:?}", r.sim.repaint_misses);
    drop(r);
    let mut r = Radio::with(Stored::Image(image));
    r.sim.check_repaint(true);
    assert_eq!(r.sim.app().watch(), 4);
    for (s, reference) in references.iter().enumerate() { assert_eq!(r.sim.app().slot(s as u8), reference); }
    r.run("hold 4; wait 500ms; hold 4; wait 500ms; expect text \"ZO\"");
    assert_eq!(r.sim.app().watch(), 4);
    r.run("press SIDE2; expect screen \"Scan\"; press SIDE2; home; wait 500ms; expect text \"ZO\"");
    assert_eq!(r.sim.app().watch(), 4);
    r.run("hold 8; wait 2s; expect screen \"HF mode\"");
    assert!(r.sim.repaint_misses.is_empty(), "{:?}", r.sim.repaint_misses);
}

#[test]
fn watch_reference_navigation_and_back_hit_list_are_stable() {
    let mut r = Radio::new();
    r.sim.radio_mut().cmd(ferrite_core::msg::RadioCmd::Scan { slot: 2, on: false });
    r.sim.radio_mut().quiet = true;
    r.wait(100);
    r.sim.app_mut().set_channel(0, 1, 0, &ferrite_app::sample::Sample::new());
    r.wait(100);
    r.sim.check_repaint(true);
    let reference = *r.sim.app().slot(0);
    r.run("menu 0 1 1");
    r.knob(2);
    r.run("home; wait 800ms; press UP; wait 100ms; expect text \"ZO\"; expect no text \"SCN\"; expect no text \"ZP\"");
    assert_ne!(r.sim.app().slot(0), &reference);
    r.run("press DOWN; wait 100ms; expect no text \"SCN\"; expect no text \"ZP\"");
    assert_eq!(r.sim.app().slot(0), &reference);
    r.run("wait 800ms; expect text \"watch\"; press BACK; expect text \"Watch hits\"");
    assert_eq!(r.sim.app().watch(), 4);
    assert!(r.sim.radio().live.slots[0].scanning, "opening watch hits keeps RF running");
    r.run("press BACK; expect screen \"Home\"; wait 100ms");
    assert_eq!(r.sim.app().watch(), 4);
    assert!(r.sim.radio().live.slots[0].scanning, "returning from watch hits keeps RF running");
    assert_eq!(r.sim.app().slot(0), &reference);
    assert!(r.sim.repaint_misses.is_empty(), "{:?}", r.sim.repaint_misses);
}

#[test]
fn back_from_slots_reopens_manual_scan_and_back_on_scan_stops_it() {
    let mut r = Radio::new();
    r.sim.radio_mut().cmd(ferrite_core::msg::RadioCmd::Scan { slot: 2, on: false });
    r.sim.radio_mut().quiet = true;
    r.wait(100);
    r.run("press SIDE2; expect screen \"Scan\"; hold BACK; expect screen \"Home\"; wait 100ms");
    assert!(r.sim.radio().live.slots[0].scanning);
    r.run("press BACK; expect screen \"Scan\"; press BACK; expect screen \"Home\"; wait 100ms");
    assert!(!r.sim.radio().live.slots[0].scanning);
}

#[test]
fn received_watch_hits_return_home_without_stopping_either_zone_mode() {
    for mode in [3, 4] {
        let mut r = Radio::new();
        r.sim.radio_mut().cmd(ferrite_core::msg::RadioCmd::Scan { slot: 2, on: false });
        r.sim.radio_mut().quiet = true;
        r.sim.app_mut().set_channel(0, 1, 0, &ferrite_app::sample::Sample::new());
        r.sim.app_mut().set_watch(mode);
        r.wait(1200);
        r.sim.check_repaint(true);
        let reference = *r.sim.app().slot(0);
        r.sim.radio_mut().carrier_on = 1;
        r.wait(800);
        assert!(r.sim.radio().live.slots[0].hits > 0, "a real simulated scan hit precedes navigation");
        r.run("press BACK; expect text \"Watch hits\"; expect text \"Home\"; press BACK; expect screen \"Home\"");
        assert_eq!(r.sim.app().watch(), mode);
        assert_eq!(*r.sim.app().slot(0), reference);
        assert!(r.sim.radio().live.slots[0].scanning);
        r.sim.radio_mut().carrier_on = 0;
        r.wait(3500);
        let checks = r.sim.radio().live.scan_checks[0];
        r.wait(1000);
        assert!(r.sim.radio().live.scan_checks[0].wrapping_sub(checks) > 0);
        assert_eq!(r.sim.app().watch(), mode);
        r.run("press BACK; expect text \"Watch hits\"; expect no text \"None yet\"; press BACK; expect screen \"Home\"");
        assert!(r.sim.repaint_misses.is_empty(), "{} repaint misses", r.sim.repaint_misses.len());
    }
}

#[test]
fn scan_rate_is_visible_in_zone_watch_and_dedicated_scan_without_hiding_the_clock() {
    let mut r = Radio::new();
    r.sim.radio_mut().cmd(ferrite_core::msg::RadioCmd::Scan { slot: 2, on: false });
    r.sim.radio_mut().quiet = true;
    r.wait(100);
    r.sim.app_mut().set_channel(0, 1, 0, &ferrite_app::sample::Sample::new());
    r.wait(100);
    r.sim.check_repaint(true);
    r.run("menu 0 1 1");
    r.knob(2);
    r.run("home; wait 2500ms; expect text \"ZO\"; expect text \"f/s\"; expect text \"19:\"");
    assert!(r.text().split_whitespace().any(|word| word.strip_suffix("f/s").and_then(|n| n.parse::<u16>().ok()).is_some_and(|n| n > 0)), "zone checks must reach the visible rate");
    screenshot(&r, "10-zone-scan-rate");
    r.run("press SIDE2; expect screen \"Scan\"; wait 2500ms; expect text \"f/s\"; expect text \"19:\"");
    assert!(r.text().split_whitespace().any(|word| word.strip_suffix("f/s").and_then(|n| n.parse::<u16>().ok()).is_some_and(|n| n > 0)), "range checks must reach the visible rate");
    screenshot(&r, "11-dedicated-scan-rate");
    r.run("press BACK; wait 300ms; expect screen \"Home\"; expect no text \"f/s\"; expect text \"19:\"");
    assert!(r.sim.repaint_misses.is_empty(), "{} repaint misses", r.sim.repaint_misses.len());
}

#[test]
fn am_dwell_changes_real_scan_rate_and_survives_cold_boot() {
    let mut r = Radio::new();
    r.sim.radio_mut().cmd(ferrite_core::msg::RadioCmd::Scan { slot: 2, on: false });
    r.sim.radio_mut().quiet = true;
    r.wait(100);
    r.sim.check_repaint(true);
    r.run("menu 0 1 1");
    r.knob(-2);
    r.run("press OK; home; menu 0 1 6 5; expect text \"AM dwell\"; expect text \"50 ms\"");
    r.knob(-6);
    r.expect_text("20 ms");
    // Use the existing AM memory profiles, the same path used by SD2 and background Zone Watch.
    r.sim.app_mut().set_channel(0, 3, 0, &ferrite_app::sample::Sample::new());
    r.run("home; press SIDE2; wait 500ms");
    assert!(r.sim.radio().live.slots[0].scanning);
    let before = r.sim.radio().live.scan_checks[0];
    r.wait(1000);
    let fast = r.sim.radio().live.scan_checks[0].wrapping_sub(before);
    r.run("press BACK; menu 0 1 6 5; press #; expect text \"50 ms\"; home; press SIDE2; wait 500ms");
    let before = r.sim.radio().live.scan_checks[0];
    r.wait(1000);
    let slow = r.sim.radio().live.scan_checks[0].wrapping_sub(before);
    assert!(slow > 0 && fast > slow * 3 / 2, "backend rate must follow the control: fast={fast}, slow={slow}");
    r.run("press BACK; menu 0 1 6 5");
    r.knob(-6);
    r.expect_text("20 ms");
    r.sim.flush();
    let image = r.sim.flash_image();
    assert!(r.sim.repaint_misses.is_empty(), "{} repaint misses", r.sim.repaint_misses.len());
    let mut rebooted = Radio::with(Stored::Image(image));
    rebooted.run("menu 0 1 6 5; expect text \"20 ms\"");
}

#[test]
fn hf_arrow_repeat_is_saved_from_hf_options() {
    let mut r = Radio::new();
    r.run("menu 0 3 3; wait 3s; hold OK; press 5; expect text \"150 ms\"");
    let common = *r.sim.app().settings();
    r.knob(-20);
    r.expect_text("30 ms");
    assert_eq!(*r.sim.app().settings(), common);
    r.run("home");
    r.sim.flush();
    let image = r.sim.flash_image();
    let mut rebooted = Radio::with(Stored::Image(image));
    rebooted.run("menu 0 3 3; wait 3s; hold OK; press 5; expect text \"30 ms\"; press #; expect text \"150 ms\"");
    rebooted.knob(100);
    rebooted.expect_text("1000 ms");
    rebooted.run("press #; expect text \"150 ms\"");
}

#[test]
fn zone_only_pauses_in_vfo_and_resumes_the_channel_zone_without_changing_its_selection() {
    let mut r = Radio::new();
    r.sim.radio_mut().cmd(ferrite_core::msg::RadioCmd::Scan { slot: 2, on: false });
    r.sim.radio_mut().quiet = true;
    r.sim.app_mut().set_channel(0, 1, 0, &ferrite_app::sample::Sample::new());
    r.wait(100);
    r.sim.check_repaint(true);
    r.run("menu 0 1 1");
    r.knob(2);
    r.run("home; wait 1500ms; expect text \"ZO\"; expect text \"Repeaters (5)\"; expect text \"f/s\"");
    let reference = *r.sim.app().slot(0);
    r.run("press VM; wait 800ms; expect text \"ZP\"; expect no text \"f/s\"; expect no text \"watch\"");
    assert_eq!(r.sim.app().watch(), 4);
    assert!(!r.sim.app().slot(0).on_channel());
    assert_eq!(r.sim.app().slot(0).zone, reference.zone);
    assert_eq!(r.sim.radio().live.slots[0].freq, reference.vfo);
    assert!(r.sim.radio().live.slots.iter().all(|s| !s.scanning));
    let checks = r.sim.radio().live.scan_checks;
    r.wait(1500);
    assert_eq!(r.sim.radio().live.scan_checks, checks, "no hidden zone is checked while the slot is a VFO");
    r.run("press VM; wait 1500ms; expect text \"ZO\"; expect text \"Repeaters (5)\"; expect text \"f/s\"");
    assert_eq!(r.sim.app().slot(0), &reference);
    assert!(r.sim.radio().live.slots[0].scanning);
    r.run("press SLOT; press VM; wait 800ms"); // B's retained channel becomes a plain UHF VFO.
    assert!(!r.sim.app().slot(1).on_channel());
    assert!(r.sim.radio().live.slots.iter().all(|s| !s.scanning));
    r.run("press SLOT; wait 800ms; expect no text \"f/s\""); // C was already an airband VFO.
    assert!(!r.sim.app().slot(2).on_channel());
    assert_eq!(r.sim.app().watch(), 4);
    assert!(r.sim.radio().live.slots.iter().all(|s| !s.scanning));
    assert!(r.sim.repaint_misses.is_empty(), "{} repaint misses", r.sim.repaint_misses.len());
    screenshot(&r, "13-zone-only-airband-vfo");
}

#[test]
fn am_dwell_edit_keeps_zone_watch_running_when_returning_home() {
    for mode in [3, 4] {
        let mut r = Radio::new();
        r.sim.radio_mut().cmd(ferrite_core::msg::RadioCmd::Scan { slot: 2, on: false });
        r.sim.radio_mut().quiet = true;
        r.sim.app_mut().set_channel(0, 3, 0, &ferrite_app::sample::Sample::new());
        r.sim.app_mut().set_watch(mode);
        r.wait(1500);
        let reference = *r.sim.app().slot(0);
        let mut dwell = 50;
        for (n, next) in [70, 10, 30, 200, 50].into_iter().enumerate() {
            r.run("menu 0 1 6 5");
            r.knob((next - dwell) / 5);
            dwell = next;
            if n % 2 == 0 { r.hold(Key::Exit); } else {
                for _ in 0..6 {
                    if matches!(r.sim.app().screen(), ferrite_app::Screen::Home) { break; }
                    r.press(Key::Exit);
                }
            }
            r.expect_screen("Home");
            r.wait(1500);
            assert_eq!(r.sim.app().watch(), mode);
            assert_eq!(*r.sim.app().slot(0), reference);
            assert!(r.sim.radio().live.slots[0].scanning, "mode={mode}, dwell={next}: backend stopped");
            let before = r.sim.radio().live.scan_checks[0];
            r.wait(1000);
            assert!(r.sim.radio().live.scan_checks[0].wrapping_sub(before) > 0, "mode={mode}, dwell={next}: no RF checks");
            assert!(r.text().split_whitespace().any(|w| w.strip_suffix("f/s").and_then(|n| n.parse::<u16>().ok()).is_some_and(|n| n > 0)), "mode={mode}, dwell={next}: missing throughput");
        }
    }
}
