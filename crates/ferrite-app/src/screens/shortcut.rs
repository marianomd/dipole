//! The shortcut map (MENU 0 9 1 3; manual chapter 7, HOME-8, KEY-11, KEY-21): the ten hold-digit shortcuts
//! with what each would do now. Holding a digit on home runs its shortcut at once ([`super::nav::hold_digit`]);
//! here ▲▼ (or the knob, or a digit) pick one and OK runs it on home. LP-1 adds ▶ to assign any MENU 0 item
//! through a read-only tree picker, and # to restore the selected digit's factory action.

use super::shared::*;
use super::{Cx, Hints, View};
use crate::chan::ChannelStore;
use crate::hints;
use crate::keys::{KeyEvent, Press};
use crate::slot::{chan_label, Item};
use crate::{App, Screen, MENU_TIMEOUT_MS};
use ferrite_core::keys::Key;
use ferrite_ui::assets::*;
use ferrite_ui::gfx::*;
use ferrite_ui::panel::Panel;
use ferrite_ui::text::Buf;
use ferrite_ui::widgets::{self as w, Row};
use ufmt::uwrite;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub sel: u8,
}

/// The ten shortcuts (KEY-11), by digit.
pub(crate) const SHORTCUTS: [&str; 10] = [
    "Home channel",
    "Band scope",
    "TX power",
    "Squelch",
    "Watch on/off",
    "Tones",
    "Step",
    "Shift",
    "Offset",
    "Copy VFO/channel",
];

/// The popup's name for a shortcut that opened a screen (HOME-8): 9 says which way it copies (KEY-23).
pub(crate) fn name(app: &App, d: u8) -> &'static str {
    if let Some(n) = binding_name(app.lp_shortcuts[(d % 10) as usize]) {
        return n;
    }
    match d % 10 {
        9 if app.slot(app.active()).on_channel() => "Copy to VFO",
        9 => "Save as channel",
        d => SHORTCUTS[d as usize],
    }
}

impl View for Shortcut {
    fn own_arrows(self) -> bool {
        true
    }

    fn name(self) -> &'static str {
        "Shortcut map"
    }

    fn title(self, _: &App, b: &mut Buf<10>) {
        b.set(b"Shortcut");
    }

    fn key(self, app: &mut App, e: KeyEvent, store: &impl ChannelStore) {
        match (e.key, e.press) {
            (Key::Exit, Press::Short) => app.back(),
            (Key::Up | Key::Down, Press::Short | Press::Repeat) => self.knob(app, if e.key == Key::Up { -1 } else { 1 }, store),
            (Key::Digit(d), Press::Short) => app.screen = crate::Screen::Shortcut(Shortcut { sel: d }),
            (Key::Left, Press::Short | Press::Repeat) => self.knob(app, -1, store),
            (Key::Right, Press::Short) if !app.chan_only_refuse() => {
                app.open_screen(Screen::ShortcutPick(Pick::new(self.sel)));
            }
            (Key::Hash, Press::Short) if !app.chan_only_refuse() => {
                app.lp_shortcuts[(self.sel % 10) as usize] = 0;
                app.show_popup(b"LP restored", name(app, self.sel).as_bytes());
            }
            // KEY-21: OK runs it from home, as holding the digit there would
            (Key::Menu, Press::Short) => {
                app.go_home();
                super::nav::hold_digit(app, self.sel, store);
            }
            _ => {}
        }
    }

    fn knob(self, app: &mut App, d: i32, _: &impl ChannelStore) {
        let sel = (self.sel as i32 + d).rem_euclid(SHORTCUTS.len() as i32) as u8;
        app.screen = crate::Screen::Shortcut(Shortcut { sel });
    }

    fn render(self, app: &mut App, lcd: &mut impl Panel, _: &Cx<impl ChannelStore>) {
        if app.dirty(R_TOP, 1) {
            w::field(lcd, 8, 224, 22, 40, 36, b"Long press 0-9 on home", const { &w::st(&UI_12B, TEXT, BG, Align::Left) });
            lcd.fill(0, 41, 240, 1, LINE);
        }
        for (d, default_name) in SHORTCUTS.iter().enumerate() {
            let mut v = Buf::<24>::new();
            let custom = binding_name(app.lp_shortcuts[d]);
            if let Some((p, n)) = binding_path(app.lp_shortcuts[d]) {
                binding_value(app, &p[..n], &mut v);
            }
            match if custom.is_some() { 10 } else { d } {
                0 => match app.set.home_ch {
                    Some(n) => {
                        let mut l = Buf::<32>::new();
                        chan_label(n, &mut l);
                        v.set(l.as_bytes());
                    }
                    None => v.set(b"none set"),
                },
                2..=6 => {
                    let mut text = Buf::<16>::new();
                    app.item_text([Item::Power, Item::Squelch, Item::Watch, Item::Tones, Item::Step][d - 2], true, &mut text);
                    v.set(text.as_bytes());
                }
                7 if app.slot(app.active()).cfg().split => v.set(b"Split"),
                7 => v.set(match app.slot(app.active()).cfg().offset.signum() {
                    1 => b"+",
                    -1 => b"-",
                    _ => b"Simplex",
                }),
                8 => {
                    let mut text = Buf::<16>::new();
                    app.item_text(Item::Offset, true, &mut text);
                    v.set(text.as_bytes());
                }
                // KEY-23; decision 372: the direction in the value, the name short ("Copy VFO/channel" + "to
                // channel" no longer fit at 14 px)
                9 => v.set(if app.slot(app.active()).on_channel() { b"channel to VFO" } else { b"VFO to channel" }),
                _ => {}
            }
            let grey = custom.is_none() && d == 6 && app.greyed(Item::Step).is_some(); // VFO-8: step is VFO only
            let name = custom.unwrap_or(if d == 9 { "Copy" } else { default_name });
            let r = Row { num: Some(d as u8), name: name.as_bytes(), value: v.as_bytes(), dot: custom.is_some(), selected: d == self.sel as usize, grey };
            app.menu_row(lcd, d, 44 + 22 * d as i32, 22, &r); // ten rows: 22 px, the menus' text
        }
        let mut path = Buf::<32>::new();
        let _ = uwrite!(path, "LP {}: ", self.sel % 10);
        match binding_path(app.lp_shortcuts[(self.sel % 10) as usize]) {
            Some((p, len)) => path_text(&p[..len], &mut path),
            None => path.push(b"factory action"),
        }
        app.help_box(lcd, 266, 34, b"OK run   > assign   # reset", path.as_bytes());
    }

    fn hints(self, _: &App) -> Hints {
        hints!("OK" "Run", ">" "Assign", "BACK" "Back")
    }
}

