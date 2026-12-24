//! The ordinary editor and its nested menus always edit the tuned HF memory.
use super::*;
use crate::{chan::{channel, ChanWrite, ChannelStore}, slot::{Item, SlotCfg, DEFAULT_CFG}};
use ferrite_core::msg::ModeLive;

fn receiver() -> T {
    let mut t = T::ready();
    t.app.set_channel(0, 0, 0, &t.s);
    t.dev.selftest.ssb_patch = true;
    for (num, zone, freq, name) in [(100, 0, 607_000, "Shortwave one"), (101, 2, 608_000, "Shortwave two")] {
        t.s.apply(ChanWrite::Put { ch: channel(num, zone, freq, name, SlotCfg { mode: 2, narrow: false, ..DEFAULT_CFG }), from: None });
    }
    t.live.mode = ModeLive::Hf { freq: t.app.set.hf.freq, rssi: -90, snr: 10, si4732: true, loading: 255 };
    t.open(Dest::HfMode); t.tap(Key::VfoMem); t.tap(Key::VfoMem);
    for _ in 0..crate::chan::MAX_CHANNELS.div_ceil(32) {
        if !t.app.hf_station_index.memories.busy() { break; }
        t.draw();
    }
    assert!(!t.app.hf_station_index.memories.busy());
    assert_eq!(t.name(), "HF memories");
    t
}

fn focus(t: &mut T, cell: u8) { t.app.screen = Screen::ChEdit(ChEdit { cell }); t.draw(); }

#[test]
fn abc_uses_the_complete_standard_editor_on_the_tuned_memory_not_the_cursor() {
    let mut t = receiver();
    t.tap(Key::Menu); t.tap(Key::Down);
    let home = t.app.slots[0]; let other = t.s.get(101).unwrap(); t.cmds();
    t.hold(Key::Slot);
    assert_eq!(t.name(), "Channel editor");
    assert_eq!(t.screen().mockup(), Some("HomeEditCh.png"));
    t.shows("Shortwave one"); t.shows("RX tone"); t.shows("Squelch"); t.shows("Busy lock");
    t.knob(1);
    assert_eq!(t.s.get(100).unwrap().zone, 1);
    assert_eq!(t.s.get(101), Some(other));
    assert_eq!(t.app.slots[0].ch, home.ch);
    assert_eq!((t.app.slots[0].zone, t.app.slots[0].pos, t.app.slots[0].vfo_mode), (home.zone, home.pos, home.vfo_mode));
    assert_eq!(t.app.set.hf.freq, 607_000);
    assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. } | RadioCmd::TuneSlot { .. })));
    t.tap(Key::Star);
    assert_eq!(t.s.get(100).unwrap().zone, 0);
    t.tap(Key::Exit); assert_eq!(t.name(), "HF memories"); t.shows("RX Shortwave one");
}

#[test]
fn delete_uses_the_tuned_hf_memory_and_returns_to_the_list() {
    let mut t = receiver();
    t.tap(Key::Menu); t.tap(Key::Down); // tune the first, browse the next
    let other = t.s.get(101).unwrap();
    let home = t.app.slots[0].ch;
    t.hold(Key::Slot);
    focus(&mut t, 14); t.tap(Key::Down); t.tap(Key::Menu);
    t.shows("Shortwave one");
    t.tap(Key::Exit);
    assert_eq!(t.s.get(100).unwrap().name(), b"Shortwave one");
    t.tap(Key::Menu); t.tap(Key::Menu);
    assert_eq!(t.name(), "HF memories");
    assert!(t.s.get(100).is_none());
    assert_eq!(t.s.get(101), Some(other));
    assert_eq!(t.app.slots[0].ch, home);
    assert_eq!(t.app.hf_station_index.memory, None);
    assert_eq!(t.app.set.hf.freq, 607_000);
}

#[test]
fn an_untuned_list_never_edits_a_home_channel_or_implicitly_tunes_a_row() {
    let mut t = receiver(); let home = t.app.slots[0].ch;
    t.hold(Key::Slot);
    assert_eq!(t.name(), "HF memories");
    assert_eq!(t.toast(), "No tuned memory / Use knob or OK");
    assert_eq!(t.app.slots[0].ch, home);
    assert_eq!(t.app.hf_station_index.memory, None);
    t.tap(Key::Menu); t.app.set.chan_only = true; t.hold(Key::Slot);
    assert_eq!(t.name(), "HF memories");
    assert_eq!(t.toast(), "Channel-only / hold # to leave");
}

