//! Edit a saved HF channel by number, independently of the Home slots and browse receiver.
use super::{entry::{Entry, EntryFor}, forms::field_box, nav::Dest, shared::*, text::TextFor, Cx, Hints, View};
use crate::{chan::{Channel, ChannelStore, FLAG_HIDDEN, FLAG_RX_ONLY, MAX_CHANNELS}, chfield::{ChField, Ctx, Op}, keys::{KeyEvent, Press}, slot::Item, App, Screen, EDIT_IDLE_MS};
use ferrite_core::{freq::Freq10, keys::Key};
use ferrite_ui::{assets::*, gfx::*, panel::Panel, text::Buf, widgets as w};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Editor { pub num: u16, pub cell: u8 }

pub(super) fn open(app: &mut App, num: u16) {
    if app.chan_only_refuse() { return; }
    app.open_screen(Screen::HfMemEdit(Editor { num, cell: 0 }));
}

fn field(cell: u8) -> Option<ChField> {
    Some(match cell {
        0 => ChField::Zone, 1 => ChField::Name, 2 => ChField::Rx,
        3 => ChField::It(Item::Mode), 4 => ChField::Scan, 5 => ChField::Flag(FLAG_HIDDEN),
        6 => ChField::Flag(FLAG_RX_ONLY), 8 => ChField::Home, _ => return None,
    })
}

fn put(app: &mut App, old: Channel, new: Channel) {
    if new == old { return; }
    app.put_channel(new);
    if super::hf::in_hf(app) && app.hf_station_index.memory == Some(old.num) {
        super::hf::tune_memory(app, &new);
    }
}

pub(super) fn frequency(app: &mut App, store: &impl ChannelStore, num: u16, freq: Freq10) -> bool {
    let Some(old) = store.get(num) else { app.show_toast(b"Memory removed", b"Return to the list", false); return false; };
    if !(crate::chan::CH_LO..crate::chan::HF_TOP).contains(&freq) {
        app.show_toast(b"HF memory", b"0.15 to below 64 MHz", false); return false;
    }
    let new = Channel { rx: freq, ..old };
    if let Err(why) = crate::chfield::check_change(&old, &new) { app.refusal_toast(why); return false; }
    put(app, old, new); true
}

impl Editor {
    fn change(self, app: &mut App, store: &impl ChannelStore, op: Op) {
        let Some(old) = store.get(self.num) else { return; };
        if self.cell == 7 {
            if let Op::Step(d) = op {
                if d == 0 { return; }
                if let Some(num) = (1..MAX_CHANNELS as i32).map(|n| (old.num as i32 + n * d.signum()).rem_euclid(MAX_CHANNELS as i32) as u16).find(|&n| store.get(n).is_none()) {
                    app.renumber_channel(old, num);
                    if app.hf_station_index.memory == Some(old.num) { app.hf_station_index.memory = Some(num); }
                    app.screen = Screen::HfMemEdit(Self { num, ..self });
                }
            }
            return;
        }
        let Some(field) = field(self.cell) else { return; };
        let mut new = old;
        let mut home = app.set.home_ch;
        let result = if self.cell == 3 {
            // The Home mode picker excludes SSB; an HF memory must retain all modes its frequency allows.
            let modes = [0, 1, 2, 3, 4, 5];
            let allowed = modes.into_iter().filter(|&mode| super::hf::channel_mode_ok(old.rx, mode));
            let at = allowed.clone().position(|mode| mode == old.cfg.mode).unwrap_or(0);
            let delta = if let Op::Step(d) = op { d } else { 0 };
            new.cfg.mode = if matches!(op, Op::Reset) { if old.rx < super::hf::CHIP1_FROM { 2 } else { 0 } }
                else { allowed.clone().nth((at as i32 + delta).rem_euclid(allowed.count() as i32) as usize).unwrap_or(2) };
            new.cfg.narrow = crate::slot::mode_narrow(new.cfg.mode);
            crate::chfield::check_change(&old, &new)
        } else { field.change(&mut new, &mut home, op, Ctx { zones: store.zones(), region: app.set.region(), room: &|z| store.zone_room(z, self.num) }) };
        if let Err(why) = result {
            return app.refusal_toast(why);
        }
        app.set.home_ch = home;
        put(app, old, new);
    }
}

