//! What redraws cost on the radio's bus and in its slow flash (DISP-29): bytes and address windows sent to the
//! panel, pixels written more than once, and how often a region's drawing code runs; and that painting each pixel
//! once ends in the same picture as clearing first (`lcd paint old`, TERM-40).

use super::*;
use crate::screens::nav::{Dest, ALL, MENU0};
use ferrite_ui::canvas::{draw_runs, set_single_pass};
use ferrite_ui::widgets as w;

/// The panel as the radio's bus sees it: pixels, address windows (CASET, RASET, RAMWR: 11 bytes), calls of any
/// kind, and the picture with each pixel's writes. A window with no pixels after it (the simulator's text-hint
/// pass) is not counted.
struct Probe {
    fb: FrameBuffer,
    windows: u64,
    px: u64,
    calls: u64,
    open: Option<i32>,
    /// The rows of the first windows that got pixels, in order.
    order: Vec<i32>,
    scrolls: Vec<i32>,
}

impl Probe {
    fn new() -> Self {
        Probe { fb: FrameBuffer::new(), windows: 0, px: 0, calls: 0, open: None, order: Vec::new(), scrolls: Vec::new() }
    }
    fn bytes(&self) -> u64 {
        2 * self.px + 11 * self.windows
    }
    /// A new frame's counts.
    fn reset(&mut self) {
        (self.windows, self.px, self.calls, self.open) = (0, 0, 0, None);
        self.order.clear();
        self.scrolls.clear();
        self.fb.writes.iter_mut().for_each(|w| *w = 0);
    }
    /// The most writes any pixel of rows y0..y1 got since [`Probe::reset`].
    fn most(&self, y0: i32, y1: i32) -> u16 {
        self.fb.writes[(y0 * 240) as usize..(y1 * 240) as usize].iter().copied().max().unwrap_or(0)
    }
    fn sent(&mut self, n: u64) {
        if let Some(y) = self.open.take() {
            self.windows += 1;
            self.order.push(y);
        }
        self.px += n;
    }
}

impl Panel for Probe {
    fn scroll_by(&mut self, top: i32, height: i32, rows: i32) -> bool {
        self.scrolls.push(rows);
        self.fb.scroll_by(top, height, rows)
    }
    fn window(&mut self, a: i32, b: i32, c: i32, d: i32) {
        self.calls += 1;
        self.open = Some(b);
        self.fb.window(a, b, c, d)
    }
    fn push(&mut self, c: u16, n: u32) {
        self.calls += 1;
        self.sent(n as u64);
        self.fb.push(c, n)
    }
    fn push_buf(&mut self, p: &[u16]) {
        self.calls += 1;
        self.sent(p.len() as u64);
        self.fb.push_buf(p)
    }
}

fn dev() -> Device {
    Device { clock_min: Some(600), gps: GpsState::Fix, battery_pct: 80, ..Default::default() }
}

#[test]
fn squelch_live_meter_never_erases_the_editor_heading_or_repaints_with_it() {
    let mut t = T::new();
    t.app.open(Dest::Value(crate::slot::Item::Squelch));
    let mut p = Probe::new();
    frame(&mut t, &mut p);
    t.live.slots[0].rssi_raw = -75;
    t.live.slots[0].squelch_open = true;
    frame(&mut t, &mut p);
    assert_eq!(p.most(48, 70), 0, "meter update touched Squelch heading");
    t.app.drawn.hash[crate::screens::shared::R_NOTE] = 0;
    frame(&mut t, &mut p);
    for y in 112..200 { for x in 14..226 {
        assert_eq!(p.fb.writes[y * 240 + x], 0, "heading update erased live meter/info at{x},{y}");
    } }
}

#[test]
fn squelch_shortcut_toast_is_not_erased_and_repainted_by_live_signal_updates() {
    let mut t = T::new();
    t.hold(Key::Digit(3));
    assert!(matches!(t.app.screen, Screen::Value(_)));
    assert!(t.app.toast.is_some_and(|toast| toast.center));
    let mut p = Probe::new();
    frame(&mut t, &mut p);
    for (rssi, open) in [(-103, true), (-97, false), (-85, true)] {
        t.live.slots[0].rssi_raw = rssi;
        t.live.slots[0].squelch_open = open;
        t.wait(100);
        frame(&mut t, &mut p);
        for y in 142..178 { for x in 28..212 {
            assert_eq!(p.fb.writes[y * 240 + x], 0, "live update repainted the shortcut toast at{x},{y}");
        } }
    }
    t.wait(crate::POPUP_MS + 100);
    frame(&mut t, &mut p);
    let mut fresh = FrameBuffer::new();
    t.app.redraw_all();
    t.app.render(&mut fresh, &t.live, &dev(), &store());
    assert!(p.fb.px == fresh.px, "expired toast left stale signal pixels behind");
}

