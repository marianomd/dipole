//! Zone Watch borrows the active slot's channel scanner. Zone only visits each eligible memory once;
//! combined watch includes its reference once per pass and retains B/C watch. Zone walking requires channel
//! mode; a VFO keeps listening to its current frequency and retains its saved zone for a later return.

use crate::{App, Slot};
use crate::chan::{Channel, ChannelStore, NO_ZONE};
use crate::screens::activity::Mode;
use ferrite_core::msg::RadioCmd;

pub(crate) const MODE: u8 = 3;
pub(crate) const ONLY: u8 = 4;
const DISMISSED: u16 = u16::MAX;

pub(crate) fn enabled(mode: u8) -> bool { matches!(mode, MODE | ONLY) }

pub(crate) fn reference_pos(app: &App, pos: u16) -> bool { app.watch == MODE && pos == 0 }

#[derive(Clone, Copy, Debug)]
enum Phase {
    Off,
    Running(u8, Slot),
    /// Own stale snapshots until Stop/Tune has reached RF, then keep the manually selected reference briefly.
    Settling(u8, u32),
    Reply(u8, Slot),
    /// The live squelch editor temporarily owns the heard memory; the selected reference is preserved.
    Inspect(u8, Slot, Option<u32>),
    /// The separate Scan tool owns RF. Keep the selected Watch mode and resume after it is left/stopped.
    ManualScan,
}

#[derive(Clone, Copy, Debug)]
/// Second field: last admitted memory + 1; zero is none, DISMISSED waits for a skipped hit to end.
pub(crate) struct ZoneWatch(Phase, u16);

impl ZoneWatch {
    pub const fn new() -> Self { Self(Phase::Off, 0) }

    pub fn slot(&self) -> Option<u8> {
        match self.0 { Phase::Running(s, _) => Some(s), _ => None }
    }

    /// Never persist a temporary channel used to reply to a zone hit.
    pub fn saved_slot<'a>(&'a self, slot: u8, current: &'a Slot) -> &'a Slot {
        match &self.0 { Phase::Reply(s, reference) | Phase::Inspect(s, reference, _) if *s == slot => reference, _ => current }
    }

    pub fn owned(&self) -> Option<u8> {
        match self.0 { Phase::Running(s, _) | Phase::Settling(s, _) => Some(s), _ => None }
    }
}

pub(crate) fn owns_slot(app: &App, slot: u8) -> bool { app.zone_watch.owned() == Some(slot) }
pub(crate) fn inspecting(app: &App) -> Option<u8> { if let Phase::Inspect(s, _, _) = app.zone_watch.0 { Some(s) } else { None } }
pub(crate) fn settling(app: &App, slot: u8) -> bool { owns_slot(app, slot) && !is_slot(app, slot) }
pub(crate) fn viewing_hits(app: &App) -> bool {
    enabled(app.watch) && !matches!(app.zone_watch.0, Phase::ManualScan)
        && matches!(app.screen, crate::Screen::Scan(s) if s.list)
}

/// Why the extra zone is not running. A stored choice remains selected while data owns C, so stopping
/// KISS/APRS can resume it; ordinary A/B/C watch and the existing data priority are unchanged.
pub(crate) fn blocked(app: &App, store: &impl ChannelStore) -> Option<&'static [u8]> {
    let s = app.slot(app.active);
    if app.aprs_c() || app.aprs_flag_decode() { return Some(b"Zone paused: data"); }
    if app.low_power() { return Some(b"Zone paused: low power"); }
    if app.radio.mode != Mode::Off { return Some(b"Zone paused: RF tool"); }
    if !s.on_channel() { return Some(b"Zone paused: VFO"); }
    if app.screen_or_under(|s| matches!(s, crate::Screen::Squelch(_)
        | crate::Screen::Value(crate::screens::value::Value { item: crate::slot::Item::Squelch, .. }))) {
        return Some(b"Zone paused: squelch");
    }
    if app.radio.keyed.is_some() || app.radio.data_keyed || app.paused_until.is_some() { return Some(b"Zone paused"); }
    if app.off & 1 << app.active != 0 || app.monitor & 1 << app.active != 0
        || app.mon_held == app.active + 1 {
        return Some(b"Zone paused: slot");
    }
    if s.zone == NO_ZONE || app.zlen(store, s.zone) == 0 { return Some(b"Zone: no members"); }
    let f = s.cfg().rx_of(s.freq());
    if f < ferrite_core::freq::mhz(64) || !crate::chan::rx_ok(f)
        || !matches!(s.cfg().mode, 0 | 1 | 2 | crate::slot::NAM) {
        return Some(b"Zone paused: RX path");
    }
    let own = app.zone_watch.owned().map_or(0, |s| 1 << s);
    if app.scan_mask & !own != 0 || app.range_feed.is_some() || app.range_scan.is_some()
        || app.screen_or_under(|s| matches!(s, crate::Screen::Scan(_))) && !viewing_hits(app) {
        return Some(b"Zone paused: scan");
    }
    None
}

fn stop(app: &mut App) {
    let Some(s) = app.zone_watch.owned() else { return };
    app.zone_watch.1 = 0;
    app.zone_watch.0 = Phase::Settling(s, app.now);
    app.radio.feed = app.radio.feed.filter(|f| f.slot != s);
    app.out.push(RadioCmd::Scan { slot: s, on: false });
    app.scan_mask &= !(1 << s);
    app.scan_hit[s as usize] = 0;
    app.zone_watch_hit[s as usize] = 0;
    app.radio.refresh &= !(1 << s);
    app.send_slot(s);
}

/// Select the exact heard memory in the current zone, including Local and duplicate frequencies.
/// This changes the saved reference only; the running scanner keeps ownership of RF.
fn keep_hit(app: &mut App, slot: u8, reference: &mut Slot, num: u16, store: &impl ChannelStore) -> bool {
    if reference.ch.is_some_and(|c| c.num == num) { return false; }
    let found = (0..app.zlen(store, reference.zone)).find_map(|pos|
        app.zat(store, reference.zone, pos).filter(|c| c.num == num && !c.skip()).map(|c| (pos, c)));
    let Some((pos, c)) = found else { return false; };
    (reference.pos, reference.ch, reference.vfo_mode) = (pos, Some(c), false);
    app.slots[slot as usize] = *reference;
    app.redraw_all();
    true
}

fn after_reception(app: &mut App, live: &ferrite_core::msg::LiveAll, store: &impl ChannelStore) {
    let Phase::Running(s, mut reference) = app.zone_watch.0 else { return; };
    if !app.zone_stay || s != app.active || app.slots[s as usize] != reference
        || !enabled(app.watch) || blocked(app, store).is_some() {
        app.zone_watch.1 = 0;
        return;
    }
    let lv = live.slots[s as usize];
    if !lv.scanning { return; }
    if app.zone_watch.1 == DISMISSED {
        if !lv.held { app.zone_watch.1 = 0; }
        return;
    }
    if lv.held && lv.squelch_open {
        app.zone_watch.1 = lv.chan.checked_sub(1).and_then(|p| candidate(app, s, p, store))
            .filter(|c| c.num < crate::chan::MAX_CHANNELS).map_or(0, |c| c.num + 1);
    } else if !lv.held && app.zone_watch.1 != 0 {
        let num = core::mem::take(&mut app.zone_watch.1) - 1;
        if keep_hit(app, s, &mut reference, num, store) {
            app.zone_watch.0 = Phase::Running(s, reference);
            // Combined Watch's reference entry and its duplicate exclusion have changed. Refresh
            // only after the reply window ends; never interrupt admitted audio or restart the scan.
            if app.watch == MODE { app.radio.refresh |= 1 << s; }
        }
    }
}

