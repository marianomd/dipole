use super::*;
use crate::persist::{Sink, SliceSource};
use crate::screens::cov::T;
use crate::screens::nav::Dest;

fn assign(t: &mut T, digit: u8, path: &[u8]) {
    t.open(Dest::ShortcutMap);
    t.tap(Key::Digit(digit));
    t.tap(Key::Right);
    assert!(matches!(t.screen(), Screen::ShortcutPick(_)));
    for &d in path {
        t.tap(Key::Digit(d));
    }
    assert!(matches!(t.screen(), Screen::Shortcut(s) if s.sel == digit));
}

/// LP-1: the requested LP 8 -> MENU 0 3 3, assigned entirely through the radio's menus. Picking a tool
/// doesn't open it; the long press runs while held and its release doesn't type an 8 into the tool.
#[test]
fn assign_lp8_to_hf_from_menu() {
    let mut t = T::new();
    t.taps(&[Key::Menu, Key::Digit(0), Key::Digit(9), Key::Digit(1), Key::Digit(3)]);
    assert_eq!(t.name(), "Shortcut map");
    t.tap(Key::Digit(8));
    t.tap(Key::Right);
    t.tap(Key::Digit(3));
    t.tap(Key::Digit(3));
    assert_eq!(t.app.lp_shortcuts[8], binding_code(&[3, 3]));
    assert!(matches!(t.screen(), Screen::Shortcut(_)), "choosing HF didn't start it");
    t.wait(3500);
    t.shows("HF mode");
    t.shows("LP 8: MENU 0 3 3");
    t.app.go_home();
    t.down(Key::Digit(8), true);
    t.wait(800);
    assert_eq!(t.name(), "HF mode");
    assert!(t.toast().starts_with("HF mode"), "popup names the assigned target: {}", t.toast());
    t.down(Key::Digit(8), false);
    assert_eq!(t.name(), "HF mode", "release opens no frequency entry");
}

/// Numeric settings retain an editor; selecting a binding never changes the setting.
#[test]
fn scalar_shortcut_focuses_the_setting_without_changing_it() {
    let mut t = T::new();
    let before = *t.app.set;
    assign(&mut t, 5, &[7, 4, 2]);
    assert_eq!(t.app.lp_shortcuts[5], binding_code(&[7, 4, 2]));
    assert_eq!(*t.app.set, before, "the picker changed no ordinary setting");
    t.app.go_home();
    t.hold(Key::Digit(5));
    assert!(matches!(t.screen(), Screen::Group(g) if (g.g, g.sub, g.row) == (7, 4, 1)));
    assert_eq!(*t.app.set, before, "opening a scalar doesn't change it");
    t.tap(Key::Exit);
    assert_eq!(t.screen(), Screen::Home);
}

#[test]
fn option_shortcuts_follow_menu_metadata_and_use_any_digit() {
    let mut checked = 0;
    for path in super::super::groups::settable() {
        let mut actual = T::new();
        let mut expected = T::new();
        actual.app.set.callsign.set(b"N0CALL");
        expected.app.set.callsign.set(b"N0CALL");
        if super::super::groups::choice(&actual.app, path).is_none() { continue; }
        let name = target_name(path);
        super::super::groups::turn_path(&mut expected.app, path, name, 1);
        let digit = checked % 10;
        actual.app.lp_shortcuts[digit] = binding_code(path);
        super::super::nav::shortcut(&mut actual.app, digit as u8, &actual.s);
        assert_eq!(*actual.app.set, *expected.app.set, "settings for {path:?}");
        assert_eq!(actual.app.watch, expected.app.watch, "Watch for {path:?}");
        assert_eq!(actual.app.bsave, expected.app.bsave, "Battery Save for {path:?}");
        assert_eq!(actual.app.aprs, expected.app.aprs, "APRS for {path:?}");
        assert_eq!(actual.cmds(), expected.cmds(), "radio commands for {path:?}");
        checked += 1;
    }
    assert!(checked > 60, "all declared option lists must participate, checked {checked}");
}

