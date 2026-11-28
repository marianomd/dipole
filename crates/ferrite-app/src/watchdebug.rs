//! Bounded, volatile diagnostics for Watch controls and RF progress. No names, frequencies or flash writes.

use crate::{App, Screen};
use crate::keys::Press;
use crate::slot::Item;
use crate::term::cmd::Line;
use ferrite_core::keys::{Key, MAP};
use ferrite_core::msg::{LiveAll, RadioCmd};
use ufmt::uwrite;

const CAPACITY: usize = 64;
const HEALTH_MS: u32 = 5000;

#[derive(Clone, Copy)]
pub(crate) enum Reason { Api, Setting, Undo, HomeBack, HitsStop, ScanBack, Console, ValueBack, Shortcut }

impl Reason {
    fn text(self) -> &'static str {
        match self {
            Self::Api => "api", Self::Setting => "setting", Self::Undo => "undo",
            Self::HomeBack => "home-hold-back", Self::HitsStop => "hits-side2",
            Self::ScanBack => "scan-back", Self::Console => "console",
            Self::ValueBack => "editor-back-undo", Self::Shortcut => "shortcut",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind { Down, Up, Dispatch, Knob, Watch, State, Screen, Command, Health }

#[derive(Clone, Copy)]
struct Event {
    seq: u32,
    at: u32,
    a: u16,
    b: u16,
    kind: Kind,
    watch: u8,
    slot: u8,
    screen: u8,
}

const EMPTY: Event = Event { seq: 0, at: 0, a: 0, b: 0, kind: Kind::State, watch: 0, slot: 0, screen: 0 };

#[derive(Clone, Copy)]
struct Snapshot { flags: u16, detail: u16, screen: u8, watch: u8, slot: u8 }

pub(crate) struct Trace {
    events: [Event; CAPACITY],
    seq: u32,
    next: u8,
    len: u8,
    last_off: Option<Event>,
    seen: Option<Snapshot>,
    health_at: u32,
    checks: u16,
    pub blocked: u8,
}

impl Trace {
    pub const fn new() -> Self {
        Self { events: [EMPTY; CAPACITY], seq: 0, next: 0, len: 0, last_off: None,
            seen: None, health_at: 0, checks: 0, blocked: 0 }
    }

    pub fn range(&self) -> (u32, u16) {
        (self.seq.wrapping_sub(self.len as u32).wrapping_add(1), self.len as u16)
    }

    fn push(&mut self, mut e: Event) {
        self.seq = self.seq.wrapping_add(1);
        e.seq = self.seq;
        if e.kind == Kind::Watch && e.watch == 0 { self.last_off = Some(e); }
        self.events[self.next as usize] = e;
        self.next = (self.next + 1) % CAPACITY as u8;
        self.len = (self.len + 1).min(CAPACITY as u8);
    }

    fn get(&self, seq: u32) -> Option<Event> {
        let offset = seq.wrapping_sub(self.range().0);
        (offset < self.len as u32).then(|| {
            self.events[(self.next as usize + CAPACITY - self.len as usize + offset as usize) % CAPACITY]
        })
    }
}

fn context(app: &App) -> u8 {
    match app.screen {
        Screen::Home => 0,
        Screen::Value(v) if v.item == Item::Watch => 1,
        Screen::Value(v) if v.item == Item::Squelch => 2,
        Screen::Value(_) => 3,
        Screen::Scan(_) if crate::zonewatch::viewing_hits(app) => 4,
        Screen::Scan(s) if s.list => 5,
        Screen::Scan(_) => 6,
        Screen::Group(_) => 7,
        Screen::Advanced(_) => 8,
        Screen::Squelch(_) => 9,
        Screen::Status(_) => 10,
        Screen::Hf(_) => 11,
        Screen::Scope(_) => 12,
        _ => 13,
    }
}

fn screen_name(n: u8) -> &'static str {
    ["Home", "WatchEditor", "SqlEditor", "Value", "WatchHits", "ScanHits", "Scan",
        "Menu", "Advanced", "Squelch", "Status", "HF", "Scope", "Other"][n.min(13) as usize]
}

pub(crate) fn record(app: &mut App, kind: Kind, a: u16, b: u16) {
    let e = Event { at: app.now, watch: app.watch, slot: app.active, screen: context(app), kind, a, b, ..EMPTY };
    app.watch_debug.push(e);
}

pub(crate) fn input(app: &mut App, kind: Kind, key: Key, press: Option<Press>) {
    let code = MAP.iter().position(|&k| k == Some(key)).unwrap_or(255) as u16;
    let how = match press { None => 0, Some(Press::Short) => 0, Some(Press::Long) => 1,
        Some(Press::Repeat) => 2, Some(Press::LongUp) => 3 };
    record(app, kind, code, how | (u16::from(app.remote_in) << 8));
}

pub(crate) fn command(app: &mut App, cmd: &RadioCmd) {
    let (a, b) = match *cmd {
        RadioCmd::TuneSlot { slot, .. } => (0, slot as u16),
        RadioCmd::Scan { slot, on } => (1, slot as u16 | (u16::from(on) << 8)),
        RadioCmd::ScanChans { slot, .. } => (2, slot as u16),
        RadioCmd::ScanAmDwell(ms) => (3, ms as u16),
        RadioCmd::ScanResume { slot, code } => (4, slot as u16 | ((code as u16) << 8)),
        RadioCmd::Watch(mask) => (5, mask as u16),
        RadioCmd::ScanSkip { slot } => (6, slot as u16),
        _ => return,
    };
    record(app, Kind::Command, a, b);
}

pub(crate) fn block(why: Option<&[u8]>) -> u8 {
    match why {
        None => 0, Some(b"Zone paused: data") => 1, Some(b"Zone paused: low power") => 2,
        Some(b"Zone paused: RF tool") => 3, Some(b"Zone paused: VFO") => 4,
        Some(b"Zone paused: squelch") => 5, Some(b"Zone paused") => 6,
        Some(b"Zone paused: slot") => 7, Some(b"Zone: no members") => 8,
        Some(b"Zone paused: RX path") => 9, Some(b"Zone paused: scan") => 10, Some(_) => 11,
    }
}

fn block_name(n: u8) -> &'static str {
    ["none", "data", "low-power", "rf-tool", "vfo", "squelch", "paused", "slot",
        "no-members", "rx-path", "manual-scan", "other"][n.min(11) as usize]
}