/// Skip is an explicit dismissal, including the stale live snapshot before RF observes ScanSkip.
pub(crate) fn skip_hit(app: &mut App) { app.zone_watch.1 = DISMISSED; }

/// Reconcile after input and before answering channel requests. A manual change supplies a new reference;
/// Stay may update the channel reference after reception; the active slot, zone and saved VFO stay put.
pub(crate) fn sync(app: &mut App, live: &ferrite_core::msg::LiveAll, store: &impl ChannelStore) {
    let editing = app.screen_or_under(|s| matches!(s, crate::Screen::Squelch(_)
        | crate::Screen::Value(crate::screens::value::Value { item: crate::slot::Item::Squelch, .. })));
    let may_inspect = editing && !app.aprs_c() && !app.aprs_flag_decode() && !app.low_power()
        && app.radio.mode == Mode::Off && app.radio.keyed.is_none() && !app.radio.data_keyed;
    if let Phase::Inspect(s, mut reference, mut closed_at) = app.zone_watch.0 {
        // RF may still report its old scanner snapshot while ScanInspect is in flight. A live
        // level change must not turn that stale scan bit into a list refresh over the held audio.
        app.scan_mask &= !(1 << s);
        app.radio.refresh &= !(1 << s);
        app.radio.feed = app.radio.feed.filter(|f| f.slot != s);
        // The slot-wide level belongs to the saved reference too. A channel override, when enabled,
        // is written through the ordinary editor to the heard memory, never to another channel.
        reference.cfg.squelch = app.slots[s as usize].cfg.squelch;
        if reference.ch.map(|c| c.num) == app.slots[s as usize].ch.map(|c| c.num) {
            reference.ch = app.slots[s as usize].ch;
        }
        let receiving = live.slots[s as usize].squelch_open;
        closed_at = if receiving { None } else { Some(closed_at.unwrap_or(app.now)) };
        app.zone_watch.0 = Phase::Inspect(s, reference, closed_at);
        let available = !app.aprs_c() && !app.aprs_flag_decode() && !app.low_power()
            && app.radio.mode == Mode::Off && app.radio.keyed.is_none() && !app.radio.data_keyed
            && s == app.active && enabled(app.watch) && (app.off | app.mute) & (1 << s) == 0;
        let reply_hold = receiving || closed_at.is_some_and(|at| app.now.wrapping_sub(at) < ferrite_core::scan::RESUME_WAIT_MS);
        // Closing an editor does not end a transmission. Keep the exact held receiver until RF
        // closes it; only then restore the saved reference and resume the zone's scanner.
        if available && (may_inspect || reply_hold) { return; }
        if available && app.zone_stay {
            if let Some(c) = app.slots[s as usize].ch { keep_hit(app, s, &mut reference, c.num, store); }
        }
        app.slots[s as usize] = reference;
        app.zone_watch.0 = Phase::Off;
        app.sync_now(s);
        app.out.push(RadioCmd::Watch(app.watch_mask()));
    }
    if may_inspect {
        if let Phase::Running(s, reference) = app.zone_watch.0 {
            let lv = live.slots[s as usize];
            let heard = if lv.scanning && lv.held && lv.chan != 0 {
                candidate(app, s, lv.chan - 1, store)
            } else { None };
            app.radio.feed = app.radio.feed.filter(|f| f.slot != s);
            app.scan_mask &= !(1 << s);
            app.radio.refresh &= !(1 << s);
            app.scan_hit[s as usize] = 0;
            app.zone_watch_hit[s as usize] = 0;
            if let Some(c) = heard {
                let slot = &mut app.slots[s as usize];
                (slot.ch, slot.vfo_mode, slot.zone) = (Some(c), false, c.zone);
            }
            app.zone_watch.0 = Phase::Inspect(s, reference, None);
            if let crate::Screen::Value(mut v) = app.screen {
                v.old = crate::screens::value::cur(app, v.item).0;
                app.screen = crate::Screen::Value(v);
            }
            if heard.is_some() {
                app.out.push(RadioCmd::ScanInspect { slot: s });
            } else {
                // Between hits the visible reference is the editor's receive context.
                app.out.push(RadioCmd::Scan { slot: s, on: false });
                app.sync_now(s);
            }
            app.out.push(RadioCmd::Watch(app.watch_mask()));
            return;
        }
    }
    if let Phase::Settling(s, until) = app.zone_watch.0 {
        app.scan_mask &= !(1 << s);
        app.radio.refresh &= !(1 << s);
        // Stop must be observed before a new list can run. sync_now below orders the complete new
        // reference before ScanChans; a manual hold gives the reference its own listening window.
        if live.slots[s as usize].scanning || !crate::after(app.now, until) { return; }
        app.zone_watch.0 = Phase::Off;
    }
    if matches!(app.zone_watch.0, Phase::ManualScan) {
        if enabled(app.watch) && (app.scan_mask != 0 || app.radio.feed.is_some()
            || app.screen_or_under(|s| matches!(s, crate::Screen::Scan(_)))) { return; }
        app.zone_watch.0 = Phase::Off;
    }
    if let Phase::Reply(s, mut reference) = app.zone_watch.0 {
        if app.radio.keyed.is_some() { return; }
        if app.zone_stay {
            if let Some(c) = app.slots[s as usize].ch { keep_hit(app, s, &mut reference, c.num, store); }
        }
        app.slots[s as usize] = reference;
        app.send_slot(s);
        app.zone_watch.0 = Phase::Off;
    }
    after_reception(app, live, store);
    let changed = match app.zone_watch.0 {
        Phase::Running(s, reference) => s != app.active || app.slots[s as usize] != reference,
        _ => false,
    };
    if !enabled(app.watch) || changed || blocked(app, store).is_some() {
        stop(app);
        return;
    }
    if app.zone_watch.slot().is_none() {
        let s = app.active;
        // An explicit scan owns the slot until it ends, including its first feed before live catches up.
        if app.radio.feed.is_some() || app.scan_mask != 0 { return; }
        // At boot or after editing, the reference may still be in the lazy slot outbox. It must reach
        // RF before ScanChans: a later TuneSlot would cancel the newly started scan. Keep room for both.
        let burst = crate::slot::params(&crate::slot::DEFAULT_CFG).len() + 4 + 4 + ferrite_core::scan::PRIO_MAX;
        if app.out.q.len() + burst > app.out.q.capacity() { return; }
        app.sync_now(s);
        app.zone_watch.0 = Phase::Running(s, app.slots[s as usize]);
        app.zone_watch.1 = 0;
        app.radio.hits_seen = 0;
        app.radio.zones = 0;
        app.radio.feed = Some(crate::chanscan::Feed { slot: s, full: true });
    }
}

pub(crate) fn is_slot(app: &App, slot: u8) -> bool { app.zone_watch.slot() == Some(slot) }

/// RF scans used internally by Zone Watch are not the user's separate Scan tool.
pub(crate) fn mask(app: &App) -> u8 { app.zone_watch.owned().or_else(|| inspecting(app)).map_or(0, |s| 1 << s) }