/// LP-1: the path after MENU 0, its length in the top nibble. Zero is the factory action. Validate against
/// the actual menu tables before using it: a corrupt record or an item absent from this build falls back.
pub(crate) fn binding_path(code: u16) -> Option<([u8; 3], usize)> {
    let len = (code >> 12) as usize;
    let p = [(code >> 8 & 15) as u8, (code >> 4 & 15) as u8, (code & 15) as u8];
    if !(1..=3).contains(&len) || p[len..].iter().any(|&d| d != 0) {
        return None;
    }
    let valid = match &p[..len] {
        [g] => *g <= 9, // 0 is MENU 0 0, Status
        [0, q] => *q <= 9, // MENU's quick settings; 0 here is the whole quick page
        p => p.iter().all(|d| (1..=9).contains(d)) && super::groups::entry_of(p).is_some(),
    };
    valid.then_some((p, len))
}

pub(crate) fn binding_code(path: &[u8]) -> u16 {
    let mut code = (path.len() as u16) << 12;
    for (i, &d) in path.iter().take(3).enumerate() {
        code |= (d as u16) << (8 - 4 * i);
    }
    code
}

pub(crate) fn binding_name(code: u16) -> Option<&'static str> {
    let (p, len) = binding_path(code)?;
    Some(target_name(&p[..len]))
}

fn target_name(path: &[u8]) -> &'static str {
    match path {
        [0] => "Status",
        [0, 0] => "Quick settings",
        [0, q] => crate::slot::QUICK[*q as usize - 1].name(),
        [g] => super::advanced::GROUPS[*g as usize - 1].0,
        p => super::groups::entry_of(p).map_or("Unavailable", |e| e.name()),
    }
}

fn path_text(path: &[u8], b: &mut Buf<32>) {
    if let [0, q] = *path {
        b.push(b"MENU");
        if q != 0 {
            let _ = uwrite!(b, " {}", q);
        }
        return;
    }
    b.push(b"MENU 0");
    let (canonical,n)=crate::sql_config::menu_path(path);
    for &d in &canonical[..n] {
        let _ = uwrite!(b, " {}", d);
    }
}