#[test]
fn squelch_shortcut_toast_goes_away_when_the_knob_changes_the_level() {
    let mut t = T::new();
    t.hold(Key::Digit(3));
    let mut p = Probe::new();
    frame(&mut t, &mut p);
    let old = t.app.sq_level(0);
    t.knob(1);
    assert_eq!(t.app.sq_level(0), old + 1);
    assert!(t.app.toast.is_none(), "show the changed level without waiting for the shortcut toast");
    frame(&mut t, &mut p);
    let mut fresh = FrameBuffer::new();
    t.app.redraw_all();
    t.app.render(&mut fresh, &t.live, &dev(), &store());
    assert!(p.fb.px == fresh.px);
}

#[test]
fn ssb_loading_updates_leave_the_title_and_unchanged_progress_intact() {
    use ferrite_core::msg::ModeLive;
    let mut t = T::new();
    let mut device = dev();
    device.selftest.ssb_patch = true;
    t.app.radio.ssb_patch = true;
    t.app.set.hf.mode = crate::screens::hf::USB;
    t.app.open(Dest::HfMode);
    t.live.mode = ModeLive::Hf { freq: t.app.set.hf.freq, rssi: -127, snr: 0, si4732: true, loading: 0 };
    t.app.tick(1000, &t.live, &store());
    t.app.radio.hf_pick_at = 1000; // SIDE2's selector lifetime overlaps the patch upload.
    let mut panel = Probe::new();
    t.app.render(&mut panel, &t.live, &device, &store());
    assert!(t.app.ssb_startup_pending(&t.live));
    for pct in [0, 6, 6, 25, 50, 99] {
        let old = panel.fb.px.clone();
        if let ModeLive::Hf { ref mut loading, .. } = t.live.mode { *loading = pct; }
        panel.reset();
        t.app.render(&mut panel, &t.live, &device, &store());
        for y in 122..178 { for x in 9..231 {
            let progress = (170..224).contains(&x) && (128..144).contains(&y)
                || (16..224).contains(&x) && (154..162).contains(&y);
            if !progress {
                assert_eq!(panel.fb.writes[y * 240 + x], 0, "progress repainted static loading pixels at {x},{y}");
                assert_eq!(panel.fb.px[y * 240 + x], old[y * 240 + x]);
            }
        } }
        panel.reset();
        t.app.render(&mut panel, &t.live, &device, &store());
        assert_eq!(panel.bytes(), 0, "an unchanged percentage must not redraw the progress box");
    }
    if let ModeLive::Hf { ref mut loading, .. } = t.live.mode { *loading = 255; }
    assert!(!t.app.ssb_startup_pending(&t.live), "a completed load must not acknowledge a loading frame");
    t.wait(2000); // The temporary mode selector expires and the normal meter/strip returns.
    t.app.render(&mut panel, &t.live, &device, &store());
    let mut fresh = FrameBuffer::new();
    t.app.redraw_all();
    t.app.render(&mut fresh, &t.live, &device, &store());
    assert!(panel.fb.px == fresh.px, "completed loading left stale panel pixels");
    if let ModeLive::Hf { ref mut loading, .. } = t.live.mode { *loading = 50; }
    t.app.show_popup(b"Locked", b"Test overlay");
    assert!(t.app.ssb_startup_pending(&t.live), "a completed popup is also a safe startup frame");
    t.app.toast = None;
    if let Screen::Hf(ref mut hf) = t.app.screen { hf.menu = true; }
    assert!(!t.app.ssb_startup_pending(&t.live));
    t.app.go_home();
    assert!(!t.app.ssb_startup_pending(&t.live));
}