pub(crate) fn observe(app: &mut App, live: &LiveAll) {
    let masks = live.slots.iter().enumerate().fold(0u16, |m, (i, s)| m
        | (u16::from(s.scanning) << i) | (u16::from(s.held) << (i + 3)) | (u16::from(s.squelch_open) << (i + 6)));
    let now = Snapshot { flags: masks | ((app.zone_watch.debug_phase() as u16) << 9),
        detail: app.watch_debug.blocked as u16 | ((app.manual_scans() as u16) << 4)
            | ((app.off as u16) << 7) | ((app.monitor as u16) << 10) | (u16::from(app.radio.feed.is_some()) << 13),
        screen: context(app), watch: app.watch, slot: app.active };
    let old = app.watch_debug.seen;
    if old.is_none_or(|s| s.screen != now.screen) { record(app, Kind::Screen, now.screen as u16, 0); }
    if old.is_none_or(|s| s.flags != now.flags || s.detail != now.detail || s.watch != now.watch || s.slot != now.slot) {
        record(app, Kind::State, now.flags, now.detail);
    }
    app.watch_debug.seen = Some(now);
    if old.is_none_or(|s| s.slot != now.slot) {
        app.watch_debug.checks = live.scan_checks[app.active as usize];
        app.watch_debug.health_at = app.now;
    }
    if app.now.wrapping_sub(app.watch_debug.health_at) >= HEALTH_MS {
        let checks = live.scan_checks[app.active as usize];
        let delta = checks.wrapping_sub(app.watch_debug.checks);
        let queue = app.out.q.len() as u16 | ((app.out.sync as u16) << 6) | ((app.radio.refresh as u16) << 9);
        record(app, Kind::Health, delta, queue);
        app.watch_debug.health_at = app.now;
        app.watch_debug.checks = checks;
    }
}

fn reason(n: u16) -> &'static str {
    match n { 0 => Reason::Api, 1 => Reason::Setting, 2 => Reason::Undo, 3 => Reason::HomeBack,
        4 => Reason::HitsStop, 5 => Reason::ScanBack, 6 => Reason::Console, 7 => Reason::ValueBack,
        _ => Reason::Shortcut }.text()
}

fn event(l: &mut Line, e: Event) {
    let _ = uwrite!(l, "seq={} t={} mode={} slot={} screen={} ", e.seq, e.at, e.watch, e.slot, screen_name(e.screen));
    match e.kind {
        Kind::Down | Kind::Up | Kind::Dispatch => {
            let name = match e.kind { Kind::Down => "key-down", Kind::Up => "key-up", _ => "dispatch" };
            let _ = uwrite!(l, "{} code={} press={} remote={}", name, e.a, e.b & 255, e.b >> 8);
        }
        Kind::Knob => { let _ = uwrite!(l, "knob delta={} remote={}", e.a as i16, e.b); }
        Kind::Watch => { let _ = uwrite!(l, "watch from={} to={} cause={} remote={}", e.a, e.watch, reason(e.b & 255), e.b >> 8); }
        Kind::Screen => { let _ = uwrite!(l, "screen-change to={}", screen_name(e.a as u8)); }
        Kind::Command => {
            let name = ["TuneSlot", "Scan", "ScanChans", "ScanAmDwell", "ScanResume", "Watch", "ScanSkip"][e.a.min(6) as usize];
            let _ = uwrite!(l, "command={} arg={}", name, e.b);
        }
        Kind::State => {
            let _ = uwrite!(l, "state scan={} held={} rx={} phase={} block={} manual={} off={} monitor={} feed={}",
                e.a & 7, (e.a >> 3) & 7, (e.a >> 6) & 7, e.a >> 9, block_name((e.b & 15) as u8),
                (e.b >> 4) & 7, (e.b >> 7) & 7, (e.b >> 10) & 7, (e.b >> 13) & 1);
        }
        Kind::Health => { let _ = uwrite!(l, "health checks={} queue={} sync={} refresh={}", e.a, e.b & 63, (e.b >> 6) & 7, e.b >> 9); }
    }
}