#[test]
fn assigned_themes_cycle_every_available_id_and_layouts_reconcile_in_place() {
    let mut t = T::new();
    assign(&mut t, 7, &[7, 1]);
    t.app.go_home();
    let start = ferrite_ui::theme::index(t.app.set.theme);
    for step in 1..=ferrite_ui::theme::IDS.len() {
        t.hold(Key::Digit(7));
        let id = ferrite_ui::theme::id(start + step);
        assert_eq!(t.app.set.theme, id);
        assert_eq!(t.screen(), Screen::Home);
        assert!(t.toast().contains(ferrite_ui::theme::name(id)));
        assert_ne!(id, 12, "removed theme IDs are skipped");
    }
    assign(&mut t, 0, &[7, 2]);
    t.app.go_home();
    let start = t.app.set.layout;
    for step in 1..=3 {
        t.hold(Key::Digit(0));
        assert_eq!(t.app.set.layout, (start + step) % 3);
        assert_eq!(t.screen(), Screen::Home);
    }
}

#[test]
fn named_clamped_lists_wrap_but_numeric_levels_keep_their_editor() {
    let mut t = T::new();
    t.app.set.beep_vol = 4;
    t.app.lp_shortcuts[5] = binding_code(&[7, 5, 2]);
    t.hold(Key::Digit(5));
    assert_eq!(t.app.set.beep_vol, 1);
    assert_eq!(t.screen(), Screen::Home);
    assert!(t.toast().contains("Low"));
    t.app.aprs.mic_e = crate::aprs::MIC_E_NAMES.len() as u8 - 1;
    t.app.lp_shortcuts[5] = binding_code(&[5, 5, 7]);
    t.hold(Key::Digit(5));
    assert_eq!(t.app.aprs.mic_e, 0);
    assert_eq!(t.screen(), Screen::Home);
}

#[test]
fn option_shortcuts_keep_tracker_exclusions_and_setting_refusals() {
    let mut t = T::new();
    t.app.set_aprs_select(1);
    t.app.aprs.beacon = crate::aprs::SMART as u8;
    t.app.lp_shortcuts[5] = binding_code(&[5, 6, 1]);
    t.hold(Key::Digit(5));
    assert_eq!(t.app.aprs.mode(), 2, "Tracker wraps Smart to the first timed mode");
    t.app.lp_shortcuts[5] = binding_code(&[8, 6, 2]);
    t.hold(Key::Digit(5));
    assert_eq!(t.app.set.cw_id, 0);
    assert!(t.toast().contains(super::super::groups::CW_ID_NO_CALL));
    t.app.set.chan_only = true;
    t.app.lp_shortcuts[5] = binding_code(&[7, 1]);
    let theme = t.app.set.theme;
    t.hold(Key::Digit(5));
    assert_eq!(t.app.set.theme, theme);
    assert!(t.toast().contains("Channel-only"));
}

#[test]
fn protected_option_lists_keep_pin_and_transmit_confirmations() {
    let mut t = T::new();
    t.app.lp_shortcuts[8] = binding_code(&[9, 3, 1]);
    t.hold(Key::Digit(8));
    assert!(matches!(t.screen(), Screen::Pin(_)));
    assert_eq!(t.app.set.pin_mode, 0, "a PIN must be supplied before enabling its lock");
    t.app.go_home();
    t.app.lp_shortcuts[8] = binding_code(&[8, 8, 4]);
    t.hold(Key::Digit(8));
    assert!(matches!(t.screen(), Screen::ExtendTx(_)));
    assert!(!t.app.set.extend_tx, "the warning still requires confirmation");
}

#[test]
fn explicit_watch_binding_cycles_while_factory_lp4_toggles() {
    let mut t = T::new();
    assign(&mut t, 4, &[1, 1]);
    t.app.go_home();
    t.app.set_watch(2);
    for mode in [3, 4, 0, 1, 2] {
        t.hold(Key::Digit(4));
        assert_eq!(t.app.watch, mode);
        assert_eq!(t.screen(), Screen::Home);
    }
    t.app.lp_shortcuts[4] = 0;
    t.hold(Key::Digit(4));
    assert_eq!(t.app.watch, 0);
    t.hold(Key::Digit(4));
    assert_eq!(t.app.watch, 2);
}