#[test]
fn hf_shortcut_popup_completes_the_ssb_startup_frame_and_stays_still_during_upload() {
    use ferrite_core::msg::ModeLive;
    for mode in 3..=5 { // USB, LSB, CW
        let mut t = T::new();
        let mut device = dev();
        device.selftest.ssb_patch = true;
        t.app.radio.ssb_patch = true;
        t.app.set.hf.mode = mode;
        t.app.lp_shortcuts[8] = crate::screens::shortcut::binding_code(&[3, 3]);
        t.hold(Key::Digit(8));
        assert!(matches!(t.app.screen, Screen::Hf(_)));
        assert!(t.app.toast.is_some_and(|toast| toast.center && toast.head.as_bytes() == b"HF mode"));
        t.live.mode = ModeLive::Hf { freq: t.app.set.hf.freq, rssi: -127, snr: 0, si4732: true, loading: 0 };
        let mut panel = Probe::new();
        t.app.render(&mut panel, &t.live, &device, &store());
        assert!(t.app.ssb_startup_pending(&t.live), "the popup must not force the uploader to time out");
        for pct in [1, 25, 50, 99] {
            let before = panel.fb.px.clone();
            if let ModeLive::Hf { ref mut loading, .. } = t.live.mode { *loading = pct; }
            panel.reset();
            t.app.render(&mut panel, &t.live, &device, &store());
            assert_eq!(panel.bytes(), 0, "upload progress must leave the shortcut popup intact");
            assert!(before == panel.fb.px);
        }
        if let ModeLive::Hf { ref mut loading, .. } = t.live.mode { *loading = 255; }
        assert!(!t.app.ssb_startup_pending(&t.live));
        t.wait(crate::POPUP_MS + 100);
        t.app.render(&mut panel, &t.live, &device, &store());
        let mut fresh = FrameBuffer::new();
        t.app.redraw_all();
        t.app.render(&mut fresh, &t.live, &device, &store());
        assert!(panel.fb.px == fresh.px, "the expired popup must reveal a complete HF frame");
    }
}

/// Home with A receiving, drawn once whole.
fn home() -> (T, Probe) {
    let mut t = T::new();
    t.live.slots[0] = SlotLive { freq: t.freq(), squelch_open: true, carrier: true, rssi: -100, ..Default::default() };
    let mut p = Probe::new();
    t.app.render(&mut p, &t.live, &dev(), &store());
    (t, p)
}

/// One frame into `p`, counted afresh; returns how many times a region's drawing ran.
fn frame(t: &mut T, p: &mut Probe) -> u32 {
    p.reset();
    let runs = draw_runs();
    t.app.render(p, &t.live, &dev(), &store());
    draw_runs() - runs
}

/// DISP-29: a frame where nothing changed sends nothing and asks nothing of the panel, and runs no region's drawing.
#[test]
fn a_still_home_frame_costs_nothing() {
    let (mut t, mut p) = home();
    for _ in 0..3 {
        t.wait(100);
        let runs = frame(&mut t, &mut p);
        assert_eq!((p.bytes(), p.windows, p.calls, runs), (0, 0, 0, 0), "nothing changed, nothing drawn");
    }
}

#[test]
fn hf_station_scroll_moves_lcd_rows_and_matches_a_fresh_repaint() {
    let mut t = T::new();
    let cat = ferrite_core::hf_stations::Catalogue::open().unwrap();
    t.app.set.hf.freq = cat.entry(0).unwrap().freq - 1;
    t.open(Dest::HfStations);
    t.tap(Key::Star); t.wait(25_000); // finish the All + receiver-mode filter
    t.knob(1); // tune the first visible entry before checking incremental scroll
    let mut p = Probe::new();
    frame(&mut t, &mut p);
    t.knob(4); frame(&mut t, &mut p);
    assert!(p.scrolls.is_empty(), "selection inside the page does not move its pixels");
    t.knob(1); frame(&mut t, &mut p);
    assert_eq!(p.scrolls, [-27], "one newly exposed bottom row uses LCD scroll");
    assert_eq!(p.most(118, 118 + 3 * 27), 0, "retained unselected rows are not sent again");
    assert_eq!(p.most(20, 41), 0, "header stays fixed");
    assert_eq!(p.most(300, 320), 0, "hints stay fixed");
    let picture = p.fb.px.clone();
    t.app.redraw_all(); frame(&mut t, &mut p);
    assert_eq!(p.fb.px, picture, "shifted page is pixel-identical to a clean repaint");
    t.knob(-5); frame(&mut t, &mut p);
    assert_eq!(p.scrolls, [27], "previous top row scrolls back down");
    let picture = p.fb.px.clone();
    t.app.redraw_all(); frame(&mut t, &mut p);
    assert_eq!(p.fb.px, picture);
    for d in [-1, 1] {
        t.knob(d); frame(&mut t, &mut p);
        assert!(p.scrolls.is_empty(), "list wrap has no overlapping rows to move");
        let picture = p.fb.px.clone();
        t.app.redraw_all(); frame(&mut t, &mut p);
        assert_eq!(p.fb.px, picture);
    }
}