#[test]
fn normal_name_and_frequency_entry_share_the_tuned_memory_context() {
    let mut t = receiver(); t.tap(Key::Menu); t.tap(Key::Down); t.hold(Key::Slot);
    focus(&mut t, 1); t.tap(Key::Menu);
    assert_eq!(t.app.text.as_bytes(), b"Shortwave one");
    t.app.text.set(b"Revised name"); t.tap(Key::Menu);
    assert_eq!(t.s.get(100).unwrap().name(), b"Revised name");
    assert_eq!(t.s.get(101).unwrap().name(), b"Shortwave two");
    focus(&mut t, 2); t.tap(Key::Menu);
    t.taps(&[Key::Digit(0), Key::Star, Key::Digit(9), Key::Digit(0), Key::Digit(9), Key::Menu]);
    assert_eq!(t.name(), "Channel editor");
    assert_eq!(t.s.get(100).unwrap().rx, 90_900);
    assert_eq!(t.app.set.hf.freq, 90_900);
    assert_eq!(t.s.get(101).unwrap().rx, 608_000);
    assert_eq!(t.app.hf_station_index.memory, Some(100));
}

#[test]
fn the_standard_mode_submenu_edits_and_resets_the_tuned_hf_memory() {
    let mut t = receiver(); t.tap(Key::Menu); t.tap(Key::Down); t.hold(Key::Slot);
    focus(&mut t, 3); t.tap(Key::Menu);
    assert_eq!(t.name(), "Value editor"); t.shows("CH 101"); t.shows("AM");
    t.knob(1);
    assert_eq!(t.s.get(100).unwrap().cfg.mode, 3);
    assert_eq!(t.app.set.hf.mode, 3);
    assert_eq!(t.s.get(101).unwrap().cfg.mode, 2);
    t.shows("USB"); t.tap(Key::Hash);
    assert_eq!(t.s.get(100).unwrap().cfg.mode, 2);
    t.tap(Key::Exit); assert_eq!(t.name(), "Channel editor");
    let before = t.app.slots[0].ch;
    focus(&mut t, 8); t.knob(1); t.tap(Key::Menu);
    assert_eq!(t.name(), "Channel editor");
    assert_eq!(t.app.slots[0].ch, before);
    assert_eq!(t.app.greyed(Item::Squelch), Some("Not used in HF mode"));
}

#[test]
fn renumber_and_undo_keep_all_twelve_channel_number_bits_and_the_home_reference() {
    let mut t = receiver();
    let c = channel(3000, 0, 607_000, "High memory", SlotCfg { mode: 2, narrow: false, ..DEFAULT_CFG });
    t.s.apply(ChanWrite::Put { ch: c, from: None });
    crate::screens::hf::tune_memory(&mut t.app, &c);
    t.app.set.home_ch = Some(c.num); t.hold(Key::Slot);
    focus(&mut t, 13); t.knob(1);
    let num = t.app.hf_station_index.memory.unwrap();
    assert_ne!(num, 3000); assert!(t.s.get(3000).is_none());
    assert_eq!(t.app.set.home_ch, Some(num));
    t.tap(Key::Star);
    assert_eq!(t.app.hf_station_index.memory, Some(3000));
    assert_eq!(t.app.set.home_ch, Some(3000));
    assert_eq!(t.s.get(3000), Some(c)); assert!(t.s.get(num).is_none());
}

#[test]
fn full_menu_and_radio_view_use_the_same_channel_editor() {
    let mut t = receiver(); t.tap(Key::Menu); t.tap(Key::Down);
    t.app.slots[0].vfo_mode = true; // the Home slot must not decide Edit versus Save in HF
    t.open(Dest::Quick); t.tap(Key::Digit(8)); t.tap(Key::Menu);
    assert_eq!(t.name(), "Channel editor"); t.shows("Shortwave one");
    t.tap(Key::Exit); t.tap(Key::Exit);
    t.open(Dest::ChannelEdit); assert_eq!(t.name(), "Channel editor"); t.shows("Shortwave one");
    t.tap(Key::Exit); t.tap(Key::VfoMem); assert_eq!(t.name(), "HF mode");
    t.hold(Key::Slot); assert_eq!(t.name(), "Channel editor"); t.shows("Shortwave one");
}