/// Stop before changing a logical reference; old candidates must never become the new selection.
pub(crate) fn before_tune(app: &mut App, slot: u8) -> bool {
    if !enabled(app.watch) || matches!(app.zone_watch.0, Phase::ManualScan) { return false; }
    if app.zone_watch.owned().is_none() && !app.slot(slot).on_channel() { return false; }
    // Silence the old candidate until the complete new reference is queued. The scan-stop command
    // between the two mute commands prevents the outbox from merging them.
    let muted = app.zone_watch.owned().is_some()
        && app.out.q.len() + crate::slot::params(&crate::slot::DEFAULT_CFG).len() + 8 <= app.out.q.capacity();
    if muted { app.out.push(RadioCmd::Mute(app.radio_mute() | mask(app) | 1 << slot)); }
    let owner = app.zone_watch.owned().unwrap_or(slot);
    stop(app);
    app.zone_watch.0 = Phase::Settling(owner, app.now.wrapping_add(500));
    muted
}

pub(crate) fn after_tune(app: &mut App, slot: u8, muted: bool) {
    if muted {
        app.sync_now(slot);
        app.send_mute();
    }
}

/// Qualified scan hits are recorded even while Home or another ordinary screen is visible.
pub(crate) fn record(app: &mut App, live: &ferrite_core::msg::LiveAll) {
    let Some(s) = app.zone_watch.slot() else { return; };
    let lv = live.slots[s as usize];
    if !lv.scanning { return; }
    if lv.hits != app.radio.hits_seen {
        app.radio.hits_seen = lv.hits;
        let f = if lv.last_hit != 0 { lv.last_hit } else { lv.freq };
        app.radio.push_hit(crate::screens::activity::Hit::new(f, app.now, lv.rssi), true);
    } else if lv.held && lv.squelch_open {
        app.radio.push_hit(crate::screens::activity::Hit::new(lv.freq, app.now, lv.rssi), false);
    }
}

pub(crate) fn hit(app: &App, slot: u8, live: &ferrite_core::msg::LiveAll) -> bool {
    let sl = live.slots[slot as usize];
    is_slot(app, slot) && sl.scanning && sl.held && sl.chan != 0 && !reference_pos(app, sl.chan - 1)
}

pub(crate) fn hit_channel(app: &App, slot: u8, live: &ferrite_core::msg::LiveAll, store: &impl ChannelStore) -> Option<Channel> {
    hit(app, slot, live).then(|| candidate(app, slot, live.slots[slot as usize].chan - 1, store)).flatten()
}

/// Display-only power information for a temporarily heard memory. Actual PTT still uses the normal
/// complete-memory handoff and all existing transmit checks.
pub(crate) fn power_name(app: &App, slot: u8, live: &ferrite_core::msg::LiveAll, store: &impl ChannelStore) -> &'static str {
    let Some(c) = hit_channel(app, slot, live, store) else { return crate::screens::transmit::power_name(app, slot) };
    let cfg = c.cfg;
    let tx = cfg.tx_of(c.rx);
    if !app.radio.tx_built || c.flags & crate::chan::FLAG_RX_ONLY != 0 || crate::slot::mode_am(cfg.mode)
        || cfg.mode == crate::slot::WFM || ferrite_core::txplan::check(tx, app.set.tx_region(), app.set.extend_tx).is_err()
        || !ferrite_core::txplan::relay_ok(cfg.rx_of(c.rx), tx) { return "No TX"; }
    ["LOW", "MID", "HIGH"][ferrite_core::txcal::band_power(tx, cfg.power) as usize % 3]
}

/// Release only the internal scan, never the selected Watch mode. Manual scanning keeps its original UI,
/// start/stop keys and resume rules; the reference sync must precede its start commands.
pub(crate) fn manual_scan(app: &mut App, slot: u8) {
    if !enabled(app.watch) { return; }
    if let Phase::Inspect(s,reference,_) = app.zone_watch.0 {
        if s==slot { app.slots[s as usize]=reference; app.sync_now(s); }
    }
    if owns_slot(app, slot) {
        stop(app);
        app.sync_now(slot);
    }
    app.zone_watch.0 = Phase::ManualScan;
}

pub(crate) fn stop_slot(app: &mut App, slot: u8) -> bool {
    if !owns_slot(app, slot) { return false; }
    stop(app);
    true
}

/// A zone candidate's exact list position, rather than a frequency lookup (two memories can have the same
/// RF frequency but different tones, offsets or RX-only flags).
pub(crate) fn candidate(app: &App, slot: u8, pos: u16, store: &impl ChannelStore) -> Option<Channel> {
    let sl = app.slot(slot);
    if !sl.on_channel() { return None; }
    if reference_pos(app, pos) {
        sl.ch
    } else {
        app.zat(store, sl.zone, pos - u16::from(app.watch == MODE))
    }
}

