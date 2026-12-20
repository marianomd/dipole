//! The resident HF memory tab: ordinary channel records, filtered without copying them into RAM.
use super::{lists::Cursor, shared::*, Cx};
use crate::{chan::{Channel, ChannelStore, ZoneId, FLAG_HIDDEN, MAX_CHANNELS, MAX_ZONES, NO_ZONE}, App};
use ferrite_ui::{assets::*, gfx::*, panel::Panel, text::Buf, widgets as w};
use ufmt::uwrite;

/// A yielding pass over channel numbers. The bitmap addresses records directly, not their ranks in All:
/// resolving a rank can walk thousands of empty records at the end of a partly filled codeplug.
pub(super) struct Index {
    zones: [u8; MAX_ZONES as usize / 8],
    key: u32, at: u16, total: u16, count: u16, left: u16, no_zone: bool,
}
impl Index {
    pub const fn new() -> Self { Self { zones: [0; MAX_ZONES as usize / 8], key: 0, at: 0, total: 0, count: 0, left: 0, no_zone: false } }
    pub fn invalidate(&mut self) { self.key = 0; }
    pub fn busy(&self) -> bool { self.at < self.total }
    fn keep(&self, bits: &[u8], i: u16) -> bool { i < self.total && bits[i as usize / 8] & (1 << (i % 8)) != 0 }
    fn zone(&self, z: ZoneId) -> bool { if z == NO_ZONE { self.no_zone } else { z < MAX_ZONES && self.zones[z as usize / 8] & (1 << (z % 8)) != 0 } }
    pub fn update(&mut self, store: &impl ChannelStore, zone: Option<ZoneId>, hidden: bool, bits: &mut [u8]) {
        let key = Mix::new().h(&store.chan_version()).h(&store.lists_versions()).h(&store.count()).h(&store.zones()).h(&zone).h(&hidden).get() | 1;
        if self.key != key {
            self.key = key; self.at = 0; self.total = if store.count() == 0 { 0 } else { MAX_CHANNELS }; self.count = 0;
            self.left = store.count().min(MAX_CHANNELS);
            bits.fill(0); self.zones.fill(0); self.no_zone = false;
        }
        for i in self.at..self.at.saturating_add(32).min(self.total) {
            let c = store.get(i);
            if c.is_some() { self.left = self.left.saturating_sub(1); }
            if let Some(c) = c.filter(|c| eligible(c) && (hidden || c.flags & FLAG_HIDDEN == 0)) {
                if c.zone == NO_ZONE { self.no_zone = true; }
                else if c.zone < MAX_ZONES { self.zones[c.zone as usize / 8] |= 1 << (c.zone % 8); }
                if zone.is_none_or(|z| c.zone == z) {
                    bits[i as usize / 8] |= 1 << (i % 8); self.count += 1;
                }
            }
            self.at = i + 1;
            if self.left == 0 { self.at = self.total; break; }
        }
    }
}