#[test]
fn external_memory_changes_refresh_the_context_and_undo_cannot_cross_back_to_home() {
    let mut t = receiver(); t.tap(Key::Menu);
    assert!(t.s.data().request(crate::data::Op::Move(100, 2))); t.wait(50);
    assert_eq!(t.app.menu_channel().unwrap().zone, 2);
    t.hold(Key::Slot); focus(&mut t, 1); t.tap(Key::Menu);
    t.app.text.set(b"Moved memory"); t.tap(Key::Menu);
    assert_eq!(t.s.get(100).unwrap().zone, 2);
    assert_eq!(t.s.get(100).unwrap().name(), b"Moved memory");
    t.app.go_home(); let home = t.app.slots[0].ch;
    t.app.do_undo(); t.wait(50);
    assert_eq!(t.app.slots[0].ch, home);
    assert_eq!(t.s.get(100).unwrap().zone, 2);
}

#[test]
fn ptt_from_a_memory_submenu_keeps_the_hf_receive_only_guard() {
    let mut t = receiver(); t.tap(Key::Menu); t.hold(Key::Slot);
    focus(&mut t, 3); t.tap(Key::Menu); t.cmds();
    t.down(Key::PTT, true);
    assert_eq!(t.app.radio.keyed, None);
    assert!(matches!(t.screen(), Screen::TxRefused(r) if r.slot == crate::screens::transmit::HF_SLOT));
    assert_eq!(t.app.set.hf.freq, 607_000);
    t.down(Key::PTT, false);
}

#[test]
fn idle_expiry_returns_to_the_resident_receiver_without_ending_hf() {
    for radio_view in [false, true] {
        let mut t = receiver(); t.tap(Key::Menu); t.app.set.menu_timeout = 1;
        if radio_view { t.tap(Key::VfoMem); }
        t.hold(Key::Slot); t.cmds();
        t.wait(3000); assert_eq!(t.name(), "Channel editor");
        t.wait(10_000);
        assert_eq!(t.name(), if radio_view { "HF mode" } else { "HF memories" });
        assert_eq!(t.app.radio.mode, crate::screens::activity::Mode::Hf);
        assert_eq!(t.app.set.hf.freq, 607_000);
        assert_eq!(t.app.hf_station_index.memory, Some(100));
        assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. })), "idle expiry must not power-cycle or retune HF");
        t.wait(1000); assert_ne!(t.screen(), Screen::Home);
    }
}

#[test]
fn nested_editor_timeouts_return_directly_to_hf_and_leave_saved_fields_unchanged() {
    for cell in [1, 2, 3] {
        let mut t = receiver(); t.tap(Key::Menu); t.app.set.menu_timeout = 1;
        let before = t.s.get(100);
        t.hold(Key::Slot); focus(&mut t, cell); t.tap(Key::Menu); t.cmds();
        t.wait(11_000);
        assert_eq!(t.name(), "HF memories");
        assert_eq!(t.app.radio.mode, crate::screens::activity::Mode::Hf);
        assert_eq!(t.s.get(100), before);
        assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. })));
    }
}

#[test]
fn active_edits_restart_the_idle_timer_and_home_editors_keep_their_home_exit() {
    let mut t = receiver(); t.tap(Key::Menu); t.app.set.menu_timeout = 1; t.hold(Key::Slot);
    for _ in 0..5 {
        t.wait(3000); assert_eq!(t.name(), "Channel editor"); t.knob(1);
    }
    let mut home = super::editor(); home.wait(crate::MENU_TIMEOUT_MS + 100);
    assert_eq!(home.screen(), Screen::Home);
}

#[test]
fn the_editor_starts_a_fresh_configured_timeout_and_off_keeps_it_open() {
    let mut t = receiver(); t.tap(Key::Menu); t.wait(25_000);
    t.open(Dest::ChannelEdit); t.wait(10_000);
    assert_eq!(t.name(), "Channel editor", "opening the editor starts a fresh full timeout");
    t.wait(21_000); assert_eq!(t.name(), "HF memories");
    t.app.set.menu_timeout = 0; t.hold(Key::Slot); t.wait(120_000);
    assert_eq!(t.name(), "Channel editor", "Menu timeout Off also applies to channel editing");
    assert_eq!(t.app.radio.mode, crate::screens::activity::Mode::Hf);
}
