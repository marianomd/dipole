//! Resident HF receiver and broadcast list. The knob and up/down tune immediately; left/right page without retuning.
use super::lists::*;
use super::shared::{Mix, R_ROW, R_HELP, R_NOTE, R_TOP, R_SCROLL};
use super::{Cx, Hints, View};
use crate::{App, Screen, chan::ChannelStore, keys::{KeyEvent, Press}};
use ferrite_core::{hf_stations::{Catalogue, Entry}, keys::Key, msg::LiveAll};
use ferrite_ui::{assets::*, gfx::*, panel::Panel, text::{Buf, Zero}, widgets as w};
use ufmt::uwrite;

/// A bounded filter: the visible tab shares 1 KiB for catalogue rows or saved memories.
pub(crate) struct Index {
    pub(super) bits: [u8; 1024], at: u16, count: u16, minute: u32, mode: u8, now_only: bool, cat: Option<Catalogue>,
    saved: Option<Stations>, pub(super) tuned: Option<u16>, pub(crate) memory: Option<u16>,
    /// The tuned HF memory, like each Home slot's current channel. Never the browse cursor.
    pub(crate) channel: Option<crate::chan::Channel>,
    pub(crate) channel_version: u32,
    pub(super) memories: super::hfmemories::Index, history: History,
    pub(super) mem_view: super::hfmemories::Memories,
}
impl Index {
    pub const fn new() -> Self { Self { bits: [0; 1024], at: 0, count: 0, minute: u32::MAX, mode: u8::MAX, now_only: true, cat: None, saved: None, tuned: None, memory: None, channel: None, channel_version: u32::MAX, memories: super::hfmemories::Index::new(), mem_view: super::hfmemories::Memories::new(), history: History::new() } }
    pub(crate) fn text_owned(&self) -> bool { self.mode == 254 }
    pub(super) fn take_text(&mut self) {
        self.memories.invalidate(); self.mode = 254; self.bits.fill(b' ');
    }
    pub(crate) fn release_text(&mut self) {
        self.mode = u8::MAX; self.bits.fill(0); self.at = 0; self.count = 0;
        self.minute = u32::MAX; self.memories.invalidate();
    }
    pub(super) fn memory_name(&self, store: &impl ChannelStore, freq: u32, mode: u8, patch: bool) -> Option<Buf<48>> {
        self.memory.and_then(|n| store.get(n)).filter(|c| c.rx == freq && super::hf::memory_mode(c, patch) == mode).map(|c| {
            let mut name = Buf::from(c.name());
            if name.is_empty() { crate::slot::chan_label(c.num, &mut name); }
            Buf::from(name.as_bytes())
        })
    }
    /// An explicit programme choice wins when several scheduled stations share the same frequency.
    /// Without one, manual tuning still uses the schedule's first matching programme.
    pub(super) fn playing(&self, cat: Catalogue, freq: u32, mode: u8, utc: Option<u32>) -> Option<Entry> {
        self.tuned.and_then(|i| cat.entry(i)).filter(|e| e.freq == freq && station_mode(cat, *e) == mode)
            .or_else(|| (cat.nearest(freq)..cat.count).filter_map(|i| cat.entry(i)).take_while(|e| e.freq == freq)
                .find(|e| station_mode(cat, *e) == mode && cat.scheduled(*e, utc) == Some(true)))
    }
    fn contains(&self, i: u16) -> bool { i < 8192 && self.bits[i as usize / 8] & (1 << (i % 8)) != 0 }
    fn update(&mut self, c: Catalogue, utc: Option<u32>, now_only: bool, mode: u8) {
        if (self.now_only, self.mode) != (now_only, mode) {
            self.now_only = now_only; self.mode = mode;
            self.bits.fill(0); self.count = 0; self.at = 0;
        }
        let minute = utc.map_or(u32::MAX - 1, |u| u / 60);
        if self.minute != minute { self.at = 0; self.minute = minute; }
        if now_only && utc.is_none() { self.bits.fill(0); self.count = 0; self.at = c.count; return; }
        // A small amount of work each UI tick keeps input, audio and drawing responsive.
        for i in self.at..self.at.saturating_add(32).min(c.count) {
            let was = self.contains(i);
            let keep = c.entry(i).is_some_and(|e| station_mode(c, e) == mode && (!now_only || c.scheduled(e, utc) == Some(true)));
            if was != keep {
                self.bits[i as usize / 8] ^= 1 << (i % 8);
                if keep { self.count += 1; } else { self.count -= 1; }
            }
            self.at = i + 1;
        }
    }
}

/// Receive telemetry only: a bounded RAM history, with no extra tunes or flash writes.
struct History { context: (u32, u8), samples: [u8; 56], len: usize, at: u32, serial: u32 }
impl History {
    const fn new() -> Self { Self { context: (0, 0), samples: [0; 56], len: 0, at: 0, serial: 0 } }
    fn sample(&mut self, now: u32, freq: u32, mode: u8, live: &LiveAll) {
        if self.context != (freq, mode) {
            self.context = (freq, mode); self.len = 0; self.at = now.wrapping_sub(200); self.serial = self.serial.wrapping_add(1);
        }
        let ferrite_core::msg::ModeLive::Hf { freq: heard, rssi, loading, .. } = live.mode else { return; };
        if heard != freq || loading < 100 || now.wrapping_sub(self.at) < 200 { return; }
        self.at = now;
        self.samples.copy_within(1.., 0);
        self.samples[55] = ((rssi as i32 + 127).clamp(0, 90) * 22 / 90) as u8;
        self.len = (self.len + 1).min(self.samples.len()); self.serial = self.serial.wrapping_add(1);
    }
}

