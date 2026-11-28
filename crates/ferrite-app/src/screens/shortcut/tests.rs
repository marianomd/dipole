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

/// LP-1, LP-2: assigning a nested scalar setting changes no value. Invoking it selects that row so the
/// knob/OK can edit it; it doesn't toggle the value as OK on a normal menu row would.
#[test]
fn scalar_shortcut_focuses_the_setting_without_changing_it() {
    let mut t = T::new();
    let before = *t.app.set;
    assign(&mut t, 5, &[7, 4, 1]);
    assert_eq!(t.app.lp_shortcuts[5], binding_code(&[7, 4, 1]));
    assert_eq!(*t.app.set, before, "the picker changed no ordinary setting");
    t.app.go_home();
    t.hold(Key::Digit(5));
    assert!(matches!(t.screen(), Screen::Group(g) if (g.g, g.sub, g.row) == (7, 4, 0)));
    assert_eq!(*t.app.set, before, "opening a scalar doesn't change it");
    t.tap(Key::Exit);
    assert_eq!(t.screen(), Screen::Home);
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

/// LP-1, LP-2: quick-menu items are assignable too, not just MENU 0. They open their editors without
/// cycling a value; Save/Edit follows the active slot, and a held APRS slot still refuses its tone editor.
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
    assert!(matches!(t.screen(), Screen::Value(_)));
    assert_eq!(*t.app.slot(0).cfg(), cfg);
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
            let base = Pick { digit: 8, path, depth, row: 0 };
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
