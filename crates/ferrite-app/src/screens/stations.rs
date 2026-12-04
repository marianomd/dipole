//! HF broadcast schedules. Browse without retuning; OK explicitly tunes the SI4732 HF screen.
use super::lists::*;
use super::shared::{Mix, R_ROW, R_HELP, R_NOTE, R_TOP, R_SCROLL};
use super::{Cx, Hints, View};
use crate::{App, Screen, chan::ChannelStore, keys::{KeyEvent, Press}};
use ferrite_core::{hf_stations::Catalogue, keys::Key, msg::LiveAll};
use ferrite_ui::{assets::*, gfx::*, panel::Panel, text::{Buf, Zero}, widgets as w};
use ufmt::uwrite;

/// A bounded background filter: 1 KiB for up to 8192 programme rows, not a copy of the catalogue.
pub(crate) struct Index { bits: [u8; 1024], at: u16, count: u16, minute: u32, cat: Option<Catalogue> }
impl Index {
    pub const fn new() -> Self { Self { bits: [0; 1024], at: 0, count: 0, minute: u32::MAX, cat: None } }
    fn contains(&self, i: u16) -> bool { i < 8192 && self.bits[i as usize / 8] & (1 << (i % 8)) != 0 }
    fn update(&mut self, c: Catalogue, utc: Option<u32>) {
        let minute = utc.map_or(u32::MAX - 1, |u| u / 60);
        if self.minute != minute { self.at = 0; self.minute = minute; }
        if utc.is_none() { self.bits.fill(0); self.count = 0; self.at = c.count; return; }
        // A small amount of work each UI tick keeps input, audio and drawing responsive.
        for i in self.at..self.at.saturating_add(32).min(c.count) {
            let was = self.contains(i);
            let keep = c.entry(i).is_some_and(|e| c.scheduled(e, utc) == Some(true));
            if was != keep {
                self.bits[i as usize / 8] ^= 1 << (i % 8);
                if keep { self.count += 1; } else { self.count -= 1; }
            }
            self.at = i + 1;
        }
    }
}