/// LP-1: cancel steps back through the picker and keeps the old assignment. # restores just this LP's
/// factory action, which can be run immediately; another customized LP stays assigned.
#[test]
fn cancel_and_restore_one_factory_shortcut() {
    let mut t = T::new();
    assign(&mut t, 9, &[3, 3]);
    t.app.lp_shortcuts[7] = binding_code(&[6, 2]);
    t.tap(Key::Right);
    t.tap(Key::Digit(7));
    t.tap(Key::Digit(4));
    t.tap(Key::Exit); // from the third-level list
    t.tap(Key::Exit); // from the group
    t.tap(Key::Exit); // picker -> shortcut list
    assert_eq!(t.app.lp_shortcuts[9], binding_code(&[3, 3]));
    t.tap(Key::Hash);
    assert_eq!(t.app.lp_shortcuts[9], 0);
    assert_eq!(t.app.lp_shortcuts[7], binding_code(&[6, 2]));
    t.app.go_home();
    t.hold(Key::Digit(9));
    assert!(matches!(t.screen(), Screen::Save(_)), "factory LP9 on a VFO saves it");
}

/// LP-1: * can assign a branch too (a whole menu group or a nested list), not just leaf tools/settings.
#[test]
fn can_assign_menu_groups_lists_and_status() {
    let mut t = T::new();
    t.open(Dest::ShortcutMap);
    t.tap(Key::Digit(7));
    t.tap(Key::Right);
    t.knob(3); // Tools group, without entering it
    t.tap(Key::Star);
    assert_eq!(t.app.lp_shortcuts[7], binding_code(&[3]));
    t.app.go_home();
    t.hold(Key::Digit(7));
    assert!(matches!(t.screen(), Screen::Group(g) if (g.g, g.sub) == (3, 0)));
    t.app.go_home();
    t.open(Dest::ShortcutMap);
    t.tap(Key::Digit(8));
    t.tap(Key::Right);
    t.tap(Key::Digit(7));
    t.knob(3); // Backlight list, without entering it
    t.tap(Key::Star);
    assert_eq!(t.app.lp_shortcuts[8], binding_code(&[7, 4]));
    t.app.go_home();
    t.hold(Key::Digit(8));
    assert!(matches!(t.screen(), Screen::Group(g) if (g.g, g.sub) == (7, 4)));
    t.app.go_home();
    assign(&mut t, 0, &[0]);
    t.app.go_home();
    t.hold(Key::Digit(0));
    assert!(matches!(t.screen(), Screen::Status(_)));
}

/// Quick numeric fields keep their editor; Save/Edit follows the slot and APRS restrictions still apply.
#[test]
fn quick_menu_targets_use_their_editors_and_slot_checks() {
    let mut t = T::new();
    t.open(Dest::ShortcutMap);
    t.tap(Key::Digit(8));
    t.tap(Key::Right);
    t.tap(Key::Up); // Quick settings, below the nine full-menu groups
    t.tap(Key::Menu);
    t.shows("MENU: quick settings");
    t.tap(Key::Digit(3));
    assert_eq!(t.app.lp_shortcuts[8], binding_code(&[0, 3]));
    let cfg = *t.app.slot(0).cfg();
    t.app.go_home();
    t.hold(Key::Digit(8));
    assert_eq!(t.screen(), Screen::Home);
    let index = crate::slot::SLOT_MODE_IDS.iter().position(|&m| m == cfg.mode).unwrap();
    assert_eq!(t.app.slot(0).cfg().mode, crate::slot::SLOT_MODE_IDS[(index + 1) % crate::slot::SLOT_MODES]);
    t.app.lp_shortcuts[8] = binding_code(&[0, 1]);
    let after_mode = *t.app.slot(0).cfg();
    assert_ne!(after_mode.mode, cfg.mode);
    t.hold(Key::Digit(8));
    assert!(matches!(t.screen(), Screen::Value(_)));
    assert_eq!(*t.app.slot(0).cfg(), after_mode, "numeric squelch opens without changing it");
    t.app.go_home();
    t.app.lp_shortcuts[8] = binding_code(&[0, 8]);
    t.hold(Key::Digit(8));
    assert!(matches!(t.screen(), Screen::Save(_)));
    t.app.go_home();
    t.app.set_channel(0, 0, 0, &t.s);
    t.hold(Key::Digit(8));
    assert!(matches!(t.screen(), Screen::ChEdit(_)));
    t.app.go_home();
    t.app.set_aprs_mode(true);
    t.app.active = 2;
    t.app.lp_shortcuts[8] = binding_code(&[0, 4]);
    t.hold(Key::Digit(8));
    assert_eq!(t.screen(), Screen::Home, "the APRS slot's tones are held");
    assert!(t.toast().contains("APRS"));
}