#[test]
fn hf_signal_history_refreshes_without_repainting_station_rows_or_retuning() {
    let mut t = T::new();
    t.open(Dest::HfStations);
    t.tap(Key::Star); // keep real station rows visible without a clock
    t.live.mode = ferrite_core::msg::ModeLive::Hf { freq: t.app.set.hf.freq, rssi: -85, snr: 12, si4732: true, loading: 255 };
    t.wait(200);
    let mut p = Probe::new();
    frame(&mut t, &mut p);
    t.cmds();
    t.wait(200);
    frame(&mut t, &mut p);
    assert!(p.most(43, 81) > 0, "the RF history advances");
    assert_eq!(p.most(118, 253), 0, "RF updates leave the station list alone");
    assert!(!t.cmds().iter().any(|c| matches!(c, ferrite_core::msg::RadioCmd::Hf { .. })), "signal history must not retune");
}

#[test]
fn scope_pan_keeps_overlapping_signals_without_a_blank_graph_frame() {
    use ferrite_core::msg::{ModeLive,SCOPE_BARS};
    let mut t = T::new();
    t.open(Dest::BandScope);
    let centre = t.app.radio.centre;
    let mut bars = [0;SCOPE_BARS];
    bars[..60].fill(40);
    bars[40]=70;
    t.live.mode=ModeLive::Scope { centre,bars,n:60,sweeps:3,listen:0,open:false };
    t.wait(100);
    let mut p=Probe::new();
    frame(&mut t,&mut p);
    t.knob(1);
    p.fb.begin_pass();
    frame(&mut t,&mut p);
    let pass=p.fb.end_pass(false);
    assert_eq!(pass.flicker,0,"pan must send final pixels, never blank then draw");
    assert!(p.most(42,122)<=1,"the spectrum was erased before being drawn");
    let mut expected=bars;
    expected.copy_within(1..60,0);
    expected[59]=0;
    let live=LiveAll { mode:ModeLive::Scope { centre:centre+2500,bars:expected,n:60,sweeps:3,listen:0,open:false },..t.live };
    let mut reference=FrameBuffer::new();
    t.app.redraw_all();
    t.app.render(&mut reference,&live,&dev(),&store());
    assert_eq!(&p.fb.px[42*240..122*240],&reference.px[42*240..122*240],"cached peak should move left by one bar before RF acknowledgement");
}

#[test]
fn waterfall_scroll_sends_one_row_and_never_resends_history_pixels() {
    use ferrite_core::msg::ModeLive;
    let mut t=T::new();t.open(Dest::BandScope);
    let centre=t.app.radio.centre;
    let mut bars=[40;ferrite_core::msg::SCOPE_BARS];bars[20]=70;
    t.live.mode=ModeLive::Scope { centre,bars,n:60,sweeps:1,listen:0,open:false };
    let mut p=Probe::new();frame(&mut t,&mut p);
    t.live.mode=ModeLive::Scope { centre,bars,n:60,sweeps:2,listen:0,open:false };
    frame(&mut t,&mut p);
    assert_eq!(p.most(147,222),0,"history moves in LCD memory, never over the pixel bus");
    assert_eq!(p.px,240*3,"only the new top row's 720 pixels");
    assert!(p.bytes()<2200,"a scrolling waterfall must remain as cheap as one row: {}",p.bytes());
}