impl View for Editor {
    fn name(self) -> &'static str { "HF memory editor" }
    fn title(self, _: &App, text: &mut Buf<10>) { text.set(b"EDIT HF"); }
    fn own_arrows(self) -> bool { true }
    fn own_side1(self) -> bool { true }
    fn timeout(self) -> Option<u32> { Some(EDIT_IDLE_MS) }
    fn key(self, app: &mut App, e: KeyEvent, store: &impl ChannelStore) {
        use Press::*;
        if store.get(self.num).is_none() { return app.back(); }
        let c = self.cell;
        let next = match (e.key, e.press) {
            (Key::Up, Short | Repeat) => Some(if c < 3 { c.saturating_sub(1) } else if c < 6 { 2 } else { c - 3 }),
            (Key::Down, Short | Repeat) => Some(if c < 3 { c + 1 } else if c < 6 { c + 3 } else { c }),
            (Key::Left, Short | Repeat) if c >= 3 && !(c - 3).is_multiple_of(3) => Some(c - 1),
            (Key::Right, Short | Repeat) if c >= 3 && (c - 3) % 3 != 2 => Some(c + 1),
            (Key::Left | Key::Right, Short | Repeat) if c < 3 => return self.knob(app, if e.key == Key::Right { 1 } else { -1 }, store),
            (Key::Exit | Key::Slot, Short) => return app.back(),
            (Key::Hash, Short) => return self.change(app, store, Op::Reset),
            (Key::Menu, Short) if c == 1 => return super::text::open(app, TextFor::Channel(self.num), store),
            (Key::Menu, Short) if c == 2 => {
                app.open(Dest::Entry(0));
                app.screen = Screen::Entry(Entry::new(EntryFor::HfMemory(self.num), None));
                return;
            }
            _ => None,
        };
        if let Some(cell) = next { app.screen = Screen::HfMemEdit(Self { cell, ..self }); }
    }
    fn knob(self, app: &mut App, delta: i32, store: &impl ChannelStore) {
        if delta != 0 { self.change(app, store, Op::Step(delta)); }
    }
    fn ptt(self, app: &mut App, down: bool) {
        if super::hf::in_hf(app) { super::hf::Hf::new().ptt(app, down); }
        else if down { super::nav::transmit(app); }
    }
    fn render(self, app: &mut App, lcd: &mut impl Panel, cx: &Cx<impl ChannelStore>) {
        app.page(lcd, ());
        let Some(ch) = cx.store.get(self.num) else { return app.empty(lcd, b"Memory removed", b"BACK returns to the list"); };
        if !app.gate((self, ch.num, ch.zone, ch.rx, ch.name, ch.cfg, ch.flags, app.set.home_ch, cx.store.lists_versions())) { return; }
        let mut label = Buf::<32>::new(); crate::slot::chan_label(ch.num, &mut label);
        w::field(lcd, 8, 78, 23, 43, 38, label.as_bytes(), const { &w::st(&UI_12B, TEXT, BG, Align::Left) });
        let zone = cx.store.zone_label(ch.zone, b"None", b"?");
        field_box(lcd, 90, 23, 142, 20, b"Zone", zone.as_bytes(), self.cell == 0, false);
        field_box(lcd, 7, 46, 226, 20, b"Name", ch.name(), self.cell == 1, false);
        w::freq(lcd, 7, 232, 102, ch.rx, &DIG_46, &DIG_28, TEXT, SUB, BG);
        lcd.fill(7, 104, 225, 2, if self.cell == 2 { BLUE } else { BG });
        for i in 0..6 {
            let cell = i + 3;
            let mut value = Buf::<16>::new();
            let name = if let Some(f) = field(cell) { f.text(&ch, app.set.home_ch, false, &mut value); f.label(false) }
                else { let mut n = Buf::<32>::new(); crate::slot::chan_label(ch.num, &mut n); value.set(n.as_bytes()); "Number" };
            app.grid_cell(lcd, i as usize, 7 + i as i32 % 3 * 77, 108 + i as i32 / 3 * 34, 72, 29, name.as_bytes(), value.as_bytes(), self.cell == cell, false);
        }
        let note: &[u8] = match self.cell {
            0 => b"Knob: move to another zone",
            1 => b"OK: type the name, 16 at most",
            2 => b"Knob: step   OK: type frequency",
            7 => b"Knob: next free channel number",
            _ => b"Knob: change   #: default",
        };
        w::field(lcd, 7, 226, 205, 225, 220, note, const { &w::st(&UI_12, SUB, BG, Align::Left) });
        w::field(lcd, 7, 226, 235, 255, 250, b"Changes are saved immediately", const { &w::st(&UI_12, DIM, BG, Align::Left) });
    }
    fn hints(self, _: &App) -> Hints {
        Hints::new(&[(ARROWS_4, "Pick"), (if matches!(self.cell, 1 | 2) { "OK" } else { "Knob" }, if matches!(self.cell, 1 | 2) { "Type" } else { "Change" }), ("BACK", "Done")])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{chan::{channel, ChanWrite}, screens::{cov::T, nav::Dest}, slot::{SlotCfg, DEFAULT_CFG}};
    use ferrite_core::msg::{ModeLive, RadioCmd};

    fn setup() -> T {
        let mut t = T::ready();
        t.app.set_channel(0, 0, 0, &t.s);
        t.dev.selftest.ssb_patch = true;
        for (num, zone, freq, name) in [(100, 0, 607_000, "Shortwave one"), (101, 2, 608_000, "Shortwave two")] {
            t.s.apply(ChanWrite::Put { ch: channel(num, zone, freq, name, SlotCfg { mode: 2, ..DEFAULT_CFG }), from: None });
        }
        t.live.mode = ModeLive::Hf { freq: t.app.set.hf.freq, rssi: -90, snr: 10, si4732: true, loading: 255 };
        t.open(Dest::HfMode); t.tap(Key::VfoMem); t.tap(Key::VfoMem);
        assert_eq!(t.name(), "HF memories"); t
    }
    fn select_cell(t: &mut T, cell: u8) {
        let Screen::HfMemEdit(editor) = t.screen() else { panic!() };
        t.app.screen = Screen::HfMemEdit(Editor { cell, ..editor }); t.draw();
    }
    #[test]
    fn abc_edits_the_browsed_memory_and_moves_its_zone_without_retuning_or_touching_a_slot() {
        let mut t = setup(); t.tap(Key::Menu); t.tap(Key::Down);
        let slot = (t.app.slots[0].ch, t.app.slots[0].zone, t.app.slots[0].pos, t.app.slots[0].vfo_mode);
        let before = t.s.get(101).unwrap(); t.cmds();
        t.hold(Key::Slot);
        assert_eq!(t.name(), "HF memory editor");
        assert!(matches!(t.screen(), Screen::HfMemEdit(Editor { num: 101, cell: 0 })));
        t.knob(1); // the next stored zone
        assert_eq!(t.s.get(101), Some(Channel { zone: 3, ..before }));
        assert_eq!((t.app.slots[0].ch, t.app.slots[0].zone, t.app.slots[0].pos, t.app.slots[0].vfo_mode), slot);
        assert_eq!(t.app.set.hf.freq, 607_000);
        assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. } | RadioCmd::TuneSlot { .. })));
        t.tap(Key::Exit); assert_eq!(t.name(), "HF memories"); t.shows("RX Shortwave one");
    }
    #[test]
    fn name_and_frequency_entry_keep_the_explicit_memory_target() {
        let mut t = setup(); t.tap(Key::Down); t.hold(Key::Slot);
        select_cell(&mut t, 1); t.tap(Key::Menu);
        t.app.text.set(b"Revised name"); t.tap(Key::Menu);
        assert_eq!(t.s.get(101).unwrap().name(), b"Revised name");
        assert_eq!(t.s.get(100).unwrap().name(), b"Shortwave one");
        select_cell(&mut t, 2); t.tap(Key::Menu);
        t.taps(&[Key::Digit(0), Key::Star, Key::Digit(9), Key::Digit(0), Key::Digit(9), Key::Menu]);
        assert_eq!(t.name(), "HF memory editor");
        assert_eq!(t.s.get(101).unwrap().rx, 90_900);
        assert_eq!(t.s.get(100).unwrap().rx, 607_000);
    }
    #[test]
    fn only_a_playing_memory_is_retuned_when_its_mode_changes() {
        let mut t = setup(); t.tap(Key::Menu); t.hold(Key::Slot); t.cmds();
        select_cell(&mut t, 3); t.knob(1);
        assert_eq!(t.s.get(100).unwrap().cfg.mode, 3);
        assert_eq!(t.app.set.hf.mode, 3);
        assert!(t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { freq: 607_000, mode: 3, on: true })));
        select_cell(&mut t, 7); let old = t.s.get(100).unwrap(); t.app.set.home_ch = Some(100);
        t.knob(1);
        let Screen::HfMemEdit(editor) = t.screen() else { panic!() };
        assert_ne!(editor.num, 100); assert!(t.s.get(100).is_none());
        assert_eq!(t.s.get(editor.num), Some(Channel { num: editor.num, ..old }));
        assert_eq!(t.app.set.home_ch, Some(editor.num));
        assert_eq!(t.app.hf_station_index.memory, Some(editor.num));
    }
    #[test]
    fn the_browser_opens_the_same_record_editor_and_refuses_an_invalid_hf_frequency() {
        let mut t = setup(); t.tap(Key::Exit); t.tap(Key::Exit);
        t.open(Dest::Browse);
        let i = (0..t.s.count()).find(|&i| t.s.by_number(i).is_some_and(|c| c.num == 101)).unwrap();
        t.app.screen = Screen::Browse(super::super::browse::Browse { view: 1, cur: super::super::lists::Cursor { sel: i, top: i }, mode: super::super::browse::Mode::Actions(0), ..super::super::browse::Browse::new() });
        t.tap(Key::Menu);
        assert!(matches!(t.screen(), Screen::HfMemEdit(Editor { num: 101, .. })));
        assert!(!frequency(&mut t.app, &t.s, 101, 14_650_000));
        assert_eq!(t.s.get(101).unwrap().rx, 608_000);
    }
    #[test]
    fn moving_from_a_filtered_zone_keeps_the_audio_and_the_old_list_loses_the_memory() {
        let mut t = setup(); t.tap(Key::Menu);
        t.tap(Key::Star); t.knob(1); t.tap(Key::Menu); // zone 0
        t.hold(Key::Slot); t.knob(1); t.tap(Key::Exit);
        assert_eq!(t.name(), "HF memories"); t.shows("No HF memories");
        assert_eq!(t.s.get(100).unwrap().zone, 1);
        assert_eq!(t.app.set.hf.freq, 607_000); t.shows("RX Shortwave one");
        t.app.set.chan_only = true;
        open(&mut t.app, 100);
        assert!(!matches!(t.screen(), Screen::HfMemEdit(_)));
        assert_eq!(t.toast(), "Channel-only / hold # to leave");
    }
}