/// LP-2: low power, channel-only and keypad lock still apply to a custom LP. Choosing a reset target
/// doesn't reset anything; running it opens the normal confirmation.
#[test]
fn target_checks_and_confirmations_are_preserved() {
    let mut t = T::new();
    t.app.lp_shortcuts[8] = binding_code(&[3, 3]);
    t.app.set.lpm = 1;
    t.hold(Key::Digit(8));
    assert_eq!(t.screen(), Screen::Home);
    assert!(t.toast().contains("Low Power"));
    t.app.set.lpm = 0;
    t.app.set.chan_only = true;
    t.hold(Key::Digit(8));
    assert_eq!(t.screen(), Screen::Home);
    assert!(t.toast().contains("Channel-only"));
    t.app.set.chan_only = false;
    t.app.lock = Some(crate::settings::Lock::Keypad);
    t.hold(Key::Digit(8));
    assert_eq!(t.screen(), Screen::Home);
    t.app.lock = None;
    t.app.lp_shortcuts[8] = binding_code(&[9, 7, 2]);
    let settings = *t.app.set;
    t.hold(Key::Digit(8));
    assert!(matches!(t.screen(), Screen::Confirm(_)));
    assert_eq!(*t.app.set, settings, "reset still needs confirmation");
}

/// LP-2: a custom LP is a menu destination, not its old factory digit's action. On APRS C, LP5 can open
/// Messages, while APRS retains the slot and its frequency.
#[test]
fn custom_lp_on_aprs_uses_the_target_not_the_old_digit() {
    let mut t = T::new();
    t.app.set_aprs_mode(true);
    t.app.active = 2;
    let freq = t.app.tuned_freq(2);
    t.app.lp_shortcuts[5] = binding_code(&[5, 2]);
    t.hold(Key::Digit(5));
    assert_eq!(t.name(), "APRS messages");
    assert!(t.app.aprs_slot(2));
    assert_eq!(t.app.tuned_freq(2), freq);
}

/// LP-1: short numeric presses still enter frequency/channel digits. The help and popup name the custom
/// assignment; factory labels are retained for untouched digits.
#[test]
fn short_digits_and_help_show_the_actual_bindings() {
    let mut t = T::new();
    t.app.lp_shortcuts[8] = binding_code(&[3, 3]);
    assert_eq!(name(&t.app, 8), "HF mode");
    assert_eq!(name(&t.app, 4), "Watch on/off");
    t.tap(Key::Digit(8));
    assert!(matches!(t.screen(), Screen::Entry(_)));
    t.app.go_home();
    t.tap(Key::Hash);
    t.shows("HF mode");
    t.shows("Watch on/off");
}

/// LP-1: every current menu item is available in the picker, including nested lists, and every label draws
/// without clipping. Merely browsing any of these pages changes no settings.
#[test]
fn picker_lists_every_menu_item_without_running_it() {
    let mut t = T::new();
    let before = *t.app.set;
    for depth in 0..=2 {
        let parents: std::vec::Vec<[u8; 2]> = match depth {
            0 => std::vec![[0, 0]],
            1 => (1..=9).map(|g| [g, 0]).collect(),
            _ => super::super::groups::SUBS.iter().map(|(p, _)| [p.0, p.1]).collect(),
        };
        for path in parents {
            let base = Pick { digit: 8, path, depth, row: 0, parent: None };
            for row in 0..base.len() as u8 {
                let p = Pick { row, ..base };
                let (target, len) = p.target(row);
                assert!(binding_path(binding_code(&target[..len])).is_some());
                t.app.screen = Screen::ShortcutPick(p);
                t.draw();
                assert_eq!(*t.app.set, before, "browsing ran no menu item");
                t.app.lp_shortcuts[8] = binding_code(&target[..len]);
                t.app.screen = Screen::Shortcut(Shortcut { sel: 8 });
                t.draw(); // every assigned name fits the actual LP list as well as the picker
                t.app.lp_shortcuts[8] = 0;
            }
        }
    }
    assert_eq!(*t.app.set, before);
}