impl App {
    pub(crate) fn hf_signal_history(&self) -> &[u8] {
        let h = &self.hf_station_index.history;
        if h.context != (self.set.hf.freq, self.set.hf.mode) { return &[]; }
        &h.samples[h.samples.len() - h.len..]
    }
    pub(crate) fn hf_history_tick(&mut self, live: &LiveAll) {
        self.hf_station_index.history.sample(self.now, self.set.hf.freq, self.set.hf.mode, live);
    }
    /// Shared by Radio, Stations and Memories; baseline also places the compact label above the graph.
    pub(crate) fn draw_hf_signal_history(&mut self, lcd: &mut impl Panel, live: &LiveAll, freq: u32, baseline: i32, key: usize) {
        let signal = match live.mode {
            ferrite_core::msg::ModeLive::Hf { freq: heard, rssi, loading, .. } if heard == freq && loading >= 100 => super::hf::s_units(rssi, None),
            _ => Buf::from(b"--".as_slice()),
        };
        if self.dirty(key, Mix::new().h(&freq).h(&self.hf_station_index.history.serial).b(signal.as_bytes()).get()) {
            let samples = if freq == self.set.hf.freq { self.hf_signal_history() } else { &[] };
            ferrite_ui::canvas::banded(lcd, 174, baseline - 36, 58, 38, BG, |lcd| {
                lcd.text4_rows(174, baseline - 26, b"RF", &UI_12, DIM, BG, baseline - 36, baseline - 24);
                lcd.text4_rows(232 - text4_width(signal.as_bytes(), &UI_12), baseline - 26, signal.as_bytes(), &UI_12, TEXT, BG, baseline - 36, baseline - 24);
                for (i, &sample) in samples.iter().enumerate() {
                    let height = sample as i32;
                    if height > 0 { lcd.fill(175 + (56 - samples.len() + i) as i32, baseline - height, 1, height, BLUE); }
                }
                lcd.fill(175, baseline, 56, 1, LINE);
            });
        }
    }
    /// Request short, yielding UI slices only while the visible catalogue is checking UTC schedules.
    pub fn hf_stations_busy(&self) -> bool {
        matches!(self.screen, Screen::Stations(s) if if s.memories { self.hf_station_index.memories.busy() } else { self.hf_station_index.cat.is_some_and(|c| self.hf_station_index.at < c.count) })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Stations { cur: Cursor, now_only: bool, hf: super::hf::Hf, memories: bool }
pub fn open(app: &mut App) -> Screen {
    if !super::hf::in_hf(app) && (app.radio.keyed.is_some() || app.radio.mode == super::activity::Mode::Xb) { return super::hf::open(app); }
    let cat = Catalogue::open();
    app.hf_station_index.cat = cat;
    let sel = cat.map_or(0, |c| c.nearest(app.set.hf.freq));
    let hf = match app.screen { Screen::Hf(h) => super::hf::Hf { menu: false, n: 0, ..h }, _ => super::hf::Hf::new() };
    let mut view = app.hf_station_index.saved.map_or(Stations { cur: Cursor { sel, top: sel }, now_only: true, hf, memories: false }, |s| Stations { hf, ..s });
    if view.memories {
        app.hf_station_index.bits.fill(0); app.hf_station_index.count = 0;
        app.hf_station_index.at = 0; app.hf_station_index.minute = u32::MAX;
        view.memories = false;
    }
    if let Some(c) = cat { app.hf_station_index.update(c, app.sat_now(), view.now_only, app.set.hf.mode); }
    Screen::Stations(view)
}

/// HF options can be opened over the resident list, then BACK restores that list.
pub(crate) fn under_options(app: &App) -> bool {
    matches!(app.back.iter().rev().flatten().next(), Some(Screen::Stations(_)))
}

fn text<const N: usize>(cat: Catalogue, table: usize, id: u16) -> Buf<N> {
    let mut bytes = [0; N]; let n = cat.text(table, id, &mut bytes); Buf::from(&bytes[..n])
}
fn time<const N: usize>(v: u16, b: &mut Buf<N>) { let _ = uwrite!(b, "{}:{}", Zero((v / 60) as u32, 2), Zero((v % 60) as u32, 2)); }
fn local_time(v: u16, tz: u8) -> u16 { crate::gpsdata::local_clock(v as u32 * 60, tz).0 }
fn full_day(e: Entry) -> bool { e.end % 1440 == e.start }
fn start_text(e: Entry, tz: u8) -> Buf<8> {
    if full_day(e) { return Buf::from(b"24 h".as_slice()); }
    let mut b = Buf::new(); time(local_time(e.start, tz), &mut b); b
}
fn local_span(e: Entry, tz: u8) -> Buf<32> {
    if full_day(e) { return Buf::from(b"24 h".as_slice()); }
    let mut b = Buf::new();
    let start = local_time(e.start, tz);
    time(start, &mut b); b.push(b"-"); time(local_time(e.end, tz), &mut b);
    let duration = (e.end as i32 - e.start as i32 - 1).rem_euclid(1440) as u16 + 1;
    if start + duration >= 1440 { b.push(b" +1d"); }
    b.push(b" local"); b
}
fn waiting(minutes: u32) -> Buf<24> {
    let mut b = Buf::new();
    let _ = if minutes >= 1440 { uwrite!(b, "in {} d {} h", minutes / 1440, minutes % 1440 / 60) }
        else if minutes >= 60 { uwrite!(b, "in {} h {} min", minutes / 60, minutes % 60) }
        else { uwrite!(b, "in {} min", minutes) };
    b
}
fn relative(cat: Catalogue, e: Entry, utc: Option<u32>) -> (Buf<24>, bool) {
    let Some(utc) = utc else { return (Buf::from(b"--".as_slice()), false); };
    if cat.scheduled(e, Some(utc)) == Some(true) { return (Buf::from(b"Now".as_slice()), true); }
    (cat.next_start(e, utc).map_or_else(|| Buf::from(b"--".as_slice()), |at| waiting(at.saturating_sub(utc).div_ceil(60))), false)
}

fn station_mode(cat: Catalogue, e: Entry) -> u8 {
    cat.mode(e)
}

/// Keep the row's mode and countdown distinct; full words remain in the selected programme's details.
fn compact_when(text: &[u8]) -> Buf<24> {
    let mut out = Buf::new();
    let mut i = 0;
    while i < text.len() {
        if text[i..].starts_with(b"min") { out.push(b"m"); i += 3; }
        else { if text[i] != b' ' || i == 2 { out.push(&text[i..i + 1]); } i += 1; }
    }
    out
}

const LIST_TOP: i32 = 118;
const ROW_H: i32 = 27;
const ROWS: usize = 5;

/// Reuse the overlapping LCD rows and their dirty hashes. Spare list-region hashes hold the old row IDs,
/// so a redraw, wake or readback restores this state together with the rest of App::drawn.
pub(super) fn shift_rows(app: &mut App, lcd: &mut impl Panel, page: &[u16]) {
    if page.len() != ROWS { return; }
    let old: [u32; ROWS] = core::array::from_fn(|i| app.drawn.hash[R_ROW + ROWS + i]);
    if old.contains(&0) { return; }
    for n in 1..ROWS {
        let up = old[n..].iter().zip(&page[..ROWS - n]).all(|(&a, &b)| a == b as u32 + 1);
        let down = old[..ROWS - n].iter().zip(&page[n..]).all(|(&a, &b)| a == b as u32 + 1);
        if !up && !down { continue; }
        let amount = n as i32 * ROW_H * if up { -1 } else { 1 };
        if lcd.scroll_by(LIST_TOP, ROWS as i32 * ROW_H, amount) {
            let hashes = &mut app.drawn.hash[R_ROW..R_ROW + ROWS];
            if up { hashes.rotate_left(n); hashes[ROWS - n..].fill(0); }
            else { hashes.rotate_right(n); hashes[..n].fill(0); }
        }
        break;
    }
}
fn language(code: &[u8]) -> &[u8] {
    match code { b"E" => b"English", b"S" => b"Spanish", b"P" => b"Portuguese", b"F" => b"French", b"G" => b"German",
        b"C" => b"Chinese", b"R" => b"Russian", b"A" => b"Arabic", b"J" => b"Japanese", b"K" => b"Korean", _ => code }
}
fn distance(cat: Catalogue, row: u16, observer: Option<crate::data::Pos>, units: u8) -> Buf<16> {
    let Some((from, (lat, lon))) = observer.zip(cat.position(row)) else { return Buf::from(b"--".as_slice()); };
    let mut text = Buf::new();
    super::gps::dist_u(crate::gpsdata::great_circle_metres(from, crate::data::Pos { lat, lon }), units, &mut text);
    text
}
impl Stations {
    pub(crate) fn tuning_arrows(self) -> bool { !self.memories }
    pub(crate) fn receiver(self) -> super::hf::Hf { self.hf }
    pub(super) fn save_zone(self, app: &App) -> Option<crate::chan::ZoneId> {
        if self.memories { app.hf_station_index.mem_view.zone() } else { None }
    }
    pub(crate) fn empty_notice(self, app: &App) -> Option<[&'static [u8]; 3]> {
        if self.memories || app.hf_station_index.count != 0 { return None; }
        let cat = app.hf_station_index.cat?;
        Some(match (self.now_only, app.sat_now()) {
            (true, None) => [b"Date/time not set", b"Now needs a valid clock.", b"Hold MENU, then 0 6 6"],
            (true, Some(utc)) if utc < cat.begin || utc >= cat.end => [b"Catalogue expired", b"Check the date or update", b"the catalogue in Console."],
            _ if app.hf_station_index.at < cat.count => [b"Filtering stations", b"Matching receiver mode...", b"Please wait."],
            (true, _) => [b"No stations scheduled", b"For this mode and time.", b"* All / SIDE2 Mode"],
            _ => [match app.set.hf.mode { 2 => b"No AM stations", 3 => b"No USB stations", 4 => b"No LSB stations", 5 => b"No CW stations", _ => b"No matching stations" },
                b"Not listed in catalogue.", b"SIDE2 changes mode"],
        })
    }
    pub(crate) fn selected_freq(self, app: &App) -> Option<ferrite_core::freq::Freq10> { app.hf_station_index.cat.and_then(|c| c.entry(self.cur.sel)).map(|e| e.freq) }
    /// Bounded rows for the link/Console readback, using the same selection and schedule as the LCD.
    pub(crate) fn read_row(self, app: &App, store: &impl ChannelStore, row: usize) -> Option<(Buf<48>, Buf<64>, bool)> {
        if self.memories { return app.hf_station_index.mem_view.read_row(app, store, row); }
        let cat = app.hf_station_index.cat?;
        let mut page = [0u16; ROWS];
        let n = self.cur.rows(cat.count, ROWS as u16, &|i| self.keep(app, i), |r, i| page[r] = i);
        let i = *page[..n].get(row)?; let e = cat.entry(i)?;
        let name = text::<48>(cat, 0, e.name);
        let mut value = Buf::<64>::from(crate::slot::mhz3(e.freq).as_bytes()); value.push(b" ");
        value.push(text::<12>(cat, 2, e.country).as_bytes()); value.push(b" ");
        value.push(super::hf::mode_name(station_mode(cat, e)).as_bytes()); value.push(b" ");
        value.push(local_span(e, app.set.tz).as_bytes()); value.push(b" ");
        value.push(relative(cat, e, app.sat_now()).0.as_bytes());
        Some((name, value, self.playing_row(app) == Some(i)))
    }
    fn keep(self, app: &App, i: u16) -> bool { app.hf_station_index.contains(i) }
    /// The highlight describes reception, not a separate browse cursor.
    fn playing_row(self, app: &App) -> Option<u16> {
        let c = app.hf_station_index.cat?;
        let h = app.set.hf;
        let e = app.hf_station_index.playing(c, h.freq, h.mode, app.sat_now())?;
        if e.freq != h.freq || station_mode(c, e) != h.mode { return None; }
        (c.nearest(h.freq)..c.count).take_while(|&i| c.entry(i).is_some_and(|e| e.freq == h.freq))
            .find(|&i| c.entry(i) == Some(e))
    }
    /// Paging moves only the viewport. A subsequent tune starts from that visible page.
    fn paged(self, app: &App, direction: i32) -> Self {
        let Some(c) = app.hf_station_index.cat else { return self; };
        let anchor = Cursor { sel: self.cur.top, top: self.cur.top };
        let cur = anchor.step(direction * ROWS as i32, c.count, 1, &|i| self.keep(app, i));
        Self { cur, ..self }
    }
    fn tune_moved(self, app: &mut App, delta: i32) {
        if delta == 0 { return; }
        let Some(c) = app.hf_station_index.cat else { return; };
        let playing = self.playing_row(app);
        let (mut first, mut last, mut visible) = (None, None, false);
        self.cur.rows(c.count, ROWS as u16, &|i| self.keep(app, i), |_, i| {
            first.get_or_insert(i); last = Some(i); visible |= playing == Some(i);
        });
        let Some(edge) = (if delta > 0 { first } else { last }) else { return; };
        let (sel, steps) = if visible { (playing.unwrap_or(edge), delta) } else { (edge, delta - delta.signum()) };
        let cur = Cursor { sel, top: self.cur.top }.step(steps, c.count, ROWS as u16, &|i| self.keep(app, i));
        Self { cur, ..self }.tune(app);
    }
    fn refilter(self, app: &mut App) {
        let cur = app.hf_station_index.cat.map_or(Cursor::default(), |c| {
            app.hf_station_index.update(c, app.sat_now(), self.now_only, app.set.hf.mode);
            let sel = c.nearest(app.set.hf.freq); Cursor { sel, top: sel }
        });
        Self { cur, ..self }.put(app);
    }
    fn put(self, app: &mut App) { app.hf_station_index.saved = Some(self); app.screen = Screen::Stations(self); }
    fn radio(self, app: &mut App) {
        app.hf_station_index.mem_view = app.hf_station_index.mem_view.back();
        app.hf_station_index.saved = Some(self);
        app.screen = Screen::Hf(super::hf::Hf { menu: false, ..self.hf });
    }
    fn tune(self, app: &mut App) {
        let Some(freq) = self.selected_freq(app).filter(|_| self.keep(app, self.cur.sel)) else { return; };
        let mode = app.hf_station_index.cat.and_then(|c| c.entry(self.cur.sel).map(|e| station_mode(c, e))).unwrap_or(super::hf::AM);
        if app.set.hf.freq != freq || app.set.hf.mode != mode || app.radio.hf_seeking {
            super::hf::tune_recent(app, freq, mode);
        }
        app.hf_station_index.tuned = Some(self.cur.sel);
        app.hf_station_index.memory = None;
        self.put(app);
    }
}
impl View for Stations {
    fn own_side1(self) -> bool { true }
    fn own_arrows(self) -> bool { true }
    fn options(self, app: &mut App) -> bool {
        if !self.hf.loaded { return true; }
        app.hf_station_index.saved = Some(self);
        app.open_screen(Screen::Hf(super::hf::Hf { menu: true, row: 0, n: 0, ..self.hf }));
        true
    }
    fn name(self) -> &'static str { if self.memories { "HF memories" } else { "HF stations" } }
    fn title(self, _: &App, b: &mut Buf<10>) { b.set(b"HF"); }
    fn key(self, app: &mut App, e: KeyEvent, store: &impl ChannelStore) {
        if e.key == Key::Digit(9) && e.press == Press::Long {
            app.hf_station_index.saved = Some(self);
            return super::save::open_hf(app, store);
        }
        if (e.key, e.press) == (Key::VfoMem, Press::Short) {
            if self.memories { return self.radio(app); }
            let me = Self { memories: true, ..self };
            app.hf_station_index.mem_view = app.hf_station_index.mem_view.back();
            // Only one tab is visible: reuse its filter bitmap, keeping separate cursors and controls.
            app.hf_station_index.memories.invalidate(); super::hfmemories::refresh(app, store);
            app.redraw_all(); me.put(app); return;
        }
        if (e.key, e.press) == (Key::Slot, Press::Long) && !app.hf_station_index.mem_view.picking() {
            return super::chedit::open_hf(app);
        }
        if !self.memories && (e.key, e.press) == (Key::Hash, Press::Short) { app.open(super::nav::Dest::Rtty); return; }
        if self.memories {
            let mut mem = app.hf_station_index.mem_view;
            match (e.key, e.press) {
                (Key::Up | Key::Down, Press::Short | Press::Repeat) => mem = mem.moved(app, store, if e.key == Key::Up { -1 } else { 1 }),
                (Key::Left | Key::Right, Press::Short | Press::Repeat) => mem = mem.moved(app, store, ROWS as i32 * if e.key == Key::Left { -1 } else { 1 }),
                (Key::Menu, Press::Short) if mem.picking() => { mem = mem.choose_zone(store); mem.update(app, store); app.redraw_all(); }
                (Key::Menu, Press::Short) => mem.tune(app, store),
                (Key::Star, Press::Short) => { mem = mem.zones(store); app.redraw_all(); }
                (Key::Exit, Press::Short) if mem.picking() => { mem = mem.back(); app.redraw_all(); }
                (Key::Exit, Press::Short) => return self.radio(app),
                _ => {}
            }
            app.hf_station_index.mem_view = mem;
            self.put(app); return;
        }
        match (e.key, e.press) {
            (Key::Up, Press::Short | Press::Repeat) => self.tune_moved(app, -1),
            (Key::Down, Press::Short | Press::Repeat) => self.tune_moved(app, 1),
            (Key::Left, Press::Short | Press::Repeat) => self.paged(app, -1).put(app),
            (Key::Right, Press::Short | Press::Repeat) => self.paged(app, 1).put(app),
            (Key::Menu, Press::Short) => { self.options(app); },
            (Key::Exit, Press::Short) => self.radio(app),
            (Key::Side(2), Press::Short) => {
                if super::hf::cycle_mode(app, &super::hf::MODE_ORDER[..4]) { self.refilter(app); }
                else { app.show_toast(b"Mode", if app.radio.ssb_patch { b"SSB below 30 MHz" } else { b"Install SSB support" }, false); }
            }
            (Key::Star, Press::Short) => Self { now_only: !self.now_only, ..self }.refilter(app),
            _ => {}
        }
    }
    fn knob(self, app: &mut App, d: i32, store: &impl ChannelStore) {
        if d == 0 { return; }
        if self.memories {
            let mem = app.hf_station_index.mem_view.moved(app, store, d);
            if !mem.picking() { mem.tune(app, store); }
            app.hf_station_index.mem_view = mem; self.put(app);
        } else { self.tune_moved(app, d); }
    }
    fn ptt(self, app: &mut App, down: bool) { self.hf.ptt(app, down); }
    fn tick(self, app: &mut App, live: &LiveAll) {
        let mut me = Self { hf: self.hf.receive_tick(app, live), ..self };
        if let Some(c) = app.hf_station_index.cat.filter(|_| !self.memories) {
            let utc = app.sat_now();
            app.hf_station_index.update(c, utc, self.now_only, app.set.hf.mode);
            if app.hf_station_index.at == c.count && !self.keep(app, self.cur.sel) {
                let cur = Cursor::first(c.count, &|i| self.keep(app, i));
                me.cur = cur;
            }
        }
        me.put(app);
    }
    fn render(self, app: &mut App, lcd: &mut impl Panel, cx: &Cx<impl ChannelStore>) {
        if self.memories { super::hfmemories::refresh(app, cx.store); }
        self.draw(app, lcd, cx);
    }
    fn hints(self, app: &App) -> Hints {
        if self.memories && app.hf_station_index.mem_view.picking() { return crate::hints!("Knob" "Zone", "OK" "Select", "BACK" "Cancel"); }
        if self.memories { crate::hints!("Knob" "Tune", "*" "Zone", "V/M" "Radio") }
        else if self.now_only { crate::hints!("SIDE2" "Mode", "*" "All", "#" "RTTY") }
        else { crate::hints!("SIDE2" "Mode", "*" "Now", "#" "RTTY") }
    }
}
impl Stations {
    fn draw(self, app: &mut App, lcd: &mut impl Panel, cx: &Cx<impl ChannelStore>) {
        let utc = app.sat_now();
        app.page(lcd, ());
        let h = app.set.hf;
        if app.dirty(11, Mix::new().h(&h.mode).h(&h.agc).b(h.bw_text().as_bytes()).h(&app.receive_prefs.power_line).get()) {
            super::hf::header(lcd, &h, b"", h.mode == super::hf::AM && h.freq < super::hf::CHIP1_FROM && app.receive_prefs.power_line);
        }
        if app.dirty(12, Mix::new().h(&h.freq).get()) {
            w::freq(lcd, 8, 166, 78, h.freq, &DIG_28, &DIG_17, TEXT, SUB, BG);
        }
        app.draw_hf_signal_history(lcd, cx.live, h.freq, 79, 13);
        let loading = self.hf.shown(app, cx.live).loading.is_some();
        if app.dirty(18, Mix::new().h(&h.freq).h(&h.mode).h(&utc.map(|u| u / 60)).h(&app.hf_station_index.tuned).h(&app.hf_station_index.memory).h(&cx.store.chan_version()).h(&loading).get()) {
            let mut name = Buf::<64>::new();
            if let Some(memory) = app.hf_station_index.memory_name(cx.store, h.freq, h.mode, app.radio.ssb_patch) { name.push(b"RX "); name.push(memory.as_bytes()); }
            else if let Some(cat) = app.hf_station_index.cat {
                let station = app.hf_station_index.playing(cat, h.freq, h.mode, utc);
                if let Some(e) = station { name.push(b"RX "); name.push(text::<48>(cat, 0, e.name).as_bytes()); }
            }
            if loading { name.set(b"Loading SSB support..."); }
            ferrite_ui::canvas::banded(lcd, 0, 82, 240, 17, BG, |lcd| {
                lcd.text4_rows(8, 95, w::fit(name.as_bytes(), &UI_12B, 224), &UI_12B, GREEN, BG, 82, 99);
            });
        }
        if app.dirty(R_TOP, Mix::new().h(&self.memories).get()) {
            ferrite_ui::canvas::banded(lcd, 0, 99, 240, 19, BG, |lcd| {
                for (x, label, active) in [(8, b"Stations".as_slice(), !self.memories), (90, b"Memories".as_slice(), self.memories)] {
                    lcd.text4_rows(x, 112, label, &UI_12B, if active { BLUE } else { DIM }, BG, 99, 116);
                    if active { lcd.fill(x, 115, text4_width(label, &UI_12B), 2, BLUE); }
                }
                w::key_label_in(lcd, 168, 112, "V/M", "", (DIM, DIM, BG), true);
                lcd.fill(0, 117, 240, 1, LINE);
            });
        }
        if self.memories { app.hf_station_index.mem_view.render(app, lcd, cx); return; }
        let indexing = app.hf_station_index.cat.is_some_and(|c| app.hf_station_index.at < c.count);
        let playing = self.playing_row(app);
        let observer = cx.store.data().fix().filter(|f| cx.dev.gps == ferrite_core::msg::GpsState::Fix
            || f.phone || f.age_s == crate::gpsdata::FIXED_AGE).map(|f| f.pos.on_globe());
        if !app.gate((self, (h.freq, h.mode), utc.map(|u| u / 60), app.set.tz, indexing, app.hf_station_index.count, observer, (app.set.units, playing))) { return; }
        let Some(cat) = app.hf_station_index.cat else {
            lcd.text4(12, 150, b"HF catalogue unavailable", &UI_12, TEXT, BG);
            lcd.text4(12, 173, b"Install the complete update", &UI_12, DIM, BG);
            return;
        };
        let count = app.hf_station_index.count;
        let label: &[u8] = if self.now_only { b"Now" } else { b"All" };
        if app.dirty(17, Mix::new().b(label).get()) {
            ferrite_ui::canvas::banded(lcd, 192, 99, 48, 17, BG, |lcd| {
                w::tag(lcd, 232, 99, label, BLUE, BG);
            });
        }
        let mut page = [0u16; ROWS];
        let rows = self.cur.rows(cat.count, ROWS as u16, &|i| self.keep(app, i), |row, i| page[row] = i);
        let notice = if rows == 0 { self.empty_notice(app) } else { None };
        let notice_changed = app.dirty(R_SCROLL, Mix::new().h(&notice).get());
        // Empty notices occupy the list rows; redraw every row when the notice changes or disappears.
        if notice_changed { app.forget(R_ROW, ROWS); }
        shift_rows(app, lcd, &page[..rows]);
        for (row, &i) in page[..rows].iter().enumerate() {
            if let Some(e) = cat.entry(i) {
                let tuned = playing == Some(i);
                if !app.dirty(R_ROW + row, Mix::new().h(&i).h(&tuned).h(&utc.map(|u| u / 60)).h(&app.set.tz).get()) { continue; }
                let y = LIST_TOP + row as i32 * ROW_H;
                let bg = if tuned { SURFACE } else { BG };
                let name = text::<48>(cat, 0, e.name);
                let f = crate::slot::mhz3(e.freq);
                let start = if tuned { Buf::from(b"RX".as_slice()) } else { start_text(e, app.set.tz) };
                let country = text::<12>(cat, 2, e.country);
                let (when, now) = relative(cat, e, utc);
                let when = compact_when(when.as_bytes());
                let mode = super::hf::mode_name(station_mode(cat, e));
                ferrite_ui::canvas::banded(lcd, 0, y, 240, ROW_H, bg, |lcd| {
                    lcd.text4_rows(8, y + 12, w::fit(name.as_bytes(), &UI_12B, 180), &UI_12B, TEXT, bg, y, y + 14);
                    lcd.text4_rows(196, y + 12, start.as_bytes(), &UI_12, if tuned { GREEN } else { DIM }, bg, y, y + 14);
                    lcd.text4_rows(8, y + 25, f.as_bytes(), &UI_12, BLUE, bg, y + 14, y + ROW_H);
                    lcd.text4_rows(84, y + 25, w::fit(country.as_bytes(), &UI_12, 30), &UI_12, DIM, bg, y + 14, y + ROW_H);
                    lcd.text4_rows(120, y + 25, mode.as_bytes(), &UI_12, SUB, bg, y + 14, y + ROW_H);
                    let x = 232 - text4_width(when.as_bytes(), &UI_12);
                    lcd.text4_rows(x, y + 25, when.as_bytes(), &UI_12, if now { GREEN } else { DIM }, bg, y + 14, y + ROW_H);
                });
            }
        }
        for row in rows..ROWS {
            if app.dirty(R_ROW + row, 1) { lcd.fill(0, LIST_TOP + row as i32 * ROW_H, 240, ROW_H, BG); }
        }
        if let Some(lines) = notice.filter(|_| notice_changed) {
            ferrite_ui::canvas::banded(lcd, 0, LIST_TOP, 240, ROWS as i32 * ROW_H, BG, |lcd| {
                lcd.text4(12, 167, w::fit(lines[0], &UI_15B, 216), &UI_15B, AMBER, BG);
                lcd.text4(12, 193, w::fit(lines[1], &UI_12, 216), &UI_12, TEXT, BG);
                lcd.text4(12, 219, w::fit(lines[2], &UI_12, 216), &UI_12, DIM, BG);
            });
        }
        for row in 0..ROWS { app.drawn.hash[R_ROW + ROWS + row] = if row < rows { page[row] as u32 + 1 } else { 0 }; }
        let away = app.hf_station_index.cat.map_or_else(Buf::new, |c| playing.map_or_else(Buf::new, |row| distance(c, row, observer, app.set.units)));
        if app.dirty(R_HELP, Mix::new().h(&playing).h(&rows).h(&app.set.tz).h(&utc.map(|u| u / 60)).b(away.as_bytes()).get()) {
          ferrite_ui::canvas::banded(lcd, 0, 254, 240, 30, BG, |lcd| {
          if let Some(e) = playing.and_then(|row| cat.entry(row)) {
            let lang = text::<32>(cat, 1, e.language);
            let details = local_span(e, app.set.tz);
            lcd.text4_rows(8, 266, w::fit(details.as_bytes(), &UI_12, 224), &UI_12, TEXT, BG, 254, 268);
            let mut sub = Buf::<48>::from(language(lang.as_bytes())); sub.push(" \u{b7} ".as_bytes());
            sub.push(relative(cat, e, utc).0.as_bytes());
            let x = 232 - text4_width(away.as_bytes(), &UI_12);
            lcd.text4_rows(8, 280, w::fit(sub.as_bytes(), &UI_12, x - 16), &UI_12, DIM, BG, 268, 284);
            lcd.text4_rows(x, 280, away.as_bytes(), &UI_12, TEXT, BG, 268, 284);
          }
          });
        }
        let status: &[u8] = if utc.is_none() { b"Set radio date/time" }
            else if utc.is_some_and(|u| u < cat.begin || u >= cat.end) { b"Catalogue season expired" }
            else if app.hf_station_index.at < cat.count { b"Filtering stations..." }
            else { b"" };
        let mut source = Buf::<32>::from(b"EiBi ".as_slice()); source.push(&cat.season[..3]);
        let _ = uwrite!(source, " \u{b7} {}", count);
        let mut zone = Buf::<16>::new(); app.set.tz_text(&mut zone);
        if app.dirty(R_NOTE, Mix::new().b(source.as_bytes()).b(zone.as_bytes()).b(status).get()) {
            ferrite_ui::canvas::banded(lcd, 0, 284, 240, 16, BG, |lcd| {
                let x = 232 - text4_width(zone.as_bytes(), &UI_12);
                let left = if status.is_empty() { source.as_bytes() } else { status };
                lcd.text4_rows(8, 296, w::fit(left, &UI_12, x - 16), &UI_12, DIM, BG, 284, 300);
                lcd.text4_rows(x, 296, zone.as_bytes(), &UI_12, DIM, BG, 284, 300);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(t: &mut crate::screens::cov::T) -> std::vec::Vec<u16> {
        let cat = t.app.hf_station_index.cat.unwrap();
        let utc = t.app.sat_now(); let mode = t.app.set.hf.mode;
        t.app.hf_station_index.update(cat, utc, false, mode);
        while t.app.hf_station_index.at < cat.count { t.app.hf_station_index.update(cat, utc, false, mode); }
        let Screen::Stations(list) = t.screen() else { panic!() };
        Stations { now_only: false, ..list }.put(&mut t.app);
        (0..cat.count).filter(|&i| t.app.hf_station_index.contains(i)).collect()
    }

    #[test]
    fn held_station_arrows_use_saved_hf_timing_for_local_and_console_keys() {
        for ms in [30, 150, 200, 1000] {
            for (key, code, direction) in [(Key::Up, 7, -1), (Key::Down, 8, 1)] {
                for remote in [false, true] {
                    let mut t = crate::screens::cov::T::ready();
                    t.dev.selftest.ssb_patch = true; t.draw();
                    t.open(super::super::nav::Dest::HfStations);
                    let rows = all(&mut t);
                    let Screen::Stations(list) = t.screen() else { panic!() };
                    Stations { cur: Cursor { sel: rows[100], top: rows[100] }, now_only: false, ..list }.tune(&mut t.app);
                    t.app.tuning.hf_repeat_ms = ms;
                    let began = t.t;
                    if remote { t.app.remote_press(code, crate::remote::Press::Down, 1, began, &t.s).unwrap(); }
                    else { t.app.key_down(key, began, &t.s); }
                    let period = ms as u32;
                    for (elapsed, steps) in [(399, 0), (400, 1), (400 + period - 1, 1), (400 + period, 2),
                        (400 + 4 * period + 17, 3), (400 + 5 * period + 16, 3), (400 + 5 * period + 17, 4)] {
                        t.t = began + elapsed; t.app.tick(t.t, &t.live, &t.s);
                        assert_eq!(t.app.hf_station_index.tuned, Some(rows[(100 + direction * steps) as usize]),
                            "{key:?}, {ms}ms, remote={remote}, elapsed={elapsed}: no catch-up burst");
                    }
                    if remote { t.app.remote_press(code, crate::remote::Press::Up, 1, t.t + 1, &t.s).unwrap(); }
                    else { t.app.key_up(key, t.t + 1, &t.s); }
                    assert_eq!(t.app.hf_station_index.tuned, Some(rows[(100 + direction * 4) as usize]), "release adds no station");
                }
            }
        }
    }

    #[test]
    fn station_page_keys_keep_normal_repeat_instead_of_the_tuning_delay() {
        let mut t = crate::screens::cov::T::ready();
        t.open(super::super::nav::Dest::HfStations);
        let rows = all(&mut t);
        let Screen::Stations(list) = t.screen() else { panic!() };
        Stations { cur: Cursor { sel: rows[0], top: rows[0] }, now_only: false, ..list }.put(&mut t.app);
        t.app.tuning.hf_repeat_ms = 1000;
        let before = t.app.set.hf;
        t.press(Key::Right, 650);
        let Screen::Stations(list) = t.screen() else { panic!() };
        assert_eq!(list.cur.top, rows[15], "three page repeats at 400/500/600ms");
        assert_eq!(t.app.set.hf, before, "paging does not retune");
    }

    #[test]
    fn page_keys_browse_the_now_filter_without_tuning_or_switching_tabs() {
        let mut t = crate::screens::cov::T::ready();
        t.app.sat_clock(Some(ferrite_core::gps::unix_time(41226, 190600).unwrap()), false, None);
        t.open(super::super::nav::Dest::HfStations); t.wait(25_000);
        let cat = t.app.hf_station_index.cat.unwrap();
        let rows: std::vec::Vec<_> = (0..cat.count).filter(|&i| t.app.hf_station_index.contains(i)).collect();
        assert!(rows.len() > ROWS);
        let Screen::Stations(list) = t.screen() else { panic!() };
        Stations { cur: Cursor { sel: rows[0], top: rows[0] }, ..list }.put(&mut t.app);
        t.cmds(); let before = t.app.set.hf.freq;
        for (key, expected) in [(Key::Right, rows[ROWS]), (Key::Left, rows[0]), (Key::Left, rows[rows.len() - ROWS])] {
            t.tap(key);
            let Screen::Stations(list) = t.screen() else { panic!() };
            assert!(!list.memories); assert_eq!(list.cur.sel, expected);
            assert_eq!(t.app.set.hf.freq, before);
        }
        assert!(!t.cmds().iter().any(|c| matches!(c, ferrite_core::msg::RadioCmd::Hf { .. })));
    }

    #[test]
    fn arrows_tune_immediately_while_pages_leave_only_the_playing_row_highlighted() {
        let mut t = crate::screens::cov::T::ready();
        t.dev.selftest.ssb_patch = true; t.draw();
        t.open(super::super::nav::Dest::HfStations);
        let rows = all(&mut t);
        let cat = t.app.hf_station_index.cat.unwrap();
        let Screen::Stations(list) = t.screen() else { panic!() };
        Stations { cur: Cursor { sel: rows[0], top: rows[0] }, now_only: false, ..list }.tune(&mut t.app);
        t.tap(Key::Down);
        assert_eq!(t.app.hf_station_index.tuned, Some(rows[1]));
        t.tap(Key::Up);
        assert_eq!(t.app.hf_station_index.tuned, Some(rows[0]));
        let Screen::Stations(list) = t.screen() else { panic!() };
        list.key(&mut t.app, KeyEvent { key: Key::Down, press: Press::Repeat }, &t.s); t.draw();
        assert_eq!(t.app.hf_station_index.tuned, Some(rows[1]));
        t.cmds();
        let before = (t.app.set.hf.freq, t.app.set.hf.mode);
        t.tap(Key::Right);
        let Screen::Stations(page) = t.screen() else { panic!() };
        assert_eq!(page.cur.top, rows[5]);
        assert_eq!((t.app.set.hf.freq, t.app.set.hf.mode), before);
        assert!((0..ROWS).all(|row| !page.read_row(&t.app, &t.s, row).unwrap().2));
        assert!(!t.cmds().iter().any(|c| matches!(c, ferrite_core::msg::RadioCmd::Hf { .. })));
        t.tap(Key::Down);
        assert_eq!(t.app.hf_station_index.tuned, Some(rows[5]), "tune the first visible row after paging away");
        assert_eq!(t.app.set.hf.freq, cat.entry(rows[5]).unwrap().freq);
        t.tap(Key::Right); t.tap(Key::Up);
        assert_eq!(t.app.hf_station_index.tuned, Some(rows[14]), "up starts at the last visible row");
        for mode in [1, 2, 3, crate::zonewatch::ONLY] {
            t.app.watch = mode;
            assert_eq!(t.app.status_bar(&t.live, &t.dev).watch, 0, "HF pauses the saved watch mode");
        }
        t.live.mode = ferrite_core::msg::ModeLive::Hf { freq: t.app.set.hf.freq, rssi: -80, snr: 12, si4732: true, loading: 255 };
        t.wait(100); t.cmds(); t.tap(Key::Menu);
        assert!(matches!(t.screen(), Screen::Hf(h) if h.menu));
        assert_eq!(t.app.hf_station_index.tuned, Some(rows[14]), "options keep the tuned programme");
        assert!(!t.cmds().iter().any(|c| matches!(c, ferrite_core::msg::RadioCmd::Hf { .. })));
    }

    #[test]
    fn knob_tunes_the_now_selection_once_per_event_and_wraps_within_the_filter() {
        use ferrite_core::msg::RadioCmd;
        let mut t = crate::screens::cov::T::ready();
        t.dev.selftest.ssb_patch = true;
        t.draw();
        t.app.sat_clock(Some(ferrite_core::gps::unix_time(41226, 190600).unwrap()), false, None);
        t.open(super::super::nav::Dest::HfStations);
        t.wait(25_000);
        let cat = t.app.hf_station_index.cat.unwrap();
        let rows: std::vec::Vec<_> = (0..cat.count).filter(|&i| t.app.hf_station_index.contains(i)).collect();
        assert!(rows.len() > 3);
        let Screen::Stations(list) = t.screen() else { panic!() };
        Stations { cur: Cursor { sel: rows[0], top: rows[0] }, ..list }.tune(&mut t.app);
        t.cmds();
        t.knob(3);
        let chosen = cat.entry(rows[3]).unwrap();
        let Screen::Stations(list) = t.screen() else { panic!() };
        assert_eq!(list.cur.sel, rows[3]);
        assert_eq!((t.app.set.hf.freq, t.app.set.hf.mode), (chosen.freq, station_mode(cat, chosen)));
        assert_eq!(t.app.hf_station_index.tuned, Some(rows[3]));
        assert_eq!(t.cmds().iter().filter(|c| matches!(c, RadioCmd::Hf { on: true, .. })).count(), 1,
                   "a batched turn tunes its final station, without queueing intermediate retunes");
        Stations { cur: Cursor { sel: *rows.last().unwrap(), top: *rows.last().unwrap() }, ..list }.tune(&mut t.app);
        t.knob(1);
        assert_eq!(t.app.hf_station_index.tuned, Some(rows[0]));
        t.knob(-1);
        assert_eq!(t.app.hf_station_index.tuned, rows.last().copied());
    }

    #[test]
    fn knob_handles_an_empty_now_list_and_a_single_station_without_unnecessary_retunes() {
        use ferrite_core::msg::RadioCmd;
        let mut t = crate::screens::cov::T::ready();
        t.app.sat_clock(None, false, None);
        t.open(super::super::nav::Dest::HfStations);
        let before = t.app.set.hf.freq;
        t.cmds();
        for delta in [0, 1, -1] { t.knob(delta); }
        assert_eq!(t.app.set.hf.freq, before);
        assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. })));
        let cat = t.app.hf_station_index.cat.unwrap();
        let first = cat.entry(0).unwrap();
        t.app.hf_station_index.bits.fill(0);
        t.app.hf_station_index.bits[0] = 1;
        t.app.hf_station_index.count = 1;
        t.app.set.hf.freq = first.freq + 500;
        t.knob(1);
        assert_eq!(t.app.set.hf.freq, first.freq);
        assert_eq!(t.app.hf_station_index.tuned, Some(0));
        assert_eq!(t.cmds().iter().filter(|c| matches!(c, RadioCmd::Hf { on: true, .. })).count(), 1);
        t.knob(-1);
        assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. })), "wrapping one station keeps its audio");
    }

    #[test]
    fn knob_changes_the_programme_name_on_a_shared_frequency_without_restarting_rf() {
        use ferrite_core::msg::RadioCmd;
        let mut t = crate::screens::cov::T::ready();
        t.open(super::super::nav::Dest::HfStations);
        all(&mut t);
        let cat = t.app.hf_station_index.cat.unwrap();
        let i = (0..cat.count - 1).find(|&i| {
            let (a, b) = (cat.entry(i).unwrap(), cat.entry(i + 1).unwrap());
            a.freq == b.freq && a.name != b.name && a.freq < super::super::hf::CHIP1_FROM
                && station_mode(cat, a) == super::super::hf::AM && station_mode(cat, b) == super::super::hf::AM
        }).unwrap();
        let entry = cat.entry(i + 1).unwrap();
        t.app.set.hf.freq = entry.freq;
        t.app.set.hf.mode = super::super::hf::AM;
        t.app.hf_station_index.tuned = Some(i);
        let Screen::Stations(list) = t.screen() else { panic!() };
        Stations { cur: Cursor { sel: i, top: i }, now_only: false, ..list }.put(&mut t.app);
        t.cmds();
        t.knob(1);
        assert_eq!(t.app.hf_station_index.tuned, Some(i + 1));
        assert_eq!(t.app.hf_station_index.playing(cat, entry.freq, super::super::hf::AM, None), Some(entry));
        assert!(!t.cmds().iter().any(|c| matches!(c, RadioCmd::Hf { .. })), "a programme label change must not interrupt audio");
    }

    #[test]
    fn hf_distance_uses_the_globe_and_existing_units_and_updates_when_position_changes() {
        use crate::data::Pos;
        let zero = Pos { lat: 0, lon: 0 };
        for (a, b, expected) in [
            (zero, zero, 0), (zero, Pos { lat: 0, lon: 10_000_000 }, 111_195),
            (zero, Pos { lat: 0, lon: 900_000_000 }, 10_007_557),
            (zero, Pos { lat: 0, lon: 1_800_000_000 }, 20_015_114),
            (Pos { lat: 0, lon: 1_790_000_000 }, Pos { lat: 0, lon: -1_790_000_000 }, 222_390),
        ] { assert!(crate::gpsdata::great_circle_metres(a, b).abs_diff(expected) <= 3); }
        let cat = Catalogue::open().unwrap();
        let row = (0..cat.count).find(|&i| cat.position(i).is_some()).unwrap();
        let unknown = (0..cat.count).find(|&i| cat.position(i).is_none()).unwrap();
        assert_eq!(distance(cat, row, None, 0).as_bytes(), b"--");
        assert_eq!(distance(cat, unknown, Some(zero), 0).as_bytes(), b"--");
        let mut t = crate::screens::cov::T::ready();
        t.open(super::super::nav::Dest::HfStations);
        all(&mut t);
        let Screen::Stations(list) = t.screen() else { panic!() };
        Stations { cur: Cursor { sel: row, top: row }, now_only: false, ..list }.tune(&mut t.app);
        let mut fix = t.s.fix.get().unwrap(); fix.pos = zero;
        t.s.fix.set(Some(fix));
        for (units, suffix) in [(0, "km"), (1, "mi"), (2, "nmi")] {
            t.app.set.units = units; t.draw();
            let label = distance(cat, row, Some(zero), units);
            assert!(label.as_bytes().ends_with(suffix.as_bytes()));
            t.shows(core::str::from_utf8(label.as_bytes()).unwrap());
            let pixels = t.fb.px.clone(); t.app.redraw_all(); t.draw(); assert_eq!(pixels, t.fb.px);
        }
        let with_fix = t.fb.px[268 * 240..284 * 240].to_vec();
        t.s.fix.set(None); t.draw();
        assert_ne!(with_fix, t.fb.px[268 * 240..284 * 240], "loss of position clears the previous distance");
    }

    #[test]
    fn shared_frequency_keeps_the_explicit_programme_in_both_receiver_views() {
        use ferrite_core::msg::ModeLive;
        let cat = Catalogue::open().unwrap();
        let utc = ferrite_core::gps::unix_time(41226, 190600).unwrap();
        let mut rows = std::vec::Vec::new();
        let mut freq = 0;
        for i in 0..cat.count {
            let e = cat.entry(i).unwrap();
            if e.freq != freq { freq = e.freq; rows.clear(); }
            if cat.scheduled(e, Some(utc)) == Some(true) && station_mode(cat, e) == super::super::hf::AM
                && !rows.iter().any(|&row| cat.entry(row).unwrap().name == e.name) { rows.push(i); }
            if rows.len() == 3 { break; }
        }
        assert_eq!(rows.len(), 3, "public catalogue fixture needs three simultaneous stations sharing a frequency");
        let automatic = cat.active(freq, Some(utc)).unwrap();
        let mut t = crate::screens::cov::T::ready();
        t.app.sat_clock(Some(utc), false, None);
        t.app.set.hf.freq = freq;
        t.app.set.hf.mode = super::super::hf::AM;
        t.live.mode = ModeLive::Hf { freq, rssi: -80, snr: 12, si4732: true, loading: 255 };
        t.open(super::super::nav::Dest::HfStations); t.wait(100);
        for &i in &rows {
            all(&mut t);
            let Screen::Stations(list) = t.screen() else { panic!() };
            let list = Stations { cur: Cursor { sel: i, top: i }, now_only: false, ..list };
            list.tune(&mut t.app);
            t.draw();
            let expected = cat.entry(i).unwrap();
            assert_eq!(t.app.hf_station_index.playing(cat, freq, super::super::hf::AM, Some(utc)), Some(expected));
            let mut label = Buf::<64>::from(b"RX ".as_slice());
            label.push(text::<48>(cat, 0, expected.name).as_bytes());
            t.shows(core::str::from_utf8(w::fit(label.as_bytes(), &UI_12B, 224)).unwrap());
            let pixels = t.fb.px.clone();
            t.app.redraw_all(); t.draw();
            assert_eq!(t.fb.px, pixels, "switching programmes on the same frequency must repaint the green name");
            t.tap(Key::VfoMem);
            t.tap(Key::VfoMem);
            let name = text::<48>(cat, 0, expected.name);
            t.shows(core::str::from_utf8(w::fit(name.as_bytes(), &UI_12B, 216)).unwrap());
            t.tap(Key::VfoMem);
            let Screen::Stations(list) = t.screen() else { panic!() };
            Stations { cur: Cursor { sel: rows[0], top: rows[0] }, ..list }.put(&mut t.app);
            t.draw();
            assert_eq!(t.app.hf_station_index.tuned, Some(i), "browsing does not rename the playing station");
        }
        t.tap(Key::VfoMem);
        t.tap(Key::VfoMem);
        t.knob(1);
        assert_eq!(t.app.hf_station_index.tuned, None);
        super::super::hf::tune_recent(&mut t.app, freq, super::super::hf::AM);
        t.draw();
        assert_eq!(t.app.hf_station_index.playing(cat, freq, super::super::hf::AM, Some(utc)), Some(automatic),
                   "manual tuning restores automatic identification rather than a stale list choice");
    }

    #[test]
    fn station_row_modulation_is_the_mode_used_to_tune() {
        let cat = Catalogue::open().unwrap();
        let mut t = crate::screens::cov::T::ready();
        t.dev.selftest.ssb_patch = true;
        t.draw();
        t.open(super::super::nav::Dest::HfStations);
        for mode in [super::super::hf::AM, super::super::hf::USB] {
            t.app.set.hf.mode = mode; all(&mut t);
            let i = (0..cat.count).find(|&i| station_mode(cat, cat.entry(i).unwrap()) == mode).unwrap();
            let Screen::Stations(list) = t.screen() else { panic!() };
            let list = Stations { cur: Cursor { sel: i, top: i }, now_only: false, ..list };
            list.put(&mut t.app);
            t.draw();
            t.shows(super::super::hf::mode_name(mode));
            let label = super::super::hf::mode_name(mode).as_bytes();
            assert!(list.read_row(&t.app, &t.s, 0).unwrap().1.as_bytes().windows(label.len()).any(|w| w == label));
            t.knob(1);
            assert_eq!(t.app.set.hf.mode, mode);
        }
        for (before, after) in [(b"in 12 h 54 min".as_slice(), b"in 12h54m".as_slice()), (b"in 200 d 23 h", b"in 200d23h"), (b"Now", b"Now")] {
            let compact = compact_when(before);
            assert_eq!(compact.as_bytes(), after);
            assert!(text4_width(compact.as_bytes(), &UI_12) <= 84, "room to the right of the modulation");
        }
    }

    #[test]
    fn rf_history_uses_only_settled_samples_of_the_tuned_frequency_and_resets_on_retune() {
        use ferrite_core::msg::ModeLive;
        let mut h = History::new();
        let mut live = LiveAll { mode: ModeLive::Hf { freq: 607_000, rssi: -73, snr: 12, si4732: true, loading: 255 }, ..LiveAll::default() };
        h.sample(0, 607_000, 2, &live);
        assert_eq!(h.len, 1);
        h.sample(100, 607_000, 2, &live);
        assert_eq!(h.len, 1, "history is time sampled, not drawn-frame sampled");
        h.sample(200, 607_000, 2, &live);
        assert_eq!(h.len, 2);
        h.sample(400, 609_000, 2, &live);
        assert_eq!(h.len, 0, "old live reports do not leak into the new frequency");
        live.mode = ModeLive::Hf { freq: 609_000, rssi: -85, snr: 8, si4732: true, loading: 50 };
        h.sample(600, 609_000, 2, &live);
        assert_eq!(h.len, 0, "patch loading is not an RF observation");
        live.mode = ModeLive::Hf { freq: 609_000, rssi: -85, snr: 8, si4732: true, loading: 255 };
        h.sample(800, 609_000, 2, &live);
        assert_eq!(h.len, 1);
        assert_eq!(h.samples[55], 10);
        for now in (1000..30_000).step_by(200) { h.sample(now, 609_000, 2, &live); }
        assert_eq!(h.len, 56, "history has a fixed RAM bound");
    }

    #[test]
    fn local_times_include_quarter_hours_and_local_midnight_crossings() {
        let mut e = Catalogue::open().unwrap().entry(0).unwrap();
        let zone = |q| crate::settings::TIME_ZONES.iter().position(|&v| v == q).unwrap() as u8;
        e.start = 20 * 60; e.end = 60;
        assert_eq!(local_span(e, zone(-12)).as_bytes(), b"17:00-22:00 local");
        e.start = 120; e.end = 360;
        assert_eq!(local_span(e, zone(-12)).as_bytes(), b"23:00-03:00 +1d local");
        e.start = 0; e.end = 1440;
        assert_eq!(local_span(e, zone(-12)).as_bytes(), b"24 h");
        assert_eq!(start_text(e, zone(-12)).as_bytes(), b"24 h");
        assert_eq!(local_span(e, zone(23)).as_bytes(), b"24 h");
        e.start = 1200; e.end = 1200;
        assert_eq!(local_span(e, zone(-12)).as_bytes(), b"24 h");
        e.start = 20 * 60; e.end = 21 * 60;
        assert_eq!(local_span(e, zone(23)).as_bytes(), b"01:45-02:45 local");
    }

    #[test]
    fn upcoming_and_now_labels_use_the_programme_calendar() {
        let c = Catalogue::open().unwrap();
        let mut e = c.entry(c.nearest(162_000)).unwrap(); e.start = 20 * 60; e.end = 21 * 60;
        let utc = ferrite_core::gps::unix_time(41226, 135400).unwrap();
        assert_eq!(relative(c, e, Some(utc)).0.as_bytes(), b"in 6 h 6 min");
        assert_eq!(relative(c, e, Some(utc + 6 * 3600 + 6 * 60)), (Buf::from(b"Now".as_slice()), true));
        assert_eq!(relative(c, e, None).0.as_bytes(), b"--");
        assert_eq!(waiting(27 * 60).as_bytes(), b"in 1 d 3 h");
    }

    #[test]
    fn side2_changes_receiver_mode_and_filters_the_resident_list_without_retuning_frequency() {
        let mut t = crate::screens::cov::T::ready();
        t.dev.selftest.ssb_patch = true; t.draw();
        t.app.set.hf.freq = 607_000; t.app.set.hf.mode = super::super::hf::AM;
        t.open(super::super::nav::Dest::HfStations); all(&mut t);
        let cat = t.app.hf_station_index.cat.unwrap();
        for mode in [3, 4, 5, 2] {
            t.tap(Key::Side(2));
            assert!(matches!(t.screen(), Screen::Stations(_)));
            assert_eq!((t.app.set.hf.freq, t.app.set.hf.mode), (607_000, mode));
            t.wait(25_000);
            let rows: std::vec::Vec<_> = (0..cat.count).filter(|&i| t.app.hf_station_index.contains(i)).collect();
            assert_eq!(rows.len(), (0..cat.count).filter(|&i| cat.mode(cat.entry(i).unwrap()) == mode).count());
            assert_eq!(t.app.hf_station_index.count as usize, rows.len());
            let Screen::Stations(list) = t.screen() else { panic!() };
            for row in 0..ROWS { if let Some((_, value, _)) = list.read_row(&t.app, &t.s, row) {
                assert!(value.as_bytes().windows(super::super::hf::mode_name(mode).len()).any(|w| w == super::super::hf::mode_name(mode).as_bytes()));
            } }
            if rows.is_empty() { assert!(list.empty_notice(&t.app).is_some()); }
            else {
                t.tap(Key::Down);
                assert_eq!(t.app.set.hf.mode, mode, "tuning a filtered row keeps its modulation");
                t.app.set.hf.freq = 607_000;
            }
        }
    }

    #[test]
    fn catalogue_filter_combines_mode_and_now_in_bounded_slices_without_stale_entries() {
        let cat = Catalogue::open().unwrap();
        let utc = Some(ferrite_core::gps::unix_time(41226, 190600).unwrap());
        let mut index = Index::new();
        for (now_only, mode, clock) in [(false, 2, None), (false, 3, None), (true, 3, utc), (false, 4, utc), (true, 5, utc)] {
            index.update(cat, clock, now_only, mode);
            assert!(index.at <= 32, "filter changes clear stale bits and start one bounded slice");
            while index.at < cat.count { index.update(cat, clock, now_only, mode); }
            for i in 0..cat.count {
                let e = cat.entry(i).unwrap();
                assert_eq!(index.contains(i), cat.mode(e) == mode && (!now_only || cat.scheduled(e, clock) == Some(true)));
            }
        }
    }

    #[test]
    fn utc_index_is_complete_and_refreshes_without_erasing_unchanged_rows() {
        let cat = Catalogue::open().unwrap();
        let utc = ferrite_core::gps::unix_time(41226, 190600).unwrap();
        let mut index = Index::new();
        for t in [utc, utc + 60] {
            let previous = index.count;
            index.update(cat, Some(t), true, 2);
            assert!(index.at <= 32, "each tick does bounded work");
            if previous != 0 { assert!(index.count > 0, "minute refresh keeps existing results while checking them"); }
            while index.at < cat.count { index.update(cat, Some(t), true, 2); }
            let expected = (0..cat.count).filter(|&i| cat.mode(cat.entry(i).unwrap()) == 2 && cat.scheduled(cat.entry(i).unwrap(), Some(t)) == Some(true)).count();
            assert_eq!(index.count as usize, expected);
            assert_eq!((0..cat.count).filter(|&i| index.contains(i)).count(), expected);
        }
        index.update(cat, None, true, 2);
        assert_eq!(index.count, 0);
        assert!(!(0..cat.count).any(|i| index.contains(i)));
    }
}

crate::screens::shared::mix_fields!(Stations { cur, now_only, hf, memories });