fn binding_value(app: &App, p: &[u8], value: &mut Buf<24>) {
    if let [0, q @ 1..=9] = *p {
        let item = crate::slot::QUICK[q as usize - 1];
        if item.is_choice() {
            let mut text = Buf::<16>::new();
            app.item_text(item, true, &mut text);
            value.set(text.as_bytes());
        }
    } else if super::groups::choice(app, p).is_some() {
        super::groups::wired(app, &ferrite_core::msg::Device::default(), p, value);
    }
}

/// LP-2: option lists advance directly through the menu's checks; numeric/text settings open their editor.
/// Tools, submenus and confirmations retain their normal routing.
pub(crate) fn open_binding(app: &mut App, p: &[u8], store: &impl ChannelStore) {
    if app.chan_only_refuse() {
        return;
    }
    if super::groups::cycle_choice(app, p, target_name(p)) {
        return;
    }
    if let [0, q] = *p {
        if q == 0 {
            if !app.aprs_refuse(app.active) {
                app.open(super::nav::Dest::Quick);
            }
        } else {
            let item = crate::slot::QUICK[q as usize - 1];
            if let Some(why) = app.greyed(item) {
                app.show_toast(item.name().as_bytes(), why.as_bytes(), false);
            } else {
                match item {
                    item if item.is_choice() => super::nav::cycle(app, item),
                    Item::Channel if !app.menu_hf() && app.aprs_refuse(app.active) => {}
                    Item::Channel => app.open(if app.menu_channel().is_some() { super::nav::Dest::ChannelEdit } else { super::nav::Dest::SaveChannel }),
                    _ => app.open(super::nav::Dest::value(item)),
                }
            }
        }
        return;
    }
    if let [g] = *p {
        return app.open(if g == 0 { super::nav::Dest::Status } else { super::nav::Dest::Group(g) });
    }
    let before = (menu_screen_key(app.screen), app.toast.map(|t| t.until));
    super::groups::open_path(app, p, target_name(p), false, store);
    if p == [1, 6, 7] { return; }
    if (menu_screen_key(app.screen), app.toast.map(|t| t.until)) == before {
        let (g, sub, row) = if p.len() == 2 { (p[0], 0, p[1] - 1) } else { (p[0], p[1], p[2] - 1) };
        app.open(if sub == 0 { super::nav::Dest::Group(g) } else { super::nav::Dest::Sub(g, sub) });
        if matches!(app.screen, Screen::Group(_)) {
            app.screen = Screen::Group(super::groups::Group { g, sub, row });
        }
    }
}

/// A read-only menu tree. OK/▶ descends into a group/list or assigns a leaf; * assigns even a group/list.
/// Selecting a target never enters the real tool or changes its setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pick {
    pub digit: u8,
    path: [u8; 2],
    /// 0 MENU 0 root, 1 group, 2 submenu, 3 quick settings.
    depth: u8,
    row: u8,
    parent: Option<([u8;2],u8)>,
}

impl Pick {
    pub fn new(digit: u8) -> Self {
        Self { digit: digit % 10, path: [0; 2], depth: 0, row: 0, parent: None }
    }

    fn len(self) -> usize {
        match self.depth {
            0 => 11, // Status, the nine full-menu groups, and Quick settings
            1 => super::groups::items(self.path[0], 0).len(),
            3 => 9,
            _ => super::groups::items(self.path[0], self.path[1]).len(),
        }
    }

    fn target(self, row: u8) -> ([u8; 3], usize) {
        if self.depth == 3 {
            return ([0, row + 1, 0], 2);
        }
        if self.depth == 0 && row == 10 {
            return ([0; 3], 2);
        }
        let mut p = [self.path[0], self.path[1], 0];
        p[self.depth as usize] = if self.depth == 0 { row } else { row + 1 };
        (p, self.depth as usize + 1)
    }

    fn branch(self) -> bool {
        let (p, len) = self.target(self.row);
        self.depth == 0 && self.row != 0 || matches!(super::nav::menu0(&p[..len]), Some(super::nav::Dest::Sub(..)))
    }

    fn enter(self, app: &mut App) {
        if self.branch() {
            let (p,n) = self.target(self.row);
            if let Some(super::nav::Dest::Sub(g,sub))=super::nav::menu0(&p[..n]) {
                let parent=(self.depth==2).then_some((self.path,self.row));
                app.screen=Screen::ShortcutPick(Self { path:[g,sub], depth:2, row:0, parent, ..self });
            } else {
                let depth = if self.depth == 0 && self.row == 10 { 3 } else { self.depth + 1 };
                app.screen = Screen::ShortcutPick(Self { path: [p[0], p[1]], depth, row: 0, ..self });
            }
        } else {
            self.assign(app);
        }
    }