struct Bytes(std::vec::Vec<u8>);
impl Sink for Bytes {
    fn put(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

/// LP-3, LP-4: custom assignments survive the app-state record; an old record keeps the factory defaults.
/// The ordinary settings are separate and unchanged, so Console's settings record has no LP extension.
#[test]
fn bindings_persist_and_old_records_keep_defaults() {
    let mut t = T::new();
    t.app.lp_shortcuts[8] = binding_code(&[3, 3]);
    t.app.lp_shortcuts[5] = binding_code(&[7, 4, 1]);
    let mut bytes = Bytes(std::vec::Vec::new());
    t.app.save_state(&mut bytes);
    let mut loaded = T::new();
    loaded.app.restore_state(&mut SliceSource(&bytes.0), &loaded.s);
    assert_eq!(loaded.app.lp_shortcuts, t.app.lp_shortcuts);
    let old = &bytes.0[..bytes.0.len() - 29];
    let mut loaded = T::new();
    loaded.app.restore_state(&mut SliceSource(old), &loaded.s);
    assert_eq!(loaded.app.lp_shortcuts, [0; 10]);
    let mut defaults = Bytes(std::vec::Vec::new());
    t.app.lp_shortcuts = [0; 10];
    t.app.save_state(&mut defaults);
    assert_eq!(old, &defaults.0[..old.len()]);
}

/// LP-3: no malformed u16 can cause an out-of-bounds menu access. Missing/invalid destinations fall back
/// to the original action, and restoring the app state removes malformed assignments.
#[test]
fn corrupt_bindings_are_rejected() {
    for code in 0..=u16::MAX {
        if let Some((p, len)) = binding_path(code) {
            assert_eq!(binding_code(&p[..len]), code);
            assert!(binding_name(code).is_some());
        }
    }
    let mut t = T::new();
    t.app.lp_shortcuts = [0xFFFF; 10];
    t.app.lp_shortcuts[8] = binding_code(&[3, 3]);
    let mut bytes = Bytes(std::vec::Vec::new());
    t.app.save_state(&mut bytes);
    let mut loaded = T::new();
    loaded.app.restore_state(&mut SliceSource(&bytes.0), &loaded.s);
    assert_eq!(loaded.app.lp_shortcuts[8], binding_code(&[3, 3]));
    assert!(loaded.app.lp_shortcuts.iter().enumerate().all(|(i, &v)| i == 8 || v == 0));
}

#[test]
fn linked_squelch_sections_assign_the_existing_setting_identity() {
    let mut t=T::new();
    t.app.open_screen(Screen::ShortcutPick(Pick::new(8)));
    for digit in [9,5,8] { t.tap(Key::Digit(digit)); }
    assert!(matches!(t.app.screen(),Screen::ShortcutPick(Pick { path:[1,8],parent:Some(_),.. })));
    t.tap(Key::Exit);
    assert!(matches!(t.app.screen(),Screen::ShortcutPick(Pick { path:[9,5],row:7,parent:None,.. })));
    t.tap(Key::Digit(8));
    t.tap(Key::Digit(2));
    assert_eq!(t.app.lp_shortcuts[8],binding_code(&[1,8,2]));
    assert_eq!(binding_name(t.app.lp_shortcuts[8]),Some("Open confirm"));
    let mut path=Buf::new();
    path_text(&[1,8,2],&mut path);
    assert_eq!(path.as_bytes(),b"MENU 0 9 5 8 2");
}
