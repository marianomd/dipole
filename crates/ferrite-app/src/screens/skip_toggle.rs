//! A menu action, also assignable to a long press, for the displayed receive context.

use crate::chan::ChannelStore;
use crate::App;
use ferrite_core::msg::RadioCmd;

pub(crate) fn run(app: &mut App, store: &impl ChannelStore) {
    let slot = app.active;
    if app.chan_only_refuse() || app.aprs_refuse(slot) { return; }
    let scanning = app.scan_mask & 1 << slot != 0;
    let zone = crate::zonewatch::is_slot(app, slot);
    let hit = app.scan_hit[slot as usize];
    if scanning && !zone && (!app.slot(slot).on_channel() || app.range_scan.is_some_and(|r| r.0 == slot)) {
        if hit == 0 { return app.show_toast(b"Skip", b"wait for a hit", false); }
        if app.range_scan.is_some_and(|r| r.0 == slot) {
            super::scan::lasting_skip(app, slot, store);
        } else {
            super::scan::skip(app, slot);
        }
        return;
    }
    let channel = if scanning && hit != 0 {
        app.zone_watch_hit[slot as usize].checked_sub(1)
            .and_then(|pos| crate::chanscan::at(app, slot, pos, store))
    } else if zone || !scanning {
        app.slot(slot).ch.filter(|_| app.slot(slot).on_channel())
    } else { None };
    let Some(mut channel) = channel else {
        return app.show_toast(b"Skip toggle", b"channel only", false);
    };
    let skipped = !channel.skip();
    channel.set_scan(u8::from(skipped));
    app.put_channel(channel);
    if scanning && hit != 0 && skipped {
        if zone { crate::zonewatch::skip_hit(app); }
        app.out.push(RadioCmd::ScanSkip { slot });
    }
    app.go_home();
    let frequency = crate::slot::mhz3(channel.rx);
    let name = if channel.name().is_empty() { frequency.as_bytes() } else { channel.name() };
    app.show_toast(if skipped { b"Skip ON" } else { b"Skip OFF" }, name, false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chan::{channel, ChanWrite, Table, FLAG_PRIORITY, FLAG_RX_ONLY, FLAG_SKIP};
    use crate::slot::DEFAULT_CFG;
    use ferrite_core::freq::mhz;
    use ferrite_core::msg::LiveAll;

    #[test]
    fn zone_hit_uses_its_exact_memory_position_without_changing_the_reference_or_watch() {
        let channels = [
            channel(0, 0, mhz(145), "Reference", DEFAULT_CFG),
            channel(1, 0, mhz(146), "First", DEFAULT_CFG),
            crate::chan::Channel { flags: FLAG_RX_ONLY | FLAG_PRIORITY,
                ..channel(2, 0, mhz(146), "Second", crate::slot::SlotCfg { rx_tone: 885, ..DEFAULT_CFG }) },
        ];
        let store = Table { zones: &[b"Test"], channels: &channels };
        for mode in [crate::zonewatch::MODE, crate::zonewatch::ONLY] {
            let mut app = App::new(crate::tests::set(), crate::tests::alert());
            app.set_channel(0, 0, 0, &store);
            app.set_watch(mode);
            while app.pop_cmd().is_some() {}
            let mut live = LiveAll::default(); live.slots[0].freq = mhz(145);
            crate::zonewatch::sync(&mut app, &live, &store);
            app.scan_mask = 1;
            app.scan_hit[0] = mhz(146);
            app.zone_watch_hit[0] = if mode == crate::zonewatch::MODE { 4 } else { 3 };
            let reference = app.slots;
            while app.pop_cmd().is_some() {}
            run(&mut app, &store);
            let write = app.pop_write();
            assert!(matches!(write, Some(ChanWrite::Put { ch, .. })
                if ch.num == 2 && ch.flags == FLAG_RX_ONLY | FLAG_SKIP && ch.cfg == channels[2].cfg),
                "write={write:?}, channel={:?}, toast={:?}, zone={}", app.slot(0).ch, app.toast.as_ref().map(|t| t.head.as_bytes()), crate::zonewatch::is_slot(&app, 0));
            assert_eq!(app.slots, reference);
            assert_eq!(app.watch(), mode);
            assert!(core::iter::from_fn(|| app.pop_cmd()).any(|c| c == RadioCmd::ScanSkip { slot: 0 }));
        }
    }

    #[test]
    fn background_zone_probe_does_not_replace_the_visible_channel_as_the_toggle_target() {
        let channels = [channel(0, 0, mhz(145), "Reference", DEFAULT_CFG), channel(1, 0, mhz(146), "Probe", DEFAULT_CFG)];
        let store = Table { zones: &[b"Test"], channels: &channels };
        let mut app = App::new(crate::tests::set(), crate::tests::alert());
        app.set_channel(0, 0, 0, &store); app.set_watch(crate::zonewatch::ONLY);
        while app.pop_cmd().is_some() {}
        let mut live = LiveAll::default(); live.slots[0].freq = mhz(145);
        crate::zonewatch::sync(&mut app, &live, &store);
        app.scan_mask = 1;
        while app.pop_cmd().is_some() {}
        run(&mut app, &store);
        let write = app.pop_write();
        assert!(matches!(write, Some(ChanWrite::Put { ch, .. }) if ch.num == 0 && ch.skip()),
            "write={write:?}, channel={:?}, toast={:?}, zone={}", app.slot(0).ch, app.toast.as_ref().map(|t| t.head.as_bytes()), crate::zonewatch::is_slot(&app, 0));
        assert_eq!(app.watch(), crate::zonewatch::ONLY);
        assert!(!core::iter::from_fn(|| app.pop_cmd()).any(|c| matches!(c, RadioCmd::ScanSkip { .. })));
    }
}