/// A dump fixes its sequence range at request time; overwritten entries are reported explicitly.
pub(crate) fn line(app: &App, live: &LiveAll, first: u32, count: u16, i: u16, l: &mut Line) -> bool {
    l.clear();
    match i {
        0 => {
            let _ = uwrite!(l, "watch-debug v=1 now={} mode={} remembered={} active={} phase={} block={} am_ms={} queue={} sync={} want={} checks={},{},{}",
                app.now, app.watch, app.watch_on, app.active, app.zone_watch.debug_phase(), block_name(app.watch_debug.blocked),
                app.radio.am_scan_ms, app.out.q.len(), app.out.sync, live.want, live.scan_checks[0], live.scan_checks[1], live.scan_checks[2]);
        }
        1 => { let _ = uwrite!(l, "trace capacity={} count={} first={} health_ms={}", CAPACITY, count, first, HEALTH_MS); }
        2 => {
            l.push(b"last-off ");
            match app.watch_debug.last_off { Some(e) => event(l, e), None => l.push(b"none") }
        }
        n if n - 3 < count => {
            let seq = first.wrapping_add((n - 3) as u32);
            match app.watch_debug.get(seq) {
                Some(e) => event(l, e),
                None => { let _ = uwrite!(l, "trace overwritten seq={}", seq); }
            }
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_history_keeps_the_last_off_cause_and_detects_overwritten_ranges() {
        let mut trace = Trace::new();
        trace.push(Event { kind: Kind::Watch, a: 4, b: Reason::HomeBack as u16, ..EMPTY });
        let off = trace.range().0;
        for _ in 0..CAPACITY + 7 { trace.push(Event { kind: Kind::Down, watch: 4, ..EMPTY }); }
        assert_eq!(trace.len as usize, CAPACITY);
        assert!(trace.get(off).is_none());
        assert_eq!(trace.last_off.unwrap().seq, off);
        assert_eq!(reason(trace.last_off.unwrap().b), "home-hold-back");
        assert_eq!(core::mem::size_of::<Event>(), 16);
        assert!(core::mem::size_of::<Trace>() <= 1120);
    }

    #[test]
    fn sequence_wrap_preserves_order_and_lookup() {
        let mut trace = Trace::new();
        trace.seq = u32::MAX - 1;
        for _ in 0..4 { trace.push(EMPTY); }
        let (first, count) = trace.range();
        assert_eq!(count, 4);
        for n in 0..4 { assert_eq!(trace.get(first.wrapping_add(n)).unwrap().seq, first.wrapping_add(n)); }
    }

    #[test]
    fn rf_progress_and_stop_are_observed_without_changing_saved_configuration() {
        struct Bytes(std::vec::Vec<u8>);
        impl crate::persist::Sink for Bytes { fn put(&mut self, b: &[u8]) { self.0.extend_from_slice(b); } }
        let mut app = App::new(crate::tests::set(), crate::tests::alert());
        app.set_watch(4);
        let mut before = Bytes(std::vec::Vec::new());
        app.save_state(&mut before);
        let mut live = LiveAll::default();
        live.slots[0].scanning = true;
        live.scan_checks[0] = 10;
        app.now = 100;
        observe(&mut app, &live);
        live.scan_checks[0] = 110;
        app.now = 5100;
        observe(&mut app, &live);
        let health = app.watch_debug.get(app.watch_debug.seq).unwrap();
        assert!(health.kind == Kind::Health && health.a == 100);
        live.slots[0].scanning = false;
        app.now = 5200;
        observe(&mut app, &live);
        let stop = app.watch_debug.get(app.watch_debug.seq).unwrap();
        assert!(stop.kind == Kind::State && stop.a & 7 == 0);
        assert_eq!(app.watch(), 4, "RF state observation must not change the selected mode");
        assert!(app.watch_debug.last_off.is_none(), "RF stopping is distinct from an explicit Watch Off");
        let mut after = Bytes(std::vec::Vec::new());
        app.save_state(&mut after);
        assert_eq!(before.0, after.0);
    }
}