/// The S-meter's held peak costs the panel next to nothing, watch and single layouts: while it's held and while the
/// meter is still, frames send nothing; letting it go is one frame, one segment; a closed squelch's still meter
/// takes no peak and sends nothing afterwards (the closed meter is empty, SQL-12.4); a running scan marks none.
#[test]
fn a_held_peak_costs_one_segment_to_let_go() {
    for layout in [0, 1] {
        let (mut t, mut p) = home();
        t.app.set_layout(layout);
        t.wait(300); // settled on A's signal
        frame(&mut t, &mut p);
        let step = |t: &mut T, p: &mut Probe| {
            t.wait(100);
            frame(t, p);
            p.bytes()
        };
        t.live.slots[0].rssi = -73;
        assert!(step(&mut t, &mut p) > 0, "layout {layout}: the bar up");
        t.live.slots[0].rssi = -100;
        assert!(step(&mut t, &mut p) > 0, "layout {layout}: the bar down, the peak marked");
        let costs: Vec<u64> = (0..30).map(|_| step(&mut t, &mut p)).collect();
        let drawn: Vec<_> = costs.iter().enumerate().filter(|(_, &b)| b > 0).collect();
        assert_eq!(drawn.len(), 1, "layout {layout}: one frame lets the peak go: {costs:?}");
        let (at, &bytes) = drawn[0];
        assert!((17..=19).contains(&at), "layout {layout}: about 2 s after the peak: frame {at}");
        assert!(bytes <= 2 * 64 + 4 * 11, "layout {layout}: one 8 x 8 segment: {bytes} bytes");
        // closed: the meter falls to the clamped level once, then the still meter sends nothing and holds no peak
        (t.live.slots[0].squelch_open, t.live.slots[0].carrier, t.live.slots[0].rssi) = (false, false, -121);
        step(&mut t, &mut p);
        t.wait(2_100);
        frame(&mut t, &mut p);
        for _ in 0..30 {
            assert_eq!(step(&mut t, &mut p), 0, "layout {layout}: a closed, still meter sends nothing");
        }
        // a running scan: a new position each frame, open and strong on every other one, never a peak marked
        t.live.slots[0] = SlotLive { freq: t.freq(), squelch_open: true, scanning: true, chan: 1, rssi: -73, ..Default::default() };
        for k in 2..20u16 {
            t.live.slots[0].rssi = if k % 2 == 0 { -73 } else { -100 };
            (t.live.slots[0].chan, t.live.slots[0].freq) = (k, t.freq() + 2_500 * k as u32);
            step(&mut t, &mut p);
            let a = t.app.active() as usize;
            assert_eq!(t.app.drawn.meter[a].map_or(0, |m| m.2), 0, "layout {layout}: no peak on a running scan");
        }
    }
}

/// DISP-29: SLOT draws the new large card first, runs each card's drawing once (not once per band), writes each
/// pixel at most once, and ends in the same picture as before (each card drawn once per band, `lcd paint old`).
#[test]
fn slot_draws_the_large_card_first_and_once() {
    set_single_pass(false);
    let (mut old, mut po) = home();
    set_single_pass(true);
    let (mut new, mut pn) = home();
    for _ in 0..3 {
        new.tap(Key::Slot);
        let runs = frame(&mut new, &mut pn);
        let a = new.app.active();
        let (y, h) = crate::screens::home::card(a, a);
        assert!((y..y + h).contains(&pn.order[0]), "the large card first: rows {:?}", &pn.order[..4]);
        assert!(runs <= 4, "each card's drawing once (and the hint bar's): {runs}");
        assert!(pn.most(21, 300) <= 1, "a pixel written twice");
        set_single_pass(false);
        old.tap(Key::Slot);
        let old_runs = frame(&mut old, &mut po);
        set_single_pass(true);
        assert!(old_runs > 30, "before: once per band ({old_runs})");
        assert!(po.fb.px == pn.fb.px, "the same picture");
        assert!(pn.bytes() <= po.bytes() + 100, "no more bytes: {} vs {}", pn.bytes(), po.bytes());
    }
}

