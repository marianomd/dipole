//! HF broadcast schedules. Browse without retuning; OK explicitly tunes the SI4732 HF screen.
use super::lists::*;
use super::shared::{Mix, R_ROW, R_HELP, R_NOTE, R_TOP, R_SCROLL};
use super::{Cx, Hints, View};
use crate::{App, Screen, chan::ChannelStore, keys::{KeyEvent, Press}};
use ferrite_core::{hf_stations::{Catalogue, Entry}, keys::Key, msg::LiveAll};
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

const LIST_TOP: i32 = 43;
const ROW_H: i32 = 29;
const ROWS: usize = 6;

/// Reuse the overlapping LCD rows and their dirty hashes. Spare list-region hashes hold the old row IDs,
/// so a redraw, wake or readback restores this state together with the rest of App::drawn.
fn shift_rows(app: &mut App, lcd: &mut impl Panel, page: &[u16]) {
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
impl Stations {
    pub(crate) fn selected_freq(self, app: &App) -> Option<ferrite_core::freq::Freq10> { app.hf_station_index.cat.and_then(|c| c.entry(self.cur.sel)).map(|e| e.freq) }
    /// Bounded rows for the link/Console readback, using the same selection and schedule as the LCD.
    pub(crate) fn read_row(self, app: &App, row: usize) -> Option<(Buf<48>, Buf<64>, bool)> {
        let cat = app.hf_station_index.cat?;
        let mut page = [0u16; 6];
        let n = self.cur.rows(cat.count, 6, &|i| self.keep(app, i), |r, i| page[r] = i);
        let i = *page[..n].get(row)?; let e = cat.entry(i)?;
        let name = text::<48>(cat, 0, e.name);
        let mut value = Buf::<64>::from(crate::slot::mhz3(e.freq).as_bytes()); value.push(b" ");
        value.push(text::<12>(cat, 2, e.country).as_bytes()); value.push(b" ");
        value.push(local_span(e, app.set.tz).as_bytes()); value.push(b" ");
        value.push(relative(cat, e, app.sat_now()).0.as_bytes());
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
        if !app.gate((self, utc.map(|u| u / 60), app.set.tz, indexing, self.now_only.then_some(app.hf_station_index.count))) { return; }
        let Some(cat) = app.hf_station_index.cat else {
            lcd.text4(12, 65, b"HF catalogue unavailable", &UI_12, TEXT, BG);
            lcd.text4(12, 88, b"Install the complete update", &UI_12, DIM, BG);
            return;
        };
        let mut head = Buf::<48>::new();
        let count = if self.now_only { app.hf_station_index.count } else { cat.count };
        let _ = uwrite!(head, "{} entries", count);
        let label: &[u8] = if self.now_only { b"Now" } else { b"All" };
        if app.dirty(R_TOP, Mix::new().b(head.as_bytes()).b(label).get()) {
            lcd.fill(0, 20, 240, 21, BG);
            lcd.text4(8, 35, head.as_bytes(), &UI_12B, TEXT, BG);
            w::tag(lcd, 232, 22, label, BLUE, BG);
            lcd.fill(0, 40, 240, 1, LINE);
        }
        let mut page = [0u16; 6];
        let rows = self.cur.rows(cat.count, 6, &|i| self.keep(app, i), |row, i| page[row] = i);
        shift_rows(app, lcd, &page[..rows]);
        for (row, &i) in page[..rows].iter().enumerate() {
            if let Some(e) = cat.entry(i) {
                if !app.dirty(R_ROW + row, Mix::new().h(&i).h(&(i == self.cur.sel)).h(&utc.map(|u| u / 60)).h(&app.set.tz).get()) { continue; }
                let y = LIST_TOP + row as i32 * ROW_H;
                let bg = if i == self.cur.sel { SURFACE } else { BG };
                let name = text::<48>(cat, 0, e.name);
                let f = crate::slot::mhz3(e.freq);
                let start = start_text(e, app.set.tz);
                let country = text::<12>(cat, 2, e.country);
                let (when, now) = relative(cat, e, utc);
                ferrite_ui::canvas::banded(lcd, 0, y, 240, ROW_H, bg, |lcd| {
                    lcd.text4_rows(8, y + 12, w::fit(name.as_bytes(), &UI_12B, 180), &UI_12B, TEXT, bg, y, y + 14);
                    lcd.text4_rows(196, y + 12, start.as_bytes(), &UI_12, DIM, bg, y, y + 14);
                    lcd.text4_rows(8, y + 26, f.as_bytes(), &UI_12, BLUE, bg, y + 14, y + ROW_H);
                    lcd.text4_rows(84, y + 26, w::fit(country.as_bytes(), &UI_12, 30), &UI_12, DIM, bg, y + 14, y + ROW_H);
                    let x = 232 - text4_width(when.as_bytes(), &UI_12);
                    lcd.text4_rows(x, y + 26, when.as_bytes(), &UI_12, if now { GREEN } else { DIM }, bg, y + 14, y + ROW_H);
                });
            }
        }
        for row in rows..6 {
            if app.dirty(R_ROW + row, 1) { lcd.fill(0, LIST_TOP + row as i32 * ROW_H, 240, ROW_H, BG); }
        }
        for row in 0..ROWS { app.drawn.hash[R_ROW + ROWS + row] = if row < rows { page[row] as u32 + 1 } else { 0 }; }
        if app.dirty(R_HELP, Mix::new().h(&self.cur.sel).h(&rows).h(&app.set.tz).h(&utc.map(|u| u / 60)).get()) {
          ferrite_ui::canvas::banded(lcd, 0, 220, 240, 40, BG, |lcd| {
          if let Some(e) = cat.entry(self.cur.sel).filter(|_| self.keep(app, self.cur.sel)) {
            let lang = text::<32>(cat, 1, e.language);
            let details = local_span(e, app.set.tz);
            lcd.text4(8, 235, w::fit(details.as_bytes(), &UI_12, 224), &UI_12, TEXT, BG);
            let mut sub = Buf::<48>::from(language(lang.as_bytes())); sub.push(" \u{b7} ".as_bytes());
            sub.push(relative(cat, e, utc).0.as_bytes());
            lcd.text4(8, 252, w::fit(sub.as_bytes(), &UI_12, 224), &UI_12, DIM, BG);
          }
          });
        }
        let status: &[u8] = if utc.is_none() { b"Set radio date/time for schedules" }
            else if utc.is_some_and(|u| u < cat.begin || u >= cat.end) { b"Catalogue season expired" }
            else if app.hf_station_index.at < cat.count { b"Checking schedules..." }
            else { b"Schedule does not guarantee RX" };
        if app.dirty(R_NOTE, Mix::new().b(status).get()) {
            lcd.fill(0, 262, 240, 18, BG);
            lcd.text4(8, 275, w::fit(status, &UI_12, 224), &UI_12, DIM, BG);
        }
        let mut source = Buf::<32>::from(b"EiBi ".as_slice()); source.push(&cat.season[..3]);
        let mut zone = Buf::<16>::new(); app.set.tz_text(&mut zone);
        if app.dirty(R_SCROLL, Mix::new().b(source.as_bytes()).b(zone.as_bytes()).get()) {
            lcd.fill(0, 282, 240, 17, BG);
            lcd.text4(8, 292, source.as_bytes(), &UI_12, DIM, BG);
            lcd.text4(232 - text4_width(zone.as_bytes(), &UI_12), 292, zone.as_bytes(), &UI_12, DIM, BG);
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
