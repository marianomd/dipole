//! Screenshot regression: every screen the simulator's jump list offers, and home in each layout and theme,
//! drawn by the firmware's own UI code at 240 x 320 and compared pixel for pixel with the goldens in
//! `sim/golden/`. Each screen starts from a fresh radio at a fixed time, so the fake radio's traffic and the clock
//! are the same on every run.
//!
//! A difference fails the test and writes `target/golden-diff/<name>.png`: the new screen dimmed, with the
//! changed pixels in magenta. When a change is meant, bless it:
//!
//! ```text
//! FERRITE_BLESS=1 cargo test -p ferrite-sim --test golden
//! ```
//!
//! which rewrites the goldens that changed (and adds new ones); review them in the commit like any other change.

mod common;

use common::Radio;
use ferrite_sim::simcore::{jump_names, Event};
use std::path::{Path, PathBuf};

const W: usize = 240;
const H: usize = 320;

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("golden")
}

fn diff_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/golden-diff")
}

fn bless() -> bool {
    std::env::var_os("FERRITE_BLESS").is_some_and(|v| v != "0")
}

/// A name for a file: "D6 Status page" -> "d6-status-page".
fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

fn write_png(path: &Path, px: &[u32]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let data: Vec<u8> = px.iter().flat_map(|&c| [(c >> 16) as u8, (c >> 8) as u8, c as u8]).collect();
    let mut enc = png::Encoder::new(std::fs::File::create(path).unwrap(), W as u32, H as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_compression(png::Compression::Best);
    enc.write_header().unwrap().write_image_data(&data).unwrap();
}

fn read_png(path: &Path) -> Option<Vec<u32>> {
    let dec = png::Decoder::new(std::fs::File::open(path).ok()?);
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    assert_eq!((info.width as usize, info.height as usize, info.color_type), (W, H, png::ColorType::Rgb), "{}", path.display());
    Some(buf[..info.buffer_size()].chunks(3).map(|p| (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32).collect())
}

/// Compares `px` with the golden `name`; returns a failure line, or None. Blessing writes the golden instead.
fn check(name: &str, px: &[u32]) -> Option<String> {
    let path = golden_dir().join(format!("{name}.png"));
    let old = read_png(&path);
    if old.as_deref() == Some(px) {
        return None;
    }
    if bless() {
        write_png(&path, px);
        println!("blessed {name}");
        return None;
    }
    let Some(old) = old else {
        return Some(format!("{name}: no golden (run with FERRITE_BLESS=1 to add it)"));
    };
    let changed = old.iter().zip(px).filter(|(a, b)| a != b).count();
    let diff: Vec<u32> = old.iter().zip(px).map(|(&a, &b)| if a != b { 0xFF00FF } else { (b >> 2) & 0x3F3F3F }).collect();
    let out = diff_dir().join(format!("{name}.png"));
    write_png(&out, &diff);
    write_png(&diff_dir().join(format!("{name}.new.png")), px);
    Some(format!("{name}: {changed} pixels differ (see {})", out.display()))
}

/// A screen of the jump list on a fresh radio, a second after it opened.
fn shot_jump(i: usize) -> Vec<u32> {
    let mut r = Radio::new();
    r.sim.jump(i);
    r.wait(1000);
    r.sim.screen_rgb()
}

/// Home in layout `layout` (0-2) and theme `theme` (0 dark, 1 daylight, 2 night red, 3 cyberpunk, 4 Colour in
/// colour `color`).
fn shot_home(layout: u8, theme: u8, color: u8) -> Vec<u32> {
    let mut r = Radio::new();
    r.sim.app_mut().settings_mut().theme = theme;
    r.sim.app_mut().settings_mut().theme_color = color;
    for _ in 0..layout {
        r.event(Event::Layout);
    }
    r.home();
    r.wait(1000);
    r.sim.screen_rgb()
}

/// Every screen as reviewed, pixel for pixel: the goldens hold the approved look, so a change to the fonts and
/// sizes (DISP-6), the corners (DISP-19) or the centring of text in boxes (DISP-20) fails here until it is
/// reviewed and blessed.
#[test]
fn every_screen_matches_its_golden() {
    let names: Vec<String> = jump_names().collect();
    let mut failures = Vec::new();
    for (i, n) in names.iter().enumerate() {
        let name = format!("{:03}-{}", i, slug(n));
        failures.extend(check(&name, &shot_jump(i)));
    }
    assert!(failures.is_empty(), "{} of {} screens changed:\n{}", failures.len(), names.len(), failures.join("\n"));
}

#[test]
fn hf_receive_controls_and_fast_am_are_visible_without_moving_the_tuner() {
    let mut r = Radio::new();
    r.run("menu 0 3 3; wait 3s; press SIDE2; wait 3s; down SIDE1; knob 5; up SIDE1");
    r.expect_text("BFO +125 Hz");
    assert!(!r.text().contains("S1+knob"), "the modifier hint belongs in the reference grid");
    let frequency = r.sim.app().settings().hf.freq;
    assert_eq!(frequency, 958_000);
    let pixels = r.sim.screen_rgb();
    r.sim.app_mut().redraw_all();
    r.wait(20);
    let fresh = r.sim.screen_rgb();
    assert!(pixels == fresh, "BFO adjustment must retain the same complete receiver image as a fresh draw");
    let digits = (56..94).flat_map(|y| (12..232).map(move |x| y * W + x));
    assert!(digits.filter(|&i| fresh[i] >> 16 & 255 > 100).count() > 300, "the tuned frequency must remain visible after BFO adjustment");
    for i in 0..12 {
        let (x, y) = (5 + (i % 4) * 58, 204 + (i / 4) * 30);
        let edge = pixels[y * W + x + 51];
        let gap = pixels[(y + 28) * W + x + 51];
        assert_ne!(edge, gap, "reference card {i} must have a visible frame");
        for dx in 6..50 {
            assert_eq!(pixels[y * W + x + dx], edge, "text erased card {i}'s top frame at {dx}");
            assert_eq!(pixels[(y + 27) * W + x + dx], edge, "text erased card {i}'s bottom frame at {dx}");
            assert_eq!(pixels[(y + 28) * W + x + dx], gap, "text painted in card {i}'s row gap");
        }
    }
    let mut failures = Vec::new();
    failures.extend(check("hf-bfo-manual", &r.sim.screen_rgb()));
    r.run("hold OK; press 6");
    r.expect_text("+125 Hz");
    failures.extend(check("hf-bfo-options", &r.sim.screen_rgb()));
    r.run("press HASH; press BACK");
    assert_eq!(r.sim.app().settings().hf.bfo, 0);
    assert_eq!(r.sim.app().settings().hf.freq, frequency);
    assert!(!r.text().contains("BFO +0 Hz"), "zero correction leaves the recent line free");

    let mut am = Radio::new();
    am.sim.app_mut().settings_mut().hf.recent[0] = 707_400 | 3 << 28;
    am.run("menu 0 3 3; wait 3s; hold 8; wait 3500ms");
    am.expect_text("AC");
    am.expect_text("Recent");
    am.expect_text("7.074");
    failures.extend(check("hf-ac-filter", &am.sim.screen_rgb()));
    am.run("press BACK; menu 0 1 6 8; knob 1");
    am.expect_text("Fast");
    failures.extend(check("am-scan-fast", &am.sim.screen_rgb()));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn channel_editor_delete_and_cancel_match_their_goldens() {
    let mut r = Radio::new();
    r.run("press VM; hold SLOT");
    r.expect_screen("Channel editor");
    let mut failures = Vec::new();
    failures.extend(check("channel-editor", &r.sim.screen_rgb()));
    for _ in 0..7 { r.run("press DOWN"); }
    r.expect_text("Delete channel");
    failures.extend(check("channel-editor-delete", &r.sim.screen_rgb()));
    r.run("press OK");
    r.expect_screen("Confirm");
    r.expect_text("Calling 2 m");
    failures.extend(check("channel-editor-delete-confirm", &r.sim.screen_rgb()));
    r.run("press BACK");
    r.expect_screen("Channel editor");
    r.expect_text("Calling 2 m");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn home_layouts_and_themes_match_their_goldens() {
    let mut failures = Vec::new();
    for layout in 0..3u8 {
        // Use the stable identifier; Dipole retains its existing palettes at IDs 4–13.
        use ferrite_ui::theme::COLOR;
        let all = [(0, 0, "dark"), (1, 0, "daylight"), (2, 0, "night"), (3, 0, "cyber"), (COLOR, 0, "phosphor"), (COLOR, 1, "amber"), (COLOR, 2, "aurora"), (COLOR, 3, "ice"), (COLOR, 4, "plasma"), (COLOR, 5, "neon"), (COLOR, 6, "xenon"), (COLOR, 7, "sodium"), (COLOR, 8, "radium"), (COLOR, 9, "ultraviolet")];
        for (theme, color, tname) in all {
            let name = format!("home-layout{layout}-{tname}");
            failures.extend(check(&name, &shot_home(layout, theme, color)));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn open_fsk_terminal_from_stations_has_stable_text_options_and_pause() {
    let mut r = Radio::new();
    r.run("menu 0 3 3; wait 3s; press VM; press HASH; wait 3s");
    r.expect_screen("RTTY/FSK");
    let mut failures = Vec::new();
    failures.extend(check("rtty-auto-search", &r.sim.screen_rgb()));
    let epoch = r.sim.app().rtty_capture(&r.sim.radio().live).epoch;
    r.sim.app_mut().rtty_event(epoch, ferrite_core::rtty::FORMAT | ferrite_core::rtty::Config::NEW.format());
    r.sim.app_mut().rtty_event(epoch, ferrite_core::rtty::TONE | 2125);
    r.sim.app_mut().rtty_event(epoch, ferrite_core::rtty::STATE | ferrite_core::rtty::Status::Locked as u16);
    for &b in b"TEST RTTY 1234\r\nOPEN WEATHER BULLETIN\r\nWIND 180 AT 10\r\nEND OF TEST\r\n" { r.sim.app_mut().rtty_heard(epoch, b); }
    r.wait(100);
    failures.extend(check("rtty-open-text", &r.sim.screen_rgb()));
    let incremental = r.sim.screen_rgb(); r.sim.app_mut().redraw_all(); r.wait(20);
    assert_eq!(incremental, r.sim.screen_rgb(), "received text must repaint identically");
    r.run("hold OK");
    failures.extend(check("rtty-auto-options", &r.sim.screen_rgb()));
    r.run("knob -1; press 2; knob 1");
    failures.extend(check("rtty-options", &r.sim.screen_rgb()));
    let options = r.sim.screen_rgb(); r.sim.app_mut().redraw_all(); r.wait(20);
    assert_eq!(options, r.sim.screen_rgb(), "options must clear the previous receiver page");
    r.run("press BACK; press OK");
    r.expect_text("Paused");
    failures.extend(check("rtty-paused", &r.sim.screen_rgb()));
    r.run("press STAR; press BACK; press BACK");
    r.expect_screen("HF stations");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// No text on the goldens' screens is cut off unasked (ferrite-ui's `clipcheck`): every screen of the jump
/// list and home in each layout and theme, all the cuts listed at once. (Every [`Radio`] also checks its own when
/// dropped, so each journey checks the screens it passes through.)
#[test]
fn no_text_is_cut_off() {
    let mut all = Vec::new();
    for (i, n) in jump_names().enumerate() {
        let mut r = Radio::new();
        r.sim.jump(i);
        r.wait(1000);
        all.extend(ferrite_ui::clipcheck::take().into_iter().map(|c| format!("{n}: {c}")));
    }
    for layout in 0..3u8 {
        for theme in 0..5u8 {
            let mut r = Radio::new();
            r.sim.app_mut().settings_mut().theme = theme;
            for _ in 0..layout {
                r.event(Event::Layout);
            }
            r.home();
            r.wait(1000);
            all.extend(ferrite_ui::clipcheck::take().into_iter().map(|c| format!("home layout {layout} theme {theme}: {c}")));
        }
    }
    all.dedup();
    assert!(all.is_empty(), "{} texts cut off:\n{}", all.len(), all.join("\n"));
}

/// HELP-1 to HELP-6, SELF-9: About's pages, ▶ by ▶ from About: System, the manual's QR code and the key card pages.
#[test]
fn help_pages_match_their_goldens() {
    let about = jump_names().position(|n| n.ends_with("About")).expect("About in the jump list");
    let mut failures = Vec::new();
    for (i, name) in ["system", "manual", "home-keys", "side-keys", "shortcuts", "menu-numbers", "leds"].iter().enumerate() {
        let mut r = Radio::new();
        r.sim.jump(about);
        r.wait(200);
        for _ in 0..=i {
            r.press(ferrite_core::keys::Key::Right);
        }
        r.wait(1000);
        failures.extend(check(&format!("help-{name}"), &r.sim.screen_rgb()));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// TSRCH-13, TSRCH-16: the tone hint on the active slot's card (the T event: a station sending 88.5 where the
/// slot has 100.0), and quick settings' Tones row offering it.
#[test]
fn tone_hint_matches_its_goldens() {
    let mut r = Radio::new();
    r.home();
    r.event(Event::ToneHint);
    r.wait(1000);
    let mut failures = Vec::new();
    failures.extend(check("tone-hint-home", &r.sim.screen_rgb()));
    r.press(ferrite_core::keys::Key::Menu);
    r.press(ferrite_core::keys::Key::Digit(4));
    r.wait(1000);
    failures.extend(check("tone-hint-quick", &r.sim.screen_rgb()));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// BCR-26.1, BCR-26.2, BCR-26.3, BCR-26.6, BCR-27, BCR-28: slot A tuned to 100.5 MHz plays broadcast FM: its card with
/// the full radio text, stereo and SNR; 99.1 (no radio text: the station name); slot B tuned in too takes it ("WFM on B"
/// on A); quick settings and the other two layouts with the broadcast slot.
#[test]
fn broadcast_slot_matches_its_goldens() {
    use ferrite_core::keys::Key;
    let mut failures = Vec::new();
    let mut r = Radio::new();
    r.home();
    r.event(Event::FmStation);
    r.wait(3000);
    failures.extend(check("bcast-home", &r.sim.screen_rgb()));
    r.press(Key::Menu).wait(1000);
    failures.extend(check("bcast-quick", &r.sim.screen_rgb()));
    r.home();
    r.event(Event::FmStation); // 99.1: the station name only
    r.wait(3000);
    failures.extend(check("bcast-home-ps", &r.sim.screen_rgb()));
    r.press(Key::Slot);
    r.event(Event::FmStation); // B to 100.5: the broadcast moves to B
    r.wait(3000);
    failures.extend(check("bcast-home-handover", &r.sim.screen_rgb()));
    for l in 1..3 {
        r.event(Event::Layout);
        r.home().wait(1000);
        failures.extend(check(&format!("bcast-layout{l}"), &r.sim.screen_rgb()));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// MODE-5 (decision 115): single + scope with B playing broadcast and A active: the strip sweeps around A.
#[test]
fn strip_beside_broadcast_matches_its_golden() {
    use ferrite_core::keys::Key;
    let mut r = Radio::new();
    r.event(Event::Layout);
    r.press(Key::Slot).event(Event::FmStation).wait(1000);
    r.press(Key::Slot).press(Key::Slot).wait(2000);
    if let Some(f) = check("bcast-strip", &r.sim.screen_rgb()) {
        panic!("{f}");
    }
}

/// HOME-15: quick mute's state word in each layout: A (active, the large card) muted with \*, and B muted while
/// its fake carrier is on ("RX muted" on a compact card or line).
#[test]
fn quick_mute_matches_its_goldens() {
    use ferrite_core::keys::Key;
    let mut failures = Vec::new();
    for l in 0..3u8 {
        let mut r = Radio::new();
        for _ in 0..l {
            r.event(Event::Layout);
        }
        r.home();
        r.press(Key::Slot).press(Key::Star).press(Key::Slot).press(Key::Slot).press(Key::Star);
        // B's fake carrier: 20-22 s of every 25.
        while !r.sim.radio().live.slots[1].squelch_open {
            r.wait(20);
        }
        r.wait(1000);
        failures.extend(check(&format!("mute-layout{l}"), &r.sim.screen_rgb()));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// HOME-17: the quick menu over home (hold *), in dark and in night red (PTT B in the menu turns it on).
#[test]
fn quick_menu_matches_its_goldens() {
    use ferrite_core::keys::{Key, PTT_B};
    let mut r = Radio::new();
    r.home();
    r.hold(Key::Star).wait(300);
    let mut failures: Vec<String> = check("quick-menu", &r.sim.screen_rgb()).into_iter().collect();
    r.press(Key::Ptt(PTT_B)).wait(300);
    failures.extend(check("quick-menu-night-red", &r.sim.screen_rgb()));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The same screen drawn twice from scratch is the same: the goldens can only change when the code does.
#[test]
fn shots_are_deterministic() {
    assert_eq!(shot_jump(0), shot_jump(0));
    let n = jump_names().count();
    assert_eq!(shot_jump(n / 2), shot_jump(n / 2));
}

/// CHAN-27 to CHAN-30: the zones page with location (B active on Repeaters: its chip, the places in the preview),
/// on the Nearby row (its preview), and with the GPS off and no fixed position (the plain list, no places); CHAN-34.1,
/// CHAN-34.4: on Local (its nearest four), home with B on Local, and Local without a position.
#[test]
fn zones_page_matches_its_goldens() {
    use ferrite_core::keys::Key;
    let mut failures = Vec::new();
    let mut r = Radio::new();
    r.home();
    r.press(Key::Slot); // B, on "Club repeater" in Repeaters
    r.menu("0 2 3").press(Key::Down).wait(1000);
    failures.extend(check("zones-located", &r.sim.screen_rgb()));
    r.press(Key::Up).press(Key::Up).wait(1000);
    failures.extend(check("zones-nearby", &r.sim.screen_rgb()));
    // CHAN-34: Local, the last row (▲ from Nearby), and home with B on it (OK)
    r.press(Key::Up).wait(1000);
    failures.extend(check("zones-local", &r.sim.screen_rgb()));
    r.press(Key::Menu).wait(1000);
    failures.extend(check("home-on-local", &r.sim.screen_rgb()));
    r.sim.app_mut().settings_mut().gps = ferrite_app::settings::GPS_OFF; // no fix, no fixed position: no location anywhere
    r.home();
    r.menu("0 2 3").press(Key::Down).wait(1000);
    failures.extend(check("zones-no-fix", &r.sim.screen_rgb()));
    r.press(Key::Up).press(Key::Up).wait(1000);
    failures.extend(check("zones-local-no-position", &r.sim.screen_rgb()));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// HOME-19: the active channel's distance and direction on home, B active on "Club repeater" (it has a position,
/// the sim a fixed one): right of the small frequency on the watch and single layouts, on the value line on the
/// activity layout.
#[test]
fn home_place_matches_its_goldens() {
    use ferrite_core::keys::Key;
    let mut failures = Vec::new();
    for layout in 0..3u8 {
        let mut r = Radio::new();
        for _ in 0..layout {
            r.event(Event::Layout);
        }
        r.home();
        r.press(Key::Slot).wait(1000); // B, on "Club repeater" in Repeaters
        failures.extend(check(&format!("home-place-layout{layout}"), &r.sim.screen_rgb()));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// PWR-24.7: Low Power Mode's own home (0 7 7 2 On): quiet, receiving (B's fake carrier, B active), and the
/// "Leaving" box half way through the SIDE1 + SIDE2 hold.
#[test]
fn low_power_home_matches_its_goldens() {
    use ferrite_core::keys::Key;
    let mut r = Radio::new();
    r.home();
    r.menu("0 7 7 2").knob(1).wait(6000); // Auto (the default) to On (PWR-24.1); the entering toast gone
    let mut failures: Vec<String> = check("lowpower-quiet", &r.sim.screen_rgb()).into_iter().collect();
    r.press(Key::Slot);
    while !r.sim.radio().live.slots[1].squelch_open {
        r.wait(20);
    }
    r.wait(1500);
    failures.extend(check("lowpower-rx", &r.sim.screen_rgb()));
    r.down(Key::Side(1)).down(Key::Side(2)).wait(500);
    failures.extend(check("lowpower-leaving", &r.sim.screen_rgb()));
    r.up(Key::Side(2)).up(Key::Side(1));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// KEY-11, VFO-26: hold 7 opens the shift's options; hold 8 the offset's amount, typed (7.6 here), all text uncut.
#[test]
fn offset_editors_match_their_goldens() {
    use ferrite_core::keys::Key;
    let mut failures = Vec::new();
    let mut r = Radio::new();
    r.home();
    r.hold(Key::Digit(7)).wait(1500);
    failures.extend(check("offset-hold7", &r.sim.screen_rgb()));
    r.press(Key::Exit).home();
    r.hold(Key::Digit(8)).wait(1500);
    failures.extend(check("offset-hold8", &r.sim.screen_rgb()));
    r.type_("7.6").wait(300);
    failures.extend(check("offset-hold8-typed", &r.sim.screen_rgb()));
    r.press(Key::Menu).wait(1500);
    failures.extend(check("offset-home-7m6", &r.sim.screen_rgb()));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// VFO-4, TX-20.6: the Mode picker's help names FM 25 kHz, NFM 12.5 kHz and WFM broadcast; PTT on a WFM
/// slot says it's broadcast, receive only (the toast, then the refused screen), all text uncut.
#[test]
fn wfm_mode_and_refusal_match_their_goldens() {
    use ferrite_core::keys::Key;
    let mut failures = Vec::new();
    let mut r = Radio::new();
    r.home();
    r.press(Key::Menu).press(Key::Digit(3)).wait(500);
    failures.extend(check("wfm-mode-help", &r.sim.screen_rgb()));
    r.knob(4).wait(300); // FM, NFM, AM, NAM, WFM
    failures.extend(check("wfm-mode-set", &r.sim.screen_rgb()));
    r.home().wait(1500);
    r.sim.key(Key::Ptt(0), true);
    r.wait(300);
    failures.extend(check("wfm-ptt-refused", &r.sim.screen_rgb()));
    r.sim.key(Key::Ptt(0), false);
    r.wait(300);
    failures.extend(check("wfm-ptt-released", &r.sim.screen_rgb()));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// DEC-20.1: C's pager card, small (A active) and large (C active), after the fake system's first page; DEC-21's
/// hint bar says "OK Pages".
#[test]
fn pager_card_matches_its_goldens() {
    use ferrite_core::keys::Key;
    let mut r = Radio::new();
    r.run("menu 0 4 2 2; press OK; home");
    r.wait(26_000);
    let mut failures: Vec<String> = check("pager-card-small", &r.sim.screen_rgb()).into_iter().collect();
    while r.sim.app().active() != 2 {
        r.press(Key::Slot).wait(300);
    }
    r.wait(4000); // the page's toast gone
    failures.extend(check("pager-card-large", &r.sim.screen_rgb()));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// ACARS-4, ACARS-5, ACARS-7: the ACARS list with slot B's strip (#), and one message's page: the two-block message
/// from Air Canada (its airline from the fixture table), then the uplink, and the one with a bad CRC.
#[test]
fn acars_matches_its_goldens() {
    use ferrite_core::keys::Key;
    let at = jump_names().position(|n| n.ends_with("ACARS")).expect("ACARS in the jump list");
    let mut failures = Vec::new();
    let mut r = Radio::new();
    r.sim.jump(at);
    r.wait(200);
    r.press(Key::Hash);
    r.wait(1000);
    failures.extend(check("acars-strip", &r.sim.screen_rgb()));
    r.press(Key::Hash);
    for _ in 0..7 {
        r.press(Key::Down);
    }
    r.press(Key::Menu);
    r.wait(1000);
    failures.extend(check("acars-message", &r.sim.screen_rgb()));
    r.press(Key::Left);
    r.press(Key::Left);
    r.wait(1000);
    failures.extend(check("acars-uplink", &r.sim.screen_rgb()));
    for _ in 0..3 {
        r.press(Key::Left);
    }
    r.wait(1000);
    failures.extend(check("acars-crc-bad", &r.sim.screen_rgb()));
    // ACARS-7.1: the oldest, a ground station's squitter: its airport, station and other frequency
    r.press(Key::Exit);
    for _ in 0..3 {
        r.press(Key::Up);
    }
    r.press(Key::Menu);
    r.wait(1000);
    failures.extend(check("acars-squitter", &r.sim.screen_rgb()));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