/// DISP-29: a new screen (every destination, home, and the panel woken) no longer clears its content area before
/// painting it: each pixel gets the writes it got before, less the clear's where the content paints it whole (the
/// background alone where nothing does), never more, and the picture is the one clearing first gives (`lcd paint old`).
/// A screen whose drawing doesn't fit the recording clears first as before, write for write.
#[test]
fn new_screens_drop_the_clear() {
    let dests: Vec<Dest> = ALL.into_iter().chain(MENU0.map(|(_, d)| d)).collect();
    let (mut fresh, mut saved) = (0, 0u64);
    for dest in &dests {
        let mut runs: Vec<(Vec<u16>, Vec<u16>, u64)> = Vec::new();
        for single in [true, false] {
            set_single_pass(single);
            let (mut t, mut p) = home();
            t.hold(Key::Exit);
            frame(&mut t, &mut p);
            t.app.open(*dest);
            t.wait(100);
            frame(&mut t, &mut p);
            runs.push((p.fb.px.clone(), p.fb.writes.clone(), p.bytes()));
        }
        set_single_pass(true);
        let (new, old) = (&runs[0], &runs[1]);
        assert!(new.0 == old.0, "{dest:?}: not the picture clearing first gives");
        let area = (w::SBAR_H * 240) as usize..(w::HINT_Y * 240) as usize;
        // each pixel: as before, or one write fewer (never none); outside the content area as before
        assert!(new.1.iter().zip(&old.1).all(|(&n, &o)| n <= o && n >= o.saturating_sub(1).max(1).min(o)), "{dest:?}: writes");
        assert!(new.1[..area.start] == old.1[..area.start] && new.1[area.end..] == old.1[area.end..], "{dest:?}: outside");
        // without the clear, most of the area has one write fewer (outlines and rounded corners keep a background)
        let fewer = area.clone().filter(|&i| new.1[i] < old.1[i]).count();
        fresh += (fewer > area.len() / 2) as u32;
        // a screen too big to record (SSTV's picture, 240 x 192 pushed row by row) may spend a few bytes more on its
        // windows; its writes are checked above
        assert!(new.2 <= old.2 + 64, "{dest:?}: {} bytes vs {}", new.2, old.2);
        saved += old.2.saturating_sub(new.2);
    }
    // the few screens too big to record clear first, as before
    assert!(fresh as usize >= dests.len() * 9 / 10, "{fresh} of {} screens without the clear", dests.len());
    assert!(saved / dests.len() as u64 > 50_000, "{} bytes saved a screen", saved / dests.len() as u64);
    // the panel woken, and home itself
    let (mut t, mut p) = home();
    for _ in 0..2 {
        t.app.redraw_all();
        frame(&mut t, &mut p);
        assert!(p.most(0, 320) <= 1, "woken: a pixel of home written twice");
        t.tap(Key::Menu);
        frame(&mut t, &mut p);
        t.tap(Key::Exit);
        frame(&mut t, &mut p);
        assert!(p.most(w::SBAR_H, w::HINT_Y) <= 1, "home again: a pixel written twice");
    }
}

/// The numbers for the record (DISP-29): `cargo test -p ferrite-app --release --lib redraw_cost_report --
/// --ignored --nocapture`. Bytes and windows a frame, region drawing runs, host time as a rough CPU proxy.
#[test]
#[ignore]
fn redraw_cost_report() {
    for single in [false, true] {
        set_single_pass(single);
        std::println!("--- {}", if single { "new: each pixel once" } else { "old: clear, then paint" });
        let (mut t, mut p) = home();
        let say = |what: &str, p: &Probe, runs: u32, ns: u128| {
            std::println!("{what}: {} B, {} windows, {} region runs, {} us host", p.bytes(), p.windows, runs, ns / 1000);
        };
        let t0 = std::time::Instant::now();
        let runs = frame(&mut t, &mut p);
        say("still home frame", &p, runs, t0.elapsed().as_nanos());
        t.tap(Key::Slot);
        let t0 = std::time::Instant::now();
        let runs = frame(&mut t, &mut p);
        say("SLOT", &p, runs, t0.elapsed().as_nanos());
        t.tap(Key::Menu);
        let t0 = std::time::Instant::now();
        let runs = frame(&mut t, &mut p);
        say(&std::format!("open {}", t.app.screen().name()), &p, runs, t0.elapsed().as_nanos());
        t.tap(Key::Exit);
        let t0 = std::time::Instant::now();
        let runs = frame(&mut t, &mut p);
        say("back to home", &p, runs, t0.elapsed().as_nanos());
        t.app.redraw_all();
        let t0 = std::time::Instant::now();
        let runs = frame(&mut t, &mut p);
        say("panel woken", &p, runs, t0.elapsed().as_nanos());
        // a scan on home: SIDE2 starts it (the scan screen), BACK to home, then steps
        t.tap(Key::Side(2));
        frame(&mut t, &mut p);
        t.tap(Key::Exit);
        let base = t.freq();
        for i in 0..3u32 {
            t.live.slots[0] = SlotLive { freq: base + i * 2_500, scanning: true, rssi: -121, ..Default::default() };
            t.wait(100);
            let t0 = std::time::Instant::now();
            let runs = frame(&mut t, &mut p);
            say(&std::format!("scan step {i} on {}", t.app.screen().name()), &p, runs, t0.elapsed().as_nanos());
        }
    }
    set_single_pass(true);
}