impl App {
    /// Request short, yielding UI slices only while the visible catalogue is checking UTC schedules.
    pub fn hf_stations_busy(&self) -> bool {
        matches!(self.screen, Screen::Stations(_)) && self.hf_station_index.cat.is_some_and(|c| self.hf_station_index.at < c.count)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Stations { cur: Cursor, now_only: bool }
pub fn open(app: &mut App) -> Screen {
    let cat = Catalogue::open();
    app.hf_station_index.cat = cat;
    let sel = cat.map_or(0, |c| c.nearest(app.set.hf.freq));
    Screen::Stations(Stations { cur: Cursor { sel, top: sel }, now_only: false })
}

fn text<const N: usize>(cat: Catalogue, table: usize, id: u16) -> Buf<N> {
    let mut bytes = [0; N]; let n = cat.text(table, id, &mut bytes); Buf::from(&bytes[..n])
}
fn time<const N: usize>(v: u16, b: &mut Buf<N>) { let _ = uwrite!(b, "{}:{}", Zero((v / 60) as u32, 2), Zero((v % 60) as u32, 2)); }
fn language(code: &[u8]) -> &[u8] {
    match code { b"E" => b"English", b"S" => b"Spanish", b"P" => b"Portuguese", b"F" => b"French", b"G" => b"German",
        b"C" => b"Chinese", b"R" => b"Russian", b"A" => b"Arabic", b"J" => b"Japanese", b"K" => b"Korean", _ => code }
}
impl Stations {
    pub(crate) fn selected_freq(self, app: &App) -> Option<ferrite_core::freq::Freq10> { app.hf_station_index.cat.and_then(|c| c.entry(self.cur.sel)).map(|e| e.freq) }
    /// Bounded rows for the link/Console readback, using the same selection and schedule as the LCD.
    pub(crate) fn read_row(self, app: &App, row: usize) -> Option<(Buf<48>, Buf<48>, bool)> {
        let cat = app.hf_station_index.cat?;
        let mut page = [0u16; 6];
        let n = self.cur.rows(cat.count, 6, &|i| self.keep(app, i), |r, i| page[r] = i);
        let i = *page[..n].get(row)?; let e = cat.entry(i)?;
        let name = text::<48>(cat, 0, e.name);
        let mut value = Buf::<48>::from(crate::slot::mhz3(e.freq).as_bytes()); value.push(b" ");
        value.push(text::<12>(cat, 2, e.country).as_bytes()); value.push(b" ");
        time(e.start, &mut value); value.push(b"-"); time(e.end, &mut value);
        if cat.scheduled(e, app.sat_now()) == Some(true) { value.push(b" Scheduled"); }
        Some((name, value, i == self.cur.sel))
    }
    fn keep(self, app: &App, i: u16) -> bool { !self.now_only || app.hf_station_index.contains(i) }
    fn moved(self, app: &mut App, d: i32) {
        let Some(c) = app.hf_station_index.cat else { return; };
        let cur = self.cur.step(d, c.count, 6, &|i| self.keep(app, i));
        app.screen = Screen::Stations(Self { cur, ..self });
    }
    fn tune(self, app: &mut App) {
        let Some(freq) = self.selected_freq(app).filter(|_| self.keep(app, self.cur.sel)) else { return; };
        let rule = app.hf_station_index.cat.and_then(|c| c.entry(self.cur.sel).map(|e| text::<8>(c, 3, e.rule)));
        let mode = match rule.as_ref().map(|r| r.as_bytes()) { Some(b"USB") => 3, Some(b"LSB") => 4, _ => super::hf::AM };
        app.back();
        if !super::hf::in_hf(app) { app.open(super::nav::Dest::HfMode); }
        if let Screen::Hf(mut h) = app.screen { h.menu = false; h.n = 0; app.screen = Screen::Hf(h); }
        super::hf::tune_recent(app, freq, mode);
    }
}
impl View for Stations {
    fn own_arrows(self) -> bool { true }
    fn name(self) -> &'static str { "HF stations" }
    fn title(self, _: &App, b: &mut Buf<10>) { b.set(b"HF DB"); }
    fn key(self, app: &mut App, e: KeyEvent, _: &impl ChannelStore) {
        match (e.key, e.press) {
            (Key::Up, Press::Short | Press::Repeat) => self.moved(app, -1),
            (Key::Down, Press::Short | Press::Repeat) => self.moved(app, 1),
            (Key::Left, Press::Short | Press::Repeat) => self.moved(app, -6),
            (Key::Right, Press::Short | Press::Repeat) => self.moved(app, 6),
            (Key::Menu, Press::Short) => self.tune(app),
            (Key::Exit, Press::Short) => app.back(),
            (Key::Star, Press::Short) => {
                let now_only = !self.now_only;
                let cur = app.hf_station_index.cat.map_or(Cursor::default(), |c| Cursor::first(c.count, &|i| !now_only || app.hf_station_index.contains(i)));
                app.screen = Screen::Stations(Self { now_only, cur });
            }
            _ => {}
        }
    }
    fn knob(self, app: &mut App, d: i32, _: &impl ChannelStore) { self.moved(app, d); }
    fn ptt(self, _: &mut App, _: bool) {} // The schedule browser is a receive tool.
    fn tick(self, app: &mut App, _: &LiveAll) {
        if let Some(c) = app.hf_station_index.cat {
            let utc = app.sat_now();
            app.hf_station_index.update(c, utc);
            if self.now_only && !self.keep(app, self.cur.sel) {
                let cur = Cursor::first(c.count, &|i| self.keep(app, i));
                app.screen = Screen::Stations(Self { cur, ..self });
            }
        }
    }
    fn render(self, app: &mut App, lcd: &mut impl Panel, _: &Cx<impl ChannelStore>) {
        let utc = app.sat_now();
        app.page(lcd, ());
        let indexing = app.hf_station_index.cat.is_some_and(|c| app.hf_station_index.at < c.count);
        if !app.gate((self, utc.map(|u| u / 60), indexing, self.now_only.then_some(app.hf_station_index.count))) { return; }
        let Some(cat) = app.hf_station_index.cat else {
            lcd.text4(12, 65, b"HF catalogue unavailable", &UI_12, TEXT, BG);
            lcd.text4(12, 88, b"Install the complete update", &UI_12, DIM, BG);
            return;
        };
        let mut head = Buf::<48>::new();
        let count = if self.now_only { app.hf_station_index.count } else { cat.count };
        let _ = uwrite!(head, "{} entries", count);
        let label: &[u8] = if self.now_only { b"Now (UTC)" } else { b"All" };
        if app.dirty(R_TOP, Mix::new().b(head.as_bytes()).b(label).get()) {
            lcd.fill(0, 20, 240, 21, BG);
            lcd.text4(8, 35, head.as_bytes(), &UI_12B, TEXT, BG);
            w::tag(lcd, 232, 22, label, BLUE, BG);
            lcd.fill(0, 40, 240, 1, LINE);
        }
        let mut page = [0u16; 6];
        let rows = self.cur.rows(cat.count, 6, &|i| self.keep(app, i), |row, i| page[row] = i);
        for (row, &i) in page[..rows].iter().enumerate() {
            if let Some(e) = cat.entry(i) {
                if !app.dirty(R_ROW + row, Mix::new().h(&i).h(&(i == self.cur.sel)).h(&utc.map(|u| u / 60)).get()) { continue; }
                let y = 43 + row as i32 * 29;
                let bg = if i == self.cur.sel { SURFACE } else { BG };
                lcd.fill(0, y, 240, 28, bg);
                let name = text::<48>(cat, 0, e.name);
                let f = crate::slot::mhz3(e.freq);
                lcd.text4(8, y + 12, w::fit(name.as_bytes(), &UI_12B, 180), &UI_12B, TEXT, bg);
                let mut start = Buf::<8>::new(); time(e.start, &mut start);
                lcd.text4(196, y + 12, start.as_bytes(), &UI_12, DIM, bg);
                lcd.text4(8, y + 25, f.as_bytes(), &UI_12, BLUE, bg);
                let country = text::<12>(cat, 2, e.country);
                lcd.text4(104, y + 25, w::fit(country.as_bytes(), &UI_12, 48), &UI_12, DIM, bg);
                if cat.scheduled(e, utc) == Some(true) { lcd.text4(164, y + 25, b"Scheduled", &UI_12, GREEN, bg); }
            }
        }
        for row in rows..6 {
            if app.dirty(R_ROW + row, 1) { lcd.fill(0, 43 + row as i32 * 29, 240, 28, BG); }
        }
        if app.dirty(R_HELP, Mix::new().h(&self.cur.sel).h(&rows).get()) {
            lcd.fill(0, 220, 240, 40, BG);
          if let Some(e) = cat.entry(self.cur.sel).filter(|_| self.keep(app, self.cur.sel)) {
            let lang = text::<32>(cat, 1, e.language);
            let mut details = Buf::<48>::new();
            time(e.start, &mut details); details.push(b"-"); time(e.end, &mut details); details.push(b" UTC");
            lcd.text4(8, 235, w::fit(details.as_bytes(), &UI_12, 224), &UI_12, TEXT, BG);
            let rule = text::<24>(cat, 3, e.rule);
            let mut sub = Buf::<48>::from(language(lang.as_bytes())); sub.push(b"  ");
            sub.push(if rule.is_empty() { b"Daily".as_slice() } else { rule.as_bytes() });
            lcd.text4(8, 252, w::fit(sub.as_bytes(), &UI_12, 224), &UI_12, DIM, BG);
          }
        }
        let status: &[u8] = if utc.is_none() { b"Set UTC date/time for schedules" }
            else if utc.is_some_and(|u| u < cat.begin || u >= cat.end) { b"Catalogue season expired" }
            else if app.hf_station_index.at < cat.count { b"Checking UTC schedules..." }
            else { b"Schedule does not guarantee RX" };
        if app.dirty(R_NOTE, Mix::new().b(status).get()) {
            lcd.fill(0, 262, 240, 18, BG);
            lcd.text4(8, 275, w::fit(status, &UI_12, 224), &UI_12, DIM, BG);
        }
        let mut source = Buf::<32>::from(b"EiBi ".as_slice()); source.push(&cat.season[..3]);
        if app.dirty(R_SCROLL, Mix::new().b(source.as_bytes()).get()) {
            lcd.fill(0, 282, 240, 17, BG);
            lcd.text4(8, 292, source.as_bytes(), &UI_12, DIM, BG);
        }
    }
    fn hints(self, _: &App) -> Hints {
        Hints::new(&[("OK", "Tune"), ("*", if self.now_only { "All" } else { "Now" }), ("BACK", "Back")])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_index_is_complete_and_refreshes_without_erasing_unchanged_rows() {
        let cat = Catalogue::open().unwrap();
        let utc = ferrite_core::gps::unix_time(41226, 190600).unwrap();
        let mut index = Index::new();
        for t in [utc, utc + 60] {
            let previous = index.count;
            index.update(cat, Some(t));
            assert!(index.at <= 32, "each tick does bounded work");
            if previous != 0 { assert!(index.count > 0, "minute refresh keeps existing results while checking them"); }
            while index.at < cat.count { index.update(cat, Some(t)); }
            let expected = (0..cat.count).filter(|&i| cat.scheduled(cat.entry(i).unwrap(), Some(t)) == Some(true)).count();
            assert_eq!(index.count as usize, expected);
            assert_eq!((0..cat.count).filter(|&i| index.contains(i)).count(), expected);
        }
        index.update(cat, None);
        assert_eq!(index.count, 0);
        assert!(!(0..cat.count).any(|i| index.contains(i)));
    }
}