/// Stop the borrowed scanner before PTT. On a held memory, use the complete memory through the normal TX
/// checks, then restore the reference when key-up/refusal finishes. Between hits PTT uses the reference.
pub(crate) fn ptt(app: &mut App, slot: u8, store: &impl ChannelStore) -> bool {
    if let Phase::Inspect(s, reference, _) = app.zone_watch.0 {
        if s == slot {
            app.zone_watch.0 = Phase::Reply(s, reference);
            app.out.push(RadioCmd::Watch(app.watch_mask()));
            app.sync_now(slot);
            return true;
        }
    }
    if !is_slot(app, slot) { return false; }
    let reference = app.slots[slot as usize];
    let hit = app.zone_watch_hit[slot as usize];
    let c = (app.scan_hit[slot as usize] != 0 && hit != 0)
        .then(|| candidate(app, slot, hit - 1, store)).flatten();
    stop(app);
    if let Some(c) = c.filter(|c| c.num != u16::MAX) {
        let s = &mut app.slots[slot as usize];
        (s.ch, s.vfo_mode, s.zone) = (Some(c), false, c.zone);
        app.zone_watch.0 = Phase::Reply(slot, reference);
        app.sync_now(slot);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chan::{channel, Table, FLAG_RX_ONLY};
    use crate::slot::DEFAULT_CFG;
    use ferrite_core::freq::mhz;
    use ferrite_core::msg::LiveAll;

    // Unit fixtures acknowledge the reference tune; stale/in-flight snapshots are exercised explicitly.
    fn sync(app: &mut App, store: &impl ChannelStore) {
        let mut live = LiveAll::default();
        for (s, slot) in live.slots.iter_mut().enumerate() { slot.freq = app.tuned_freq(s as u8); }
        super::sync(app, &live, store);
    }

    const CHANNELS: [Channel; 3] = [
        channel(0, 0, mhz(145), "Reference", DEFAULT_CFG),
        channel(1, 0, mhz(146), "Zone 1", DEFAULT_CFG),
        channel(2, 0, mhz(146), "Zone 2", crate::slot::SlotCfg { offset: -60_000, tx_tone: 885, ..DEFAULT_CFG }),
    ];
    const ZONES: [&[u8]; 2] = [b"Test", b"Empty"];

    fn fixture() -> (App, Table<'static>) {
        let store = Table { zones: &ZONES, channels: &CHANNELS };
        let mut app = App::new(crate::tests::set(), crate::tests::alert());
        app.set_channel(0, 0, 0, &store);
        app.set_watch(MODE);
        while app.pop_cmd().is_some() {}
        (app, store)
    }

    #[test]
    fn after_rx_returns_or_keeps_the_exact_memory_without_stopping_watch() {
        for mode in [MODE, ONLY] {
            for stay in [false, true] {
                let (mut app, store) = fixture();
                app.set_watch(mode);
                app.zone_stay = stay;
                sync(&mut app, &store);
                app.radio.feed = None;
                let original = app.slots;
                while app.pop_cmd().is_some() {}
                let mut live = LiveAll::default();
                live.slots[0] = ferrite_core::msg::SlotLive {
                    scanning: true, held: true, squelch_open: true,
                    chan: 3 + u16::from(mode == MODE), freq: CHANNELS[2].rx, ..Default::default()
                };
                super::sync(&mut app, &live, &store);
                assert_eq!(app.slots, original, "keep the reference during admitted audio");
                live.slots[0].squelch_open = false;
                super::sync(&mut app, &live, &store);
                assert_eq!(app.slots, original, "keep the normal reply window");
                live.slots[0].held = false;
                super::sync(&mut app, &live, &store);
                assert_eq!(app.slots[0].ch.unwrap(), CHANNELS[if stay { 2 } else { 0 }]);
                assert_eq!(app.slots[0].pos, if stay { 2 } else { 0 });
                assert_eq!(&app.slots[1..], &original[1..]);
                assert_eq!(app.watch, mode);
                assert_eq!(app.zone_watch.slot(), Some(0));
                assert_eq!(app.radio.refresh & 1 != 0, stay && mode == MODE);
                assert!(!core::iter::from_fn(|| app.pop_cmd()).any(|c|
                    matches!(c, RadioCmd::TuneSlot { .. } | RadioCmd::Scan { .. } | RadioCmd::ScanChans { .. })));
                super::sync(&mut app, &live, &store);
                assert_eq!(app.zone_watch.slot(), Some(0), "new reference must not stop/restart Watch");
            }
        }
    }

    #[test]
    fn after_rx_ignores_unopened_candidates_and_never_overrides_manual_tuning() {
        for opened in [false, true] {
            let (mut app, store) = fixture();
            app.zone_stay = true;
            sync(&mut app, &store);
            app.radio.feed = None;
            let mut live = LiveAll::default();
            live.slots[0] = ferrite_core::msg::SlotLive {
                scanning: true, held: true, squelch_open: opened, chan: 4, freq: CHANNELS[2].rx, ..Default::default()
            };
            super::sync(&mut app, &live, &store);
            if opened { app.set_channel(0, 0, 1, &store); }
            live.slots[0].held = false;
            live.slots[0].squelch_open = false;
            super::sync(&mut app, &live, &store);
            assert_eq!(app.slots[0].ch.unwrap(), CHANNELS[usize::from(opened)]);
        }
    }

    #[test]
    fn last_reception_on_the_reference_supersedes_an_earlier_zone_hit() {
        for mode in [MODE, ONLY] {
            let (mut app, store) = fixture();
            app.set_watch(mode);
            app.zone_stay = true;
            sync(&mut app, &store);
            app.radio.feed = None;
            let original = app.slots[0];
            let mut live = LiveAll::default();
            live.slots[0] = ferrite_core::msg::SlotLive {
                scanning: true, held: true, squelch_open: true,
                chan: 3 + u16::from(mode == MODE), freq: CHANNELS[2].rx, ..Default::default()
            };
            super::sync(&mut app, &live, &store);
            // Coalesced snapshots may omit the short scanning interval between two receptions.
            live.slots[0].chan = 1;
            live.slots[0].freq = CHANNELS[0].rx;
            super::sync(&mut app, &live, &store);
            live.slots[0].held = false;
            live.slots[0].squelch_open = false;
            super::sync(&mut app, &live, &store);
            assert_eq!(app.slots[0], original);
            assert_eq!(app.zone_watch.slot(), Some(0));
        }
    }

    #[test]
    fn skipping_a_hit_prevents_stay_from_adopting_it_even_before_rf_acknowledges_skip() {
        for mode in [MODE, ONLY] {
            let (mut app, store) = fixture();
            app.set_watch(mode);
            app.zone_stay = true;
            sync(&mut app, &store);
            app.radio.feed = None;
            let original = app.slots[0];
            let mut live = LiveAll::default();
            live.slots[0] = ferrite_core::msg::SlotLive {
                scanning: true, held: true, squelch_open: true,
                chan: 3 + u16::from(mode == MODE), freq: CHANNELS[2].rx, ..Default::default()
            };
            super::sync(&mut app, &live, &store);
            skip_hit(&mut app);
            super::sync(&mut app, &live, &store);
            live.slots[0].held = false;
            live.slots[0].squelch_open = false;
            super::sync(&mut app, &live, &store);
            assert_eq!(app.slots[0], original);
            assert_eq!(app.zone_watch.slot(), Some(0));
        }
    }

    #[test]
    fn after_rx_shortcut_cycles_and_reset_restores_return() {
        let (mut app, _) = fixture();
        let path = [1, 6, 9];
        assert_eq!(crate::screens::groups::choice(&app, &path), Some((0, 2)));
        assert!(crate::screens::groups::change(&mut app, &path, 1));
        assert!(app.zone_stay);
        assert!(crate::screens::groups::change(&mut app, &path, 1));
        assert!(!app.zone_stay);
        assert!(crate::screens::groups::change(&mut app, &path, 1));
        crate::screens::groups::reset(&mut app, &path);
        assert!(!app.zone_stay);
    }

    #[test]
    fn stay_after_squelch_inspection_keeps_audio_then_selects_the_exact_heard_memory() {
        for mode in [MODE, ONLY] {
            let (mut app, store) = fixture();
            app.set_watch(mode);
            app.zone_stay = true;
            sync(&mut app, &store);
            while app.pop_cmd().is_some() {}
            let mut live = LiveAll::default();
            live.slots[0] = ferrite_core::msg::SlotLive {
                scanning: true, held: true, squelch_open: true,
                chan: 3 + u16::from(mode == MODE), freq: CHANNELS[2].rx, ..Default::default()
            };
            app.screen = crate::Screen::Value(crate::screens::value::Value::new(crate::slot::Item::Squelch, &app));
            super::sync(&mut app, &live, &store);
            while app.pop_cmd().is_some() {}
            app.screen = crate::Screen::Home;
            live.slots[0].scanning = false;
            super::sync(&mut app, &live, &store);
            assert_eq!(inspecting(&app), Some(0));
            assert!(app.pop_cmd().is_none(), "leaving LP3 must not interrupt admitted audio");
            live.slots[0].squelch_open = false;
            super::sync(&mut app, &live, &store);
            app.now += ferrite_core::scan::RESUME_WAIT_MS + 1;
            super::sync(&mut app, &live, &store);
            assert_eq!(app.slots[0].ch.unwrap(), CHANNELS[2]);
            assert_eq!(app.slots[0].pos, 2);
            assert_eq!(app.zone_watch.slot(), Some(0));
        }
    }

    #[test]
    fn home_names_the_channel_zone_and_its_total_members() {
        let (app, store) = fixture();
        let mut head = ferrite_ui::text::Buf::<32>::new();
        app.head_text(0, &LiveAll::default(), &store, &mut head);
        assert!(head.as_bytes().ends_with(b"Test (3)"));
    }

    #[test]
    fn squelch_editor_pins_the_heard_memory_without_retune_and_restores_the_reference() {
        let (mut app, store) = fixture();
        sync(&mut app, &store);
        let reference = app.slots[0];
        while app.pop_cmd().is_some() {}
        let mut live = LiveAll::default();
        live.slots[0] = ferrite_core::msg::SlotLive { scanning: true, held: true, chan: 4, freq: mhz(146), squelch_open: true, carrier: true, ..Default::default() };
        app.screen = crate::Screen::Value(crate::screens::value::Value::new(crate::slot::Item::Squelch, &app));
        super::sync(&mut app, &live, &store);
        let cmds: std::vec::Vec<_> = core::iter::from_fn(|| app.pop_cmd()).collect();
        assert!(cmds.contains(&RadioCmd::ScanInspect { slot: 0 }));
        assert!(!cmds.iter().any(|c| matches!(c, RadioCmd::TuneSlot { .. } | RadioCmd::Mute(_) | RadioCmd::Scan { .. })));
        assert_eq!(app.slots[0].ch.unwrap().num, 2);
        assert_eq!(*app.zone_watch.saved_slot(0, &app.slots[0]), reference);
        assert_eq!(app.watch_mask(), 1);
        app.set_slot_squelch(0, 7);
        super::sync(&mut app, &live, &store);
        assert_eq!(app.zone_watch.saved_slot(0, &app.slots[0]).cfg.squelch, 7);
        app.screen = crate::Screen::Home;
        live.slots[0].scanning = false;
        super::sync(&mut app, &live, &store);
        assert_eq!(inspecting(&app),Some(0),"leaving LP3 keeps the ongoing transmission");
        assert_eq!(app.slots[0].ch.unwrap().num,2);
        assert!(!core::iter::from_fn(||app.pop_cmd()).any(|c|matches!(c,RadioCmd::TuneSlot {..}|RadioCmd::Scan {..}|RadioCmd::ScanChans {..})),"no retune or scan restart over admitted audio");
        live.slots[0].squelch_open=false;
        live.slots[0].carrier=false;
        super::sync(&mut app, &live, &store);
        assert_eq!(inspecting(&app),Some(0),"keep the ordinary reply window after RF closes");
        app.now=app.now.wrapping_add(ferrite_core::scan::RESUME_WAIT_MS+1);
        super::sync(&mut app, &live, &store);
        assert_eq!(app.slots[0].ch, reference.ch);
        assert_eq!(app.slots[0].cfg.squelch, 7);
        assert_eq!(app.watch, MODE);
    }

    #[test]
    fn turning_squelch_during_a_zone_hit_never_refreshes_or_restarts_the_scanner() {
        for mode in [MODE, ONLY] {
            let (mut app, store) = fixture();
            app.set_watch(mode);
            app.set.channel_sql = false;
            sync(&mut app, &store);
            crate::chanscan::feed(&mut app, &store);
            while app.pop_cmd().is_some() {}
            let mut live = LiveAll::default();
            live.slots[0] = ferrite_core::msg::SlotLive {
                scanning: true, held: true, chan: 3 + u16::from(mode == MODE),
                freq: CHANNELS[2].rx, squelch_open: true, carrier: true, ..Default::default()
            };
            app.tick(1000, &live, &store);
            app.open(crate::screens::nav::Dest::Value(crate::slot::Item::Squelch));
            app.tick(1100, &live, &store);
            while app.pop_cmd().is_some() {}
            // Input can arrive before RF acknowledges ScanInspect: its last snapshot still scans.
            app.knob(-1, 1110, &store);
            app.radio.scan_ver = store.chan_version().wrapping_sub(1);
            app.tick(1120, &live, &store);
            let cmds: std::vec::Vec<_> = core::iter::from_fn(|| app.pop_cmd()).collect();
            assert!(cmds.iter().any(|c| matches!(c, RadioCmd::SlotParam { param: ferrite_core::msg::Param::Squelch, .. })));
            assert!(!cmds.iter().any(|c| matches!(c, RadioCmd::TuneSlot { .. }
                | RadioCmd::Scan { .. } | RadioCmd::ScanSet { .. } | RadioCmd::ScanChans { .. })), "{cmds:?}");
            live.slots[0].scanning = false;
            app.tick(1130, &live, &store);
            assert_eq!(inspecting(&app), Some(0));
            assert_eq!(app.slots[0].ch.unwrap().num, CHANNELS[2].num);
            assert!(!core::iter::from_fn(|| app.pop_cmd()).any(|c| matches!(c,
                RadioCmd::TuneSlot { .. } | RadioCmd::ScanChans { .. })));
            app.knob(1, 1140, &store);
            app.tick(1150, &live, &store);
            app.key_down(crate::Key::Exit, 1160, &store);
            app.key_up(crate::Key::Exit, 1170, &store);
            app.tick(1180, &live, &store);
            assert_eq!(app.screen, crate::Screen::Home);
            assert_eq!(inspecting(&app), Some(0), "keep the admitted reception after BACK");
            assert_eq!(app.watch, mode);
            assert!(!core::iter::from_fn(|| app.pop_cmd()).any(|c| matches!(c,
                RadioCmd::TuneSlot { .. } | RadioCmd::Scan { .. } | RadioCmd::ScanChans { .. })));
        }
    }

    #[test]
    fn data_preemption_releases_a_squelch_inspection_without_losing_the_reference() {
        let (mut app, store) = fixture();
        sync(&mut app, &store);
        let reference = app.slots[0];
        let mut live = LiveAll::default();
        live.slots[0] = ferrite_core::msg::SlotLive { scanning: true, held: true, chan: 4, freq: mhz(146), squelch_open: true, ..Default::default() };
        app.screen = crate::Screen::Value(crate::screens::value::Value::new(crate::slot::Item::Squelch, &app));
        super::sync(&mut app, &live, &store);
        assert_eq!(inspecting(&app), Some(0));
        app.set.aprs_mode = true;
        super::sync(&mut app, &live, &store);
        assert_eq!(inspecting(&app), None);
        assert_eq!(app.slots[0], reference);
        assert_eq!(app.watch, MODE);
        assert_ne!(app.watch_mask() & 4, 0);
    }

    #[test]
    fn combined_walk_has_one_reference_turn_per_pass_without_moving_saved_slots() {
        let (mut app, store) = fixture();
        let reference = app.slots;
        sync(&mut app, &store);
        assert_eq!(app.watch_mask(), 0b111);
        assert_eq!(app.zone_watch.slot(), Some(0));
        assert_eq!(crate::chanscan::len(&app, 0, &store), 4);
        let nums: std::vec::Vec<_> = (0..4).map(|p| crate::chanscan::at(&app, 0, p, &store).unwrap().num).collect();
        assert_eq!(nums, [0, 0, 1, 2]); // the duplicate zone entry is skipped before RF
        crate::chanscan::feed(&mut app, &store);
        let cmds: std::vec::Vec<_> = core::iter::from_fn(|| app.pop_cmd()).collect();
        assert!(cmds.contains(&RadioCmd::ScanResume { slot: 0, code: 11 }));
        assert!(cmds.contains(&RadioCmd::ScanChans { slot: 0, from: 0, prio_s: 0 }));
        assert_eq!(app.slots, reference);
        assert_eq!(app.active, 0);
        // The other two references continue to belong to the ordinary watch scheduler.
        assert_eq!(app.slots[1..], reference[1..]);
    }

    #[test]
    fn data_ownership_suspends_zone_without_changing_the_selected_watch() {
        let (mut app, store) = fixture();
        let reference = app.slots[0];
        sync(&mut app, &store);
        app.set.aprs_mode = true;
        sync(&mut app, &store);
        assert_eq!(app.zone_watch.slot(), None);
        assert_eq!(app.watch, MODE);
        assert_eq!(app.watch_mask(), 0b111);
        assert_eq!(blocked(&app, &store), Some(b"Zone paused: data".as_slice()));
        assert_eq!(app.slots[0], reference);
        app.set.aprs_mode = false;
        sync(&mut app, &store);
        assert_eq!(app.zone_watch.slot(), Some(0));
        app.set.kiss_port = 2;
        app.set.bt = true;
        sync(&mut app, &store);
        assert_eq!(app.zone_watch.slot(), None);
        assert_eq!(app.watch, MODE);
        while app.pop_cmd().is_some() {} // host drains the stopped scan/reference sync before resuming
        app.set.bt = false; // selected BT KISS without a powered module does not hold the radio
        sync(&mut app, &store);
        assert_eq!(app.zone_watch.slot(), Some(0));
    }

    #[test]
    fn held_side1_pauses_zone_until_release_then_resumes_the_selected_watch() {
        for mode in [MODE, ONLY] {
            let (mut app, store) = fixture();
            app.set_watch(mode);
            sync(&mut app, &store);
            while app.pop_cmd().is_some() {}
            let reference = app.slots;
            let mut live = LiveAll::default();
            live.slots[0].scanning = true;
            live.slots[0].freq = mhz(146);
            app.key_down(crate::Key::Side(1), 1000, &store);
            app.tick(1800, &live, &store);
            let cmds: std::vec::Vec<_> = core::iter::from_fn(|| app.pop_cmd()).collect();
            assert!(cmds.contains(&RadioCmd::Monitor { slot: 0, on: true }));
            assert!(cmds.contains(&RadioCmd::Scan { slot: 0, on: false }));
            assert_eq!(app.monitor, 0, "a held monitor is not latched");
            assert_eq!(app.mon_held, 1);
            assert_eq!(app.watch, mode);
            assert_eq!(app.zone_watch.slot(), None);

            live.slots[0].scanning = false;
            live.slots[0].freq = mhz(145);
            for now in [1900, 2000, 2500] {
                app.tick(now, &live, &store);
                let cmds: std::vec::Vec<_> = core::iter::from_fn(|| app.pop_cmd()).collect();
                assert!(!cmds.iter().any(|c| matches!(c, RadioCmd::ScanChans { .. })));
                assert_eq!(app.zone_watch.slot(), None);
            }
            app.key_up(crate::Key::Side(1), 2600, &store);
            app.tick(2650, &live, &store);
            let cmds: std::vec::Vec<_> = core::iter::from_fn(|| app.pop_cmd()).collect();
            assert!(cmds.contains(&RadioCmd::Monitor { slot: 0, on: false }));
            assert!(cmds.iter().any(|c| matches!(c, RadioCmd::ScanChans { slot: 0, .. })));
            assert_eq!(app.zone_watch.slot(), Some(0));
            assert_eq!(app.mon_held, 0);
            assert_eq!(app.watch, mode);
            assert_eq!(app.slots, reference);
        }
    }

    #[test]
    fn active_change_releases_the_old_slot_and_empty_zone_falls_back_to_watch() {
        let (mut app, store) = fixture();
        sync(&mut app, &store);
        app.slots[1] = app.slots[0];
        app.active = 1;
        app.slots[1].zone = 1;
        sync(&mut app, &store);
        assert_eq!(app.zone_watch.slot(), None);
        assert_eq!(app.watch_mask(), 0b111);
        sync(&mut app, &store);
        assert_eq!(app.zone_watch.slot(), None);
        app.slots[1].zone = 0;
        sync(&mut app, &store);
        assert_eq!(app.zone_watch.slot(), Some(1));
    }

    #[test]
    fn reply_uses_the_exact_memory_even_when_frequencies_match_then_restores_reference() {
        let (mut app, store) = fixture();
        let reference = app.slots[0];
        sync(&mut app, &store);
        app.scan_hit[0] = mhz(146);
        app.zone_watch_hit[0] = 4; // position 3 + 1: memory 2, not memory 1 on the same frequency
        assert!(ptt(&mut app, 0, &store));
        assert_eq!(app.slots[0].ch.unwrap().num, 2);
        assert_eq!(crate::screens::transmit::tx_freq(&app, 0), mhz(146) - 60_000);
        assert_eq!(app.slots[0].cfg().sent_tone(), 885);
        assert_eq!(*app.zone_watch.saved_slot(0, &app.slots[0]), reference);
        app.radio.keyed = Some(0);
        sync(&mut app, &store);
        assert_eq!(app.slots[0].ch.unwrap().num, 2);
        app.radio.keyed = None;
        sync(&mut app, &store);
        assert_eq!(app.slots[0], reference);
    }

    #[test]
    fn receive_only_hit_keeps_its_tx_refusal_and_reference_is_restored_after_refusal() {
        let (mut app, store) = fixture();
        sync(&mut app, &store);
        let reference = app.slots[0];
        let mut channels = CHANNELS;
        channels[2].flags |= FLAG_RX_ONLY;
        let store = Table { zones: &ZONES, channels: &channels };
        app.scan_hit[0] = mhz(146);
        app.zone_watch_hit[0] = 4;
        ptt(&mut app, 0, &store);
        app.radio.tx_built = true;
        assert_eq!(crate::screens::transmit::ptt_refusal(&app, 0), Some(ferrite_core::txplan::Refusal::RxOnlyChannel));
        sync(&mut app, &store);
        assert_eq!(app.slots[0], reference);
    }

    #[test]
    fn scan_answers_exclude_skip_aprs_hf_and_duplicate_reference() {
        let (mut app, _) = fixture();
        let mut channels = CHANNELS;
        channels[1].flags |= crate::chan::FLAG_APRS;
        channels[2].flags |= crate::chan::FLAG_SKIP;
        let store = Table { zones: &ZONES, channels: &channels };
        sync(&mut app, &store);
        crate::chanscan::feed(&mut app, &store);
        while app.pop_cmd().is_some() {}
        let mut live = LiveAll::default();
        for pos in [1, 2, 3] {
            live.set_want(Some((0, pos)));
            crate::chanscan::answer(&mut app, &live, &store);
            let cmds: std::vec::Vec<_> = core::iter::from_fn(|| app.pop_cmd()).collect();
            assert_eq!(cmds, [RadioCmd::ScanEntry { slot: 0, pos, rx: 0 }]);
        }
        channels[1].flags = 0;
        channels[1].rx = mhz(30);
        let store = Table { zones: &ZONES, channels: &channels };
        live.set_want(Some((0, 2)));
        crate::chanscan::answer(&mut app, &live, &store);
        assert_eq!(app.pop_cmd(), Some(RadioCmd::ScanEntry { slot: 0, pos: 2, rx: 0 }));
    }

    #[test]
    fn side2_starts_the_separate_scan_without_replacing_the_selected_watch() {
        let (mut app, store) = fixture();
        sync(&mut app, &store);
        crate::screens::scan::side2(&mut app, &store);
        assert_eq!(app.zone_watch.slot(), None);
        assert_eq!(app.watch, MODE);
        assert!(matches!(app.screen, crate::Screen::Scan(_)));
        sync(&mut app, &store);
        assert_eq!(app.zone_watch.slot(), None, "Zone does not take RF back from the Scan screen");
    }

    #[test]
    fn pending_reference_sync_precedes_the_zone_scan_start() {
        let (mut app, store) = fixture();
        app.send_slot(0); // like a restored slot or an edit not yet drained by the host
        app.service_scans(&LiveAll::default(), &store);
        let cmds: std::vec::Vec<_> = core::iter::from_fn(|| app.pop_cmd()).collect();
        let tune = cmds.iter().position(|c| matches!(c, RadioCmd::TuneSlot { slot: 0, .. })).unwrap();
        let start = cmds.iter().position(|c| matches!(c, RadioCmd::ScanChans { slot: 0, .. })).unwrap();
        assert!(tune < start);
        assert!(!cmds[start + 1..].iter().any(|c| matches!(c, RadioCmd::TuneSlot { slot: 0, .. })));
    }

    #[test]
    fn background_probe_stays_on_reference_and_only_a_held_hit_is_brought_forward() {
        let (mut app, store) = fixture();
        let reference = app.slots[0];
        sync(&mut app, &store);
        let mut live = LiveAll::default();
        live.slots[0] = ferrite_core::msg::SlotLive {
            scanning: true, chan: 4, freq: mhz(146), squelch_open: true, rssi: -75,
            scan_profile: ferrite_core::scan::RxProfile::new(2, 6, 885, false), hits: 7,
            ..Default::default()
        };
        assert_eq!(app.card_name(0, &live, &store).as_bytes(), b"Reference");
        assert_eq!(app.shown_freq(0, &live), mhz(145));
        assert_eq!(app.display_cfg(0, &live, &store).mode, DEFAULT_CFG.mode);
        assert_eq!(app.state(0, &live).0, "watch");
        assert!(!app.display_slot(0, &live).scanning);
        assert!(!app.display_slot(0, &live).squelch_open);
        assert!(!app.status_bar(&live, &ferrite_core::msg::Device::default()).scan);
        assert_eq!(app.status_bar(&live, &ferrite_core::msg::Device::default()).watch, 4);
        live.slots[0].held = true;
        assert_eq!(app.card_name(0, &live, &store).as_bytes(), b"Zone 2");
        assert_eq!(app.shown_freq(0, &live), mhz(146));
        assert_eq!(app.display_cfg(0, &live, &store).mode, 2);
        assert_eq!(app.display_cfg(0, &live, &store).offset, -60_000);
        assert_eq!(app.state(0, &live).0, "RX");
        assert_eq!(app.slots[0], reference, "bringing a hit never edits the saved reference");
        live.slots[0].held = false;
        assert_eq!(app.card_name(0, &live, &store).as_bytes(), b"Reference");
    }

    #[test]
    fn all_home_layouts_render_background_search_as_the_unchanged_reference() {
        let (mut app, store) = fixture();
        sync(&mut app, &store);
        let dev = ferrite_core::msg::Device::default();
        let mut reference = LiveAll::default();
        reference.slots[0] = ferrite_core::msg::SlotLive {
            scanning: true, chan: 1, freq: mhz(145), rssi: -121, rssi_raw: -121, ..Default::default()
        };
        let mut probe = reference;
        probe.slots[0] = ferrite_core::msg::SlotLive {
            scanning: true, chan: 4, freq: mhz(146), rssi: -60, rssi_raw: -60,
            squelch_open: true, hits: 9, last_hit: mhz(146),
            scan_profile: ferrite_core::scan::RxProfile::new(2, 6, 885, true), ..Default::default()
        };
        for layout in 0..3 {
            app.set.layout = layout;
            app.redraw_all();
            let mut a = ferrite_ui::fb::FrameBuffer::new();
            app.render(&mut a, &reference, &dev, &store);
            app.redraw_all();
            let mut b = ferrite_ui::fb::FrameBuffer::new();
            app.render(&mut b, &probe, &dev, &store);
            assert!(a.px == b.px, "layout {layout} exposed background channel/mode/RSSI");
        }
    }

    #[test]
    fn background_zone_walk_reaches_all_memories_while_reference_stays_visible() {
        let (mut app, _) = fixture();
        let mut channels = [CHANNELS[0]; 9];
        for (i, c) in channels.iter_mut().enumerate() {
            c.num = i as u16;
            c.rx += i as u32 * 2500;
        }
        let store = Table { zones: &ZONES, channels: &channels };
        let mut scans = core::array::from_fn(|_| ferrite_core::scan::Scan::new());
        let mut engine = ferrite_core::scan::ChanScans::new();
        let mut live = LiveAll::default();
        let mut visited = [false; 9];
        let mut tuned = [false; 9];
        for now in (0..5000).step_by(10) {
            live.set_want(engine.want(&scans));
            app.service_scans(&live, &store);
            while let Some(c) = app.pop_cmd() {
                if let Some((_, f)) = engine.cmd(&c, &mut scans, now) {
                    live.slots[0].freq = f;
                    tuned[((f - mhz(145)) / 2500) as usize] = true;
                }
            }
            let step = engine.tick(0, &mut scans[0], now, false);
            if let Some(f) = step.tune {
                live.slots[0].freq = f;
                tuned[((f - mhz(145)) / 2500) as usize] = true;
            }
            let p = engine.chan(0, &scans[0]);
            live.slots[0].scanning = true;
            live.slots[0].chan = p + 1;
            if p > 0 { visited[(p - 1) as usize] = true; }
            assert_eq!(app.shown_freq(0, &live), mhz(145));
        }
        assert!(visited[1..].iter().all(|&v| v), "some zone memories were never reached: {visited:?}");
        assert!(tuned[1..].iter().all(|&v| v), "some memories never produced an RF tune: {tuned:?}");
    }

    #[test]
    fn zone_only_visits_every_memory_once_per_pass_without_mutating_slots() {
        let (mut app, _) = fixture();
        let mut channels = [CHANNELS[0]; 9];
        for (i, c) in channels.iter_mut().enumerate() {
            c.num = i as u16;
            c.rx += i as u32 * 2500;
        }
        let store = Table { zones: &ZONES, channels: &channels };
        let saved = app.slots;
        app.set_watch(ONLY);
        let mut scans = core::array::from_fn(|_| ferrite_core::scan::Scan::new());
        let mut engine = ferrite_core::scan::ChanScans::new();
        let mut live = LiveAll::default();
        let mut tunes = std::vec::Vec::new();
        for now in (0..3000).step_by(10) {
            live.set_want(engine.want(&scans));
            app.service_scans(&live, &store);
            while let Some(c) = app.pop_cmd() {
                if let Some((s, f)) = engine.cmd(&c, &mut scans, now) {
                    assert_eq!(s, 0);
                    tunes.push(f);
                }
            }
            if let Some(f) = engine.tick(0, &mut scans[0], now, false).tune { tunes.push(f); }
            if tunes.iter().filter(|&&f| f != mhz(145)).count() >= 16 { break; }
        }
        let others: std::vec::Vec<_> = tunes.iter().copied().filter(|&f| f != mhz(145)).collect();
        assert!(others.len() >= 16, "two complete zone sweeps must reach RF");
        for (i, &f) in others[..16].iter().enumerate() { assert_eq!(f, channels[1 + i % 8].rx); }
        tunes.dedup();
        assert!(tunes.len() >= 18, "two full passes including the visible channel");
        for (i, &f) in tunes[..18].iter().enumerate() { assert_eq!(f, channels[i % 9].rx); }
        assert_eq!(app.watch_mask(), 0, "the scheduler adds only the active slot");
        assert_eq!(app.slots, saved);
        assert_eq!(app.off, 0, "unwatched slots remain configured and enabled");
        assert_eq!(app.state(0, &live).0, "watch");
        assert_eq!(app.state(1, &live).0, "off");
        assert_eq!(app.state(2, &live).0, "off");
        assert_eq!(app.status_bar(&live, &Default::default()).watch, 6);
    }

    #[test]
    fn vfo_keeps_only_its_frequency_and_never_answers_a_hidden_zone() {
        for mode in [MODE, ONLY] {
            let (mut app, store) = fixture();
            app.slots[0].vfo_mode = true;
            app.slots[0].vfo = mhz(150);
            app.set_watch(mode);
            while app.pop_cmd().is_some() {}
            let reference = app.slots[0];
            sync(&mut app, &store);
            assert_eq!(blocked(&app, &store), Some(b"Zone paused: VFO".as_slice()));
            assert_eq!(app.zone_watch.slot(), None);
            assert!(app.radio.feed.is_none());
            assert!(app.pop_cmd().is_none(), "no hidden scanner may start");
            for pos in 0..6 { assert!(candidate(&app, 0, pos, &store).is_none()); }
            assert_eq!(app.watch_mask(), if mode == MODE { 0b111 } else { 0 });
            assert_eq!(app.state(0, &LiveAll::default()).0, "idle");
            assert!(!before_tune(&mut app, 0), "an ordinary VFO tune does not borrow the scanner");
            assert_eq!(app.zone_watch.owned(), None);
            assert_eq!(app.slots[0], reference);
            app.slots[0].vfo_mode = false;
            sync(&mut app, &store);
            assert_eq!(app.zone_watch.slot(), Some(0), "returning to channel mode resumes the retained zone");
            assert_eq!(app.watch, mode);
        }
    }

    #[test]
    fn switching_zone_modes_restarts_the_list_and_manual_scan_keeps_zone_only_selected() {
        let (mut app, store) = fixture();
        sync(&mut app, &store);
        assert_eq!(crate::chanscan::len(&app, 0, &store), 4);
        app.set_watch(ONLY);
        assert_eq!(app.zone_watch.slot(), None);
        while app.pop_cmd().is_some() {}
        sync(&mut app, &store);
        assert_eq!(crate::chanscan::len(&app, 0, &store), 3);
        crate::screens::scan::side2(&mut app, &store);
        sync(&mut app, &store);
        assert_eq!(app.watch, ONLY);
        assert_eq!(app.zone_watch.slot(), None);
        assert!(matches!(app.screen, crate::Screen::Scan(_)));
    }

    #[test]
    fn stepping_reference_hides_stale_hits_and_waits_for_tune_ack_before_restarting() {
        let (mut app, store) = fixture();
        app.set_watch(ONLY);
        sync(&mut app, &store);
        let mut stale = LiveAll::default();
        stale.slots[0] = ferrite_core::msg::SlotLive {
            scanning: true, held: true, chan: 3, freq: mhz(146), squelch_open: true, ..Default::default()
        };
        while app.pop_cmd().is_some() {}
        crate::screens::home::step(&mut app, 1, false, &store);
        let cmds: std::vec::Vec<_> = core::iter::from_fn(|| app.pop_cmd()).collect();
        let close = cmds.iter().position(|c| *c == RadioCmd::Mute(1)).unwrap();
        let stop = cmds.iter().position(|c| *c == RadioCmd::Scan { slot: 0, on: false }).unwrap();
        let tune = cmds.iter().position(|c| *c == RadioCmd::TuneSlot { slot: 0, freq: mhz(146) }).unwrap();
        let open = cmds.iter().rposition(|c| *c == RadioCmd::Mute(0)).unwrap();
        assert!(close < stop && stop < tune && tune < open, "old candidate must be muted before retuning: {cmds:?}");
        assert_eq!(app.slots[0].ch.unwrap().num, 1, "step from the saved reference, not the heard candidate");
        app.scan_mask = 1; // late live snapshot, before Stop reaches RF
        super::sync(&mut app, &stale, &store);
        assert_eq!(app.manual_scans(), 0);
        assert_eq!(app.card_name(0, &stale, &store).as_bytes(), b"Zone 1");
        assert!(!app.display_slot(0, &stale).squelch_open);
        assert!(!app.status_bar(&stale, &Default::default()).scan);
        assert_eq!(app.status_bar(&stale, &Default::default()).watch, 6);
        assert_eq!(app.state(0, &stale).0, "watch");
        while app.pop_cmd().is_some() {}
        let mut ack = LiveAll::default();
        ack.slots[0].freq = mhz(146);
        app.now = 499;
        super::sync(&mut app, &ack, &store);
        assert!(app.zone_watch.slot().is_none());
        app.now = 500;
        super::sync(&mut app, &ack, &store);
        assert_eq!(app.zone_watch.slot(), Some(0));
    }

    #[test]
    fn confirmed_zone_hits_are_logged_on_home_and_hit_list_keeps_watch_running() {
        let (mut app, store) = fixture();
        sync(&mut app, &store);
        let mut live = LiveAll::default();
        live.slots[0] = ferrite_core::msg::SlotLive {
            scanning: true, held: true, chan: 4, freq: mhz(146), last_hit: mhz(146),
            hits: 1, rssi: -87, squelch_open: true, carrier: true, ..Default::default()
        };
        app.radio_tick(&live);
        app.radio_tick(&live);
        assert_eq!(app.radio.hits[0].what, mhz(146));
        assert_eq!(app.radio.hits[0].n, 1);
        assert!(crate::screens::scan::back_home(&mut app, &store, false));
        assert!(viewing_hits(&app));
        assert_eq!(blocked(&app, &store), None);
        assert_eq!(app.zone_watch.slot(), Some(0));
    }
}

#[cfg(test)]
mod flat_zone_regression {
    use super::*;
    use crate::chan::{channel, Table};
    use crate::slot::DEFAULT_CFG;
    use ferrite_core::{freq::mhz, msg::LiveAll};

    #[test]
    fn zone_only_does_not_add_a_reference_outside_the_zone() {
        let zones: [&[u8]; 2] = [b"Zone", b"Other"];
        let mut channels = [channel(0, 0, mhz(145), "Main", DEFAULT_CFG),
            channel(1, 0, mhz(146), "One", DEFAULT_CFG),
            channel(2, 0, mhz(147), "Two", DEFAULT_CFG)];
        let mut app = App::new(crate::tests::set(), crate::tests::alert());
        app.set_channel(0, 0, 0, &Table { zones: &zones, channels: &channels });
        app.set_watch(ONLY);
        channels[0].zone = 1;
        let store = Table { zones: &zones, channels: &channels };
        let mut live = LiveAll::default();
        live.slots[0].freq = mhz(145);
        sync(&mut app, &live, &store);
        assert_eq!(crate::chanscan::len(&app, 0, &store), 2);
        assert_eq!(candidate(&app, 0, 0, &store).unwrap().num, 1);
        assert_eq!(candidate(&app, 0, 1, &store).unwrap().num, 2);
        assert!(candidate(&app, 0, 2, &store).is_none());
        assert_eq!(app.slots[0].ch.unwrap().num, 0);
    }
}