    fn assign(self, app: &mut App) {
        if app.chan_only_refuse() {
            return;
        }
        let (p, len) = self.target(self.row);
        let code = binding_code(&p[..len]);
        if binding_path(code).is_none() {
            return;
        }
        app.lp_shortcuts[self.digit as usize] = code;
        app.back();
        app.show_popup(b"LP assigned", target_name(&p[..len]).as_bytes());
    }
}

impl View for Pick {
    fn name(self) -> &'static str {
        "Assign shortcut"
    }

    fn title(self, _: &App, b: &mut Buf<10>) {
        let _ = uwrite!(b, "Set LP{}", self.digit);
    }

    fn timeout(self) -> Option<u32> {
        Some(MENU_TIMEOUT_MS)
    }

    fn own_arrows(self) -> bool {
        true
    }

    fn key(self, app: &mut App, e: KeyEvent, store: &impl ChannelStore) {
        match (e.key, e.press) {
            (Key::Up | Key::Down, Press::Short | Press::Repeat) => self.knob(app, if e.key == Key::Up { -1 } else { 1 }, store),
            (Key::Menu | Key::Right, Press::Short) => self.enter(app),
            (Key::Star, Press::Short) => self.assign(app),
            (Key::Exit | Key::Left, Press::Short) => {
                if let Some((path,row))=self.parent {
                    app.screen=Screen::ShortcutPick(Self { path,row,depth:2,parent:None,..self });
                } else if self.depth == 0 {
                    app.back();
                } else if self.depth == 3 {
                    app.screen = Screen::ShortcutPick(Self { depth: 0, path: [0; 2], row: 10, ..self });
                } else {
                    let depth = self.depth - 1;
                    let row = self.path[depth as usize] - (depth != 0) as u8;
                    let mut path = self.path;
                    path[depth as usize] = 0;
                    app.screen = Screen::ShortcutPick(Self { depth, row, path, ..self });
                }
            }
            (Key::Digit(d), Press::Short) => {
                let row = if self.depth == 0 { Some(d) } else { d.checked_sub(1) };
                if let Some(row) = row.filter(|&r| (r as usize) < self.len()) {
                    Self { row, ..self }.enter(app);
                }
            }
            _ => {}
        }
    }

    fn knob(self, app: &mut App, d: i32, _: &impl ChannelStore) {
        let row = (self.row as i32 + d).rem_euclid(self.len() as i32) as u8;
        app.screen = Screen::ShortcutPick(Self { row, ..self });
    }

    fn render(self, app: &mut App, lcd: &mut impl Panel, _: &Cx<impl ChannelStore>) {
        app.new_page(lcd, Mix::new().h(&self.path).h(&self.depth).h(&self.digit).get());
        let mut parent = Buf::<32>::new();
        if self.depth == 3 {
            parent.push(b"MENU: quick settings");
        } else {
            path_text(&self.path[..self.depth as usize], &mut parent);
        }
        if app.dirty(R_TOP, Mix::new().h(&parent.as_bytes()).get()) {
            w::field(lcd, 8, 224, 22, 40, 36, parent.as_bytes(), const { &w::st(&UI_12B, TEXT, BG, Align::Left) });
        }
        let height = if self.depth == 0 { 20 } else { 22 };
        for i in 0..self.len() {
            let (p, len) = self.target(i as u8);
            let num = if self.depth == 0 && i == 10 { None } else { Some(if self.depth == 0 { i as u8 } else { i as u8 + 1 }) };
            let r = Row { num, name: target_name(&p[..len]).as_bytes(), value: b"", selected: i == self.row as usize, dot: false, grey: false };
            app.menu_row(lcd, i, 44 + height * i as i32, height, &r);
        }
        let (p, len) = self.target(self.row);
        let mut path = Buf::<32>::new();
        let _ = uwrite!(path, "LP {}: ", self.digit);
        path_text(&p[..len], &mut path);
        app.help_box(lcd, 266, 34, b"* assigns this item", path.as_bytes());
    }

    fn hints(self, _: &App) -> Hints {
        if self.branch() { crate::hints!("OK" "Open", "*" "Assign", "BACK" "Back") }
        else { crate::hints!("OK" "Assign", "*" "Assign", "BACK" "Back") }
    }
}

#[cfg(test)]
mod tests;