fn eligible(c: &Channel) -> bool { c.is_hf() && c.rx >= crate::chan::CH_LO && super::hf::channel_mode_ok(c.rx, c.cfg.mode) }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub(super) struct Memories { cur: Cursor, zone: Option<ZoneId>, picker: Option<Cursor> }
pub(super) fn refresh(app: &mut App, store: &impl ChannelStore) {
    let mut view = app.hf_station_index.mem_view;
    view.update(app, store); app.hf_station_index.mem_view = view;
}
impl Memories {
    pub const fn new() -> Self { Self { cur: Cursor { sel: 0, top: 0 }, zone: None, picker: None } }
    pub fn zone(self) -> Option<ZoneId> { self.zone }
    pub fn update(&mut self, app: &mut App, store: &impl ChannelStore) {
        if self.zone.is_some_and(|z| z != NO_ZONE && z >= store.zones()) { self.zone = None; }
        let index = &mut app.hf_station_index.memories;
        index.update(store, self.zone, app.set.show_hidden, &mut app.hf_station_index.bits);
        if !index.busy() && !index.keep(&app.hf_station_index.bits, self.cur.sel) { self.cur = Cursor::first(index.total, &|i| index.keep(&app.hf_station_index.bits, i)); }
    }
    pub fn moved(mut self, app: &App, store: &impl ChannelStore, d: i32) -> Self {
        let index = &app.hf_station_index.memories;
        if let Some(cur) = self.picker { self.picker = Some(cur.step(d, store.zones() + 2, 5, &|i| picker_keep(index, store, i))); }
        else { self.cur = self.cur.step(d, index.total, 5, &|i| index.keep(&app.hf_station_index.bits, i)); }
        self
    }
    pub fn picking(self) -> bool { self.picker.is_some() }
    pub fn back(mut self) -> Self { self.picker = None; self }
    pub fn zones(mut self, store: &impl ChannelStore) -> Self {
        let sel = self.zone.map_or(0, |z| if z == NO_ZONE { store.zones() + 1 } else { z + 1 });
        self.picker = Some(Cursor { sel, top: sel }); self
    }
    pub fn choose_zone(mut self, store: &impl ChannelStore) -> Self {
        if let Some(cur) = self.picker.take() {
            self.zone = match cur.sel { 0 => None, i if i == store.zones() + 1 => Some(NO_ZONE), i => Some(i - 1) };
            self.cur = Cursor::default();
        }
        self
    }
    fn selected(self, app: &App, store: &impl ChannelStore) -> Option<Channel> {
        app.hf_station_index.memories.keep(&app.hf_station_index.bits, self.cur.sel).then(|| store.get(self.cur.sel)).flatten().filter(eligible)
    }
    pub fn tune(self, app: &mut App, store: &impl ChannelStore) {
        if let Some(c) = self.selected(app, store) { super::hf::tune_memory(app, &c); }
    }
    pub fn read_row(self, app: &App, store: &impl ChannelStore, row: usize) -> Option<(Buf<48>, Buf<64>, bool)> {
        let index = &app.hf_station_index.memories;
        let mut page = [0; 5];
        let cur = self.picker.unwrap_or(self.cur);
        let n = if self.picker.is_some() {
            cur.rows(store.zones() + 2, 5, &|i| picker_keep(index, store, i), |r, i| page[r] = i)
        } else { cur.rows(index.total, 5, &|i| index.keep(&app.hf_station_index.bits, i), |r, i| page[r] = i) };
        let i = *page[..n].get(row)?;
        if self.picker.is_some() { return Some((Buf::from(zone_name(store, i).as_bytes()), Buf::new(), i == cur.sel)); }
        let c = store.get(i)?;
        let mut name = Buf::from(c.name()); if name.is_empty() { crate::slot::chan_label(c.num, &mut name); }
        let mut sub = Buf::from(crate::slot::mhz3(c.rx).as_bytes());
        let _ = uwrite!(sub, " {}", crate::slot::MODES.get(c.cfg.mode as usize).copied().unwrap_or("AM"));
        sub.push(b" "); sub.push(store.zone_label(c.zone, b"No zone", b"?").as_bytes());
        Some((Buf::from(name.as_bytes()), sub, i == cur.sel))
    }
    pub fn render(self, app: &mut App, lcd: &mut impl Panel, cx: &Cx<impl ChannelStore>) {
        let index = &app.hf_station_index.memories;
        let mut page = [0u16; 5];
        let rows = if let Some(cur) = self.picker {
            cur.rows(cx.store.zones() + 2, 5, &|i| picker_keep(index, cx.store, i), |r, i| page[r] = i)
        } else { self.cur.rows(index.total, 5, &|i| index.keep(&app.hf_station_index.bits, i), |r, i| page[r] = i) };
        let count = index.count;
        let busy = index.busy();
        super::stations::shift_rows(app, lcd, &page[..rows]);
        for (row, &i) in page[..rows].iter().enumerate() {
            let Some((name, sub, selected)) = self.read_row(app, cx.store, row) else { continue; };
            let c = self.picker.is_none().then(|| cx.store.get(i)).flatten();
            let rx = c.is_some_and(|c| app.hf_station_index.memory == Some(c.num) && c.rx == app.set.hf.freq);
            if !app.dirty(R_ROW + row, Mix::new().h(&i).h(&selected).b(name.as_bytes()).b(sub.as_bytes()).h(&rx).h(&c.map(|c| c.flags)).get()) { continue; }
            let y = 118 + row as i32 * 27;
            let bg = if selected { SURFACE } else { BG };
            ferrite_ui::canvas::banded(lcd, 0, y, 240, 27, bg, |lcd| {
                lcd.text4_rows(8, y + 12, w::fit(name.as_bytes(), &UI_12B, 180), &UI_12B, TEXT, bg, y, y + 14);
                if rx { lcd.text4_rows(212, y + 12, b"RX", &UI_12, GREEN, bg, y, y + 14); }
                lcd.text4_rows(8, y + 25, w::fit(sub.as_bytes(), &UI_12, 184), &UI_12, SUB, bg, y + 14, y + 27);
                if c.is_some_and(|c| c.skip()) { lcd.text4_rows(200, y + 25, b"skip", &UI_12, RED, bg, y + 14, y + 27); }
            });
        }
        for row in rows..5 { if app.dirty(R_ROW + row, 1) { lcd.fill(0, 118 + row as i32 * 27, 240, 27, BG); } }
        for row in 0..5 { app.drawn.hash[R_ROW + 5 + row] = if row < rows { page[row] as u32 + 1 } else { 0 }; }
        let empty = rows == 0;
        if app.dirty(R_SCROLL, Mix::new().h(&empty).h(&busy).get()) && empty {
            ferrite_ui::canvas::banded(lcd, 0, 118, 240, 135, BG, |lcd| {
                lcd.text4(12, 167, if busy { b"Reading memories..." } else { b"No HF memories" }, &UI_15B, AMBER, BG);
                lcd.text4(12, 193, b"Hold 9 in HF to save one.", &UI_12, SUB, BG);
            });
        }
        if app.dirty(R_HELP, Mix::new().h(&self).h(&count).h(&busy).h(&app.hf_station_index.memory).h(&cx.store.chan_version()).get()) {
            let mut details = Buf::<48>::new();
            if self.picker.is_some() { details.push(b"Choose an HF memory zone"); }
            else {
                details.push(self.zone.map_or(Buf::from(b"All zones".as_slice()), |z| cx.store.zone_label(z, b"No zone", b"?")).as_bytes());
                let _ = uwrite!(details, " \u{b7} {}", count);
            }
            ferrite_ui::canvas::banded(lcd, 0, 254, 240, 46, BG, |lcd| {
                lcd.text4_rows(8, 267, w::fit(details.as_bytes(), &UI_12, 224), &UI_12, TEXT, BG, 254, 270);
                lcd.text4_rows(8, 282, if self.picker.is_some() { b"OK Select   BACK Cancel" } else if app.menu_channel().is_some() { b"Hold ABC: edit tuned memory" } else { b"Hold 9: save playing frequency" }, &UI_12, DIM, BG, 270, 286);
                if busy { lcd.text4_rows(8, 296, b"Reading memories...", &UI_12, DIM, BG, 286, 300); }
            });
        }
    }
}
fn picker_keep(index: &Index, store: &impl ChannelStore, i: u16) -> bool { i == 0 || index.zone(if i == store.zones() + 1 { NO_ZONE } else { i - 1 }) }
fn zone_name(store: &impl ChannelStore, i: u16) -> Buf<16> {
    if i == 0 { Buf::from(b"All zones".as_slice()) } else { store.zone_label(if i == store.zones() + 1 { NO_ZONE } else { i - 1 }, b"No zone", b"?") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{chan::{channel, ChanWrite}, screens::{cov::T, nav::Dest, Screen}, slot::{SlotCfg, DEFAULT_CFG}};
    use ferrite_core::{keys::Key, msg::RadioCmd};

    fn add(t: &T, num: u16, zone: ZoneId, freq: u32, mode: u8, name: &str, flags: u8) {
        let mut c = channel(num, zone, freq, name, SlotCfg { mode, ..DEFAULT_CFG }); c.flags = flags;
        t.s.apply(ChanWrite::Put { ch: c, from: None });
    }
    fn settle(t: &mut T) {
        t.draw();
        for _ in 0..MAX_CHANNELS.div_ceil(32) {
            if !t.app.hf_station_index.memories.busy() { return; }
            t.draw();
        }
        assert!(!t.app.hf_station_index.memories.busy());
    }
    fn open() -> T {
        let mut t = T::new(); t.app.radio.ssb_patch = true; t.dev.selftest.ssb_patch = true;
        add(&t, 100, 0, 607_000, 2, "Shortwave", 0);
        add(&t, 101, 2, 707_400, 4, "Evening net", crate::chan::FLAG_SKIP);
        add(&t, 102, NO_ZONE, 90900, 2, "Medium wave", 0);
        add(&t, 103, 0, 710_000, 3, "Hidden net", FLAG_HIDDEN);
        t.live.mode = ferrite_core::msg::ModeLive::Hf { freq: t.app.set.hf.freq, rssi: -90, snr: 10, si4732: true, loading: 255 };
        t.open(Dest::HfMode); t.hold(Key::Digit(5)); t.tap(Key::VfoMem); t.draw();
        settle(&mut t);
        assert_eq!(t.name(), "HF memories"); t
    }
    #[test]
    fn memory_tabs_keep_the_receiver_and_knob_tunes_the_last_step_only() {
        let mut t = open(); let before = t.app.set.hf.freq; t.cmds();
        t.tap(Key::Down); assert_eq!(t.app.set.hf.freq, before);
        assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. })));
        t.tap(Key::Menu); assert_eq!((t.app.set.hf.freq, t.app.set.hf.mode), (707_400, 4));
        t.app.radio.hf_patch_seen = true; t.app.radio.hf_patch_at = 0; t.draw(); t.shows("RX Evening net"); t.cmds();
        t.knob(2); assert_eq!(t.app.set.hf.freq, 607_000);
        assert_eq!(t.cmds().iter().filter(|c| matches!(c, RadioCmd::Hf { on: true, .. })).count(), 1);
        t.knob(0); assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. })));
        let back = t.app.back;
        for _ in 0..4 { t.tap(Key::VfoMem); t.tap(Key::VfoMem); t.tap(Key::VfoMem); }
        assert_eq!(t.app.back, back); assert_eq!(t.app.set.hf.freq, 607_000);
        t.tap(Key::VfoMem); t.shows("Shortwave"); t.tap(Key::VfoMem); assert_eq!(t.name(), "HF stations"); t.tap(Key::VfoMem); assert_eq!(t.name(), "HF memories");
    }
    #[test]
    fn memory_zone_picker_never_retunes_and_filters_mixed_and_unzoned_channels() {
        let mut t = open(); let before = t.app.set.hf.freq; t.cmds();
        t.tap(Key::Star); t.knob(2); t.tap(Key::Menu); // second eligible zone, Repeaters
        settle(&mut t);
        t.shows("Evening net"); t.hides("Medium wave"); t.hides("Hidden net"); t.hides("UHF call");
        t.knob(1); assert_eq!(t.app.set.hf.freq, 707_400); // one-entry wrap tunes it
        t.cmds(); t.tap(Key::Star); t.knob(1); t.tap(Key::Exit); // cancel leaves the zone
        assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. })));
        t.shows("Evening net");
        t.tap(Key::Star); t.knob(1); t.tap(Key::Menu); // No zone
        settle(&mut t);
        t.shows("Medium wave");
        assert_eq!(t.app.hf_station_index.mem_view.read_row(&t.app, &t.s, 0).unwrap().0.as_bytes(), b"Medium wave");
        assert!(t.app.hf_station_index.mem_view.read_row(&t.app, &t.s, 1).is_none());
        t.app.radio.hf_patch_seen = true; t.app.radio.hf_patch_at = 0; t.draw(); t.shows("RX Evening net"); // browsing another zone keeps the playing name
        assert_ne!(before, 707_400);
        t.knob(1); assert_eq!(t.app.set.hf.freq, 90900);
    }
    #[test]
    fn save_from_memory_tab_uses_playing_entry_and_returns_to_the_list() {
        let mut t = open(); t.tap(Key::Menu); t.tap(Key::Down); // browse the other memory
        t.hold(Key::Digit(9));
        assert!(matches!(t.screen(), Screen::Save(_))); assert_eq!(t.app.text.as_bytes(), b"Shortwave");
        t.tap(Key::Up); t.tap(Key::Menu);
        assert_eq!(t.name(), "HF memories");
        let saved = (0..t.s.count()).filter_map(|i| t.s.by_number(i)).find(|c| c.num < 100 && c.rx == 607_000).unwrap();
        assert_eq!(saved.name(), b"Shortwave"); assert_eq!(saved.cfg.mode, 2);
        t.hold(Key::Menu); t.tap(Key::Exit); assert_eq!(t.name(), "HF memories");
    }
    #[test]
    fn memory_index_yields_reuses_results_and_tracks_record_changes() {
        let mut t = open();
        let key = t.app.hf_station_index.memories.key;
        t.draw(); assert_eq!(t.app.hf_station_index.memories.key, key);
        add(&t, 104, 2, 1_420_000, 3, "Day net", 0); settle(&mut t);
        assert_ne!(t.app.hf_station_index.memories.key, key); t.shows("Day net");
        t.app.set.show_hidden = true; settle(&mut t); t.shows("Hidden net");
        let c = t.s.get(100).unwrap(); let mut c = c; c.rx = 14_652_000;
        t.s.apply(ChanWrite::Put { ch: c, from: None }); settle(&mut t); t.hides("Shortwave");
    }
    #[test]
    fn empty_memory_list_stays_usable_without_a_catalogue_or_receiver_change() {
        let mut t = T::new(); t.open(Dest::HfMode); t.hold(Key::Digit(5)); t.tap(Key::VfoMem);
        settle(&mut t);
        t.shows("No HF memories"); t.cmds(); let before = t.app.set.hf.freq;
        t.knob(10); t.tap(Key::Menu); assert_eq!(t.app.set.hf.freq, before);
        assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. })));
        t.tap(Key::Star); t.tap(Key::Menu); t.shows("No HF memories");
    }
    #[test]
    fn same_frequency_memory_updates_its_name_without_restarting_audio() {
        let mut t = open(); add(&t, 104, 0, 607_000, 2, "Alternate name", 0); settle(&mut t);
        t.tap(Key::Menu); t.cmds(); t.knob(3);
        assert_eq!(t.app.set.hf.freq, 607_000); t.shows("RX Alternate name");
        assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. })));
    }
    #[test]
    fn memory_page_keys_browse_five_visible_entries_and_wrap_without_tuning() {
        let mut t = open();
        for num in 106..114 { add(&t, num, 0, 600_000 + num as u32 * 100, 2, "Shortwave memory", 0); }
        settle(&mut t); t.cmds(); let before = t.app.set.hf.freq;
        // VHF/UHF records and the hidden HF memory do not count towards a page.
        for (key, num) in [(Key::Right, 108), (Key::Right, 113), (Key::Right, 107), (Key::Left, 113)] {
            t.tap(key);
            assert_eq!(t.name(), "HF memories");
            assert_eq!(t.app.hf_station_index.mem_view.selected(&t.app, &t.s).unwrap().num, num);
            assert_eq!(t.app.set.hf.freq, before);
        }
        t.hold(Key::Right); assert_eq!(t.name(), "HF memories");
        assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. })));
        t.tap(Key::Hash); assert_eq!(t.name(), "HF memories");
    }
    #[test]
    fn memory_index_bounds_spi_work_and_does_not_reread_an_unchanged_store() {
        struct Records(core::cell::Cell<u16>);
        impl ChannelStore for Records {
            fn zones(&self) -> ZoneId { 1 }
            fn zone_name(&self, _: ZoneId) -> Option<crate::chan::Name> { None }
            fn zone_len(&self, _: ZoneId) -> u16 { 80 }
            fn zone_at(&self, _: ZoneId, i: u16) -> Option<Channel> { self.get(i) }
            fn count(&self) -> u16 { 80 }
            fn by_number(&self, _: u16) -> Option<Channel> { panic!("HF must not resolve list ranks"); }
            fn get(&self, i: u16) -> Option<Channel> {
                self.0.set(self.0.get() + 1);
                (i < 80).then(|| channel(i, 0, 607_000, "Shortwave", SlotCfg { mode: 2, ..DEFAULT_CFG }))
            }
        }
        let store = Records(core::cell::Cell::new(0)); let mut index = Index::new(); let mut bits = [0; MAX_CHANNELS as usize / 8];
        index.update(&store, None, false, &mut bits); assert_eq!(store.0.get(), 32); assert!(index.busy());
        index.update(&store, None, false, &mut bits); assert_eq!(store.0.get(), 64);
        index.update(&store, None, false, &mut bits); assert_eq!(store.0.get(), 80); assert!(!index.busy());
        for _ in 0..10 { index.update(&store, None, false, &mut bits); }
        assert_eq!(store.0.get(), 80); assert_eq!(index.count, 80);
        let mut t = T::new();
        let mut view = Memories { cur: Cursor { sel: 70, top: 66 }, ..Memories::new() };
        for _ in 0..3 {
            view.update(&mut t.app, &store);
            assert_eq!(view.cur, Cursor { sel: 70, top: 66 }, "a yielding rebuild retains a saved position beyond its first batch");
        }
    }
    #[test]
    fn sparse_memory_numbers_are_indexed_in_bounded_slices_including_the_last_record() {
        struct Sparse(core::cell::Cell<u16>);
        impl ChannelStore for Sparse {
            fn zones(&self) -> ZoneId { 1 }
            fn zone_name(&self, _: ZoneId) -> Option<crate::chan::Name> { None }
            fn zone_len(&self, _: ZoneId) -> u16 { 2 }
            fn zone_at(&self, _: ZoneId, _: u16) -> Option<Channel> { panic!("not a zone traversal"); }
            fn count(&self) -> u16 { 2 }
            fn by_number(&self, _: u16) -> Option<Channel> { panic!("not a rank traversal"); }
            fn get(&self, i: u16) -> Option<Channel> {
                self.0.set(self.0.get() + 1);
                [17, MAX_CHANNELS - 1].contains(&i).then(|| channel(i, 0, 710_000, "HF memory", SlotCfg { mode: 3, ..DEFAULT_CFG }))
            }
        }
        let store = Sparse(core::cell::Cell::new(0));
        let mut index = Index::new(); let mut bits = [0; MAX_CHANNELS as usize / 8];
        for _ in 0..MAX_CHANNELS.div_ceil(32) {
            let before = store.0.get();
            index.update(&store, None, false, &mut bits);
            assert!(store.0.get() - before <= 32);
        }
        assert!(!index.busy()); assert_eq!(index.count, 2);
        assert!(index.keep(&bits, 17) && index.keep(&bits, MAX_CHANNELS - 1));
        let before = store.0.get(); index.update(&store, None, false, &mut bits);
        assert_eq!(store.0.get(), before, "an idle index reads no records");
    }
}

crate::screens::shared::mix_fields!(Memories { cur, zone, picker });
