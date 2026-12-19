//! The band scope (chapter 21): listening and its hints, the trigger (listen and log), the waterfall, the
//! trigger line, and the labels.

use super::*;
use crate::screens::scope::{self, Scope};
use ferrite_core::msg::{ModeLive, SCOPE_BARS};
use crate::settings::Settings;
use ferrite_ui::gfx::LINE;
use ferrite_ui::text::Buf;

fn open() -> T {
    let mut t = T::ready();
    t.open(Dest::BandScope);
    assert_eq!(t.name(), "Scope");
    t
}

fn sc(t: &T) -> Scope {
    match t.screen() {
        Screen::Scope(s) => s,
        s => panic!("not the scope: {}", s.name()),
    }
}

/// A sweep: noise at 40 with a peak of `peak` on bar `at`, sweep number `sweeps`.
fn sweep(t: &mut T, at: usize, peak: u8, sweeps: u8, open: bool) {
    let n = scope::bars_n(&t.app);
    let mut bars = [0u8; SCOPE_BARS];
    bars[..n].fill(40);
    bars[at] = peak;
    let c = t.app.radio.centre;
    t.live.mode = ModeLive::Scope { centre: c, bars, n: n as u8, sweeps, listen: 0, open };
    t.wait(100);
}

/// SCOPE-3, SCOPE-12: SIDE1 listens at the marker, SIDE2 at the strongest, each with its own hints; the box
/// says Listen and whether a signal is there; SIDE again, BACK, # or the knob go back to sweeping.
#[test]
fn listening() {
    let mut t = open();
    assert_eq!(t.screen().mockup(), Some("Scope.png"));
    sweep(&mut t, 5, 90, 1, false);
    t.tap(Key::Side(1));
    assert_eq!(sc(&t).listen, 1);
    t.reads("hints \"PTT\" \"Talk\" \"SIDE1\" \"Stop\" \"OK\" \"Go\"");
    t.shows("Listen");
    t.shows("Monitor \u{b7} PTT talks here");
    sweep(&mut t, 5, 90, 2, true);
    t.shows("Monitor \u{b7} PTT talks here");
    t.tap(Key::Hash); // centre on the strongest: listening stops
    assert_eq!(sc(&t).listen, 0);
    sweep(&mut t, 5, 90, 3, false);
    t.tap(Key::Side(2));
    assert_eq!(sc(&t).listen, 2);
    t.reads("hints \"PTT\" \"Talk\" \"SIDE2\" \"Stop\" \"OK\" \"Go\"");
    t.knob(1);
    assert_eq!(sc(&t).listen, 0, "the knob moves the centre and sweeps");
    t.tap(Key::Side(1));
    t.tap(Key::Exit);
    assert_eq!(sc(&t).listen, 0, "BACK stops listening first");
    assert_eq!(t.name(), "Scope");
}

/// SCOPE-3: a centre typed while listening stops the listening and sweeps there.
#[test]
fn recentre_while_listening() {
    let mut t = open();
    sweep(&mut t, 5, 90, 1, false);
    t.tap(Key::Side(1));
    t.cmds();
    let cur = sc(&t);
    let s = scope::recentre(&mut t.app, cur, ferrite_core::freq::mhz(146));
    assert!(matches!(s, Screen::Scope(x) if x.listen == 0));
    assert!(t.cmds().iter().any(|c| matches!(c, RadioCmd::ScopeListen { freq: 0, .. })), "listening off");
}

/// SCOPE-10: the trigger set to listen: three sweeps over the line listen to the peak (BACK stops, in the
/// hints); its squelch closing after it was heard sweeps again.
#[test]
fn trigger_listens() {
    let mut t = open();
    t.app.set.scope_trig = 1;
    t.hold(Key::Digit(2)); // the trigger line low
    for k in 1..=3 {
        sweep(&mut t, 7, 120, k, false);
    }
    assert_eq!(sc(&t).listen, 3, "{:?}", sc(&t));
    t.reads("hints \"PTT\" \"Talk\" \"BACK\" \"Stop\" \"OK\" \"Go\"");
    t.shows("60 bars \u{b7} 25k \u{b7} 10.0 ms \u{b7} Mon"); // the trigger named in the info line, all of it shown
    t.hides("Monitor");
    assert!(t.px(50, 162, ferrite_ui::gfx::RED) > 0, "the trigger line and the bar over it red");
    sweep(&mut t, 7, 120, 4, true);
    assert!(sc(&t).heard);
    sweep(&mut t, 7, 120, 5, false);
    assert_eq!(sc(&t).listen, 0, "it went quiet: sweeping again");
}

/// SCOPE-10: the trigger set to log says so in a toast.
#[test]
fn trigger_logs() {
    let mut t = open();
    t.app.set.scope_trig = 2;
    t.hold(Key::Digit(2));
    for k in 1..=3 {
        sweep(&mut t, 7, 120, k, false);
    }
    assert!(t.toast().starts_with("Over the line / "), "{}", t.toast());
    assert_eq!(sc(&t).listen, 0);
}

/// SCOPE-6.1, SCOPE-6.2: the waterfall is on by default and paints one row a sweep in the levels' colours.
#[test]
fn waterfall_rows() {
    let mut t = open();
    const { assert!(Settings::DEFAULT.scope_wf, "on by default") };
    t.app.set.scope_wf = true;
    sweep(&mut t, 3, 200, 1, false);
    assert!(t.px(144, 222, scope::heat(0)) > 0, "the noise's colour");
    assert!(t.px(144, 222, scope::heat(200)) > 0, "the peak's colour");
    sweep(&mut t, 3, 200, 2, false);
    let colours: std::collections::BTreeSet<u16> = (0..=40u8).map(scope::heat).collect();
    assert!(colours.len() >= 40, "navy through purple, blue, cyan, green, yellow, orange, red and white: {colours:?}");
}

#[test]
fn waterfall_newest_is_at_the_top_and_history_moves_down_without_black_markers() {
    for hf in [false,true] {
        let mut t = open();
        if hf { if let Screen::Scope(mut s)=t.app.screen { s.hf=true; t.app.screen=Screen::Scope(s); } }
        let n=scope::bars_n(&t.app);
        sweep(&mut t,3,60,1,false);
        let first=t.fb.px[(144*240) as usize..(147*240) as usize].to_vec();
        sweep(&mut t,8,70,2,false);
        assert_eq!(&t.fb.px[(147*240) as usize..(150*240) as usize],first.as_slice(),"hf={hf}: previous row descends exactly three pixels");
        assert_eq!(t.fb.px[144*240+8*(240/n)],scope::heat(30));
        let top=t.fb.px[144*240..147*240].to_vec();
        t.wait(100); // repeated renders of the same sweep must not duplicate it
        assert_eq!(&t.fb.px[144*240..147*240],top.as_slice());
        for k in 3..=30 { sweep(&mut t,8,70,k,false); }
        assert_eq!(t.px(144,222,scope::heat(0))+t.px(144,222,scope::heat(30)),240*78);
        assert_eq!(t.px(222,224,scope::heat(0)),0);
    }
}

#[test]
fn panning_keeps_old_waterfall_rows_and_only_new_rows_show_the_shifted_signal() {
    for hf in [false,true] {
        let mut t=open();
        if let Screen::Scope(mut s)=t.app.screen { s.hf=hf;t.app.screen=Screen::Scope(s); }
        if hf {t.app.radio.centre=710_000;t.app.set.hf.freq=710_000;}
        sweep(&mut t,10,70,1,false);sweep(&mut t,10,70,2,false);
        let n=scope::bars_n(&t.app);
        let history=t.fb.px[144*240..222*240].to_vec();
        let centre=t.app.radio.centre;
        let step=scope::step_of(&t.app);
        t.knob(1);
        assert_eq!(t.app.radio.centre,centre+step as u32);
        assert_eq!(&t.fb.px[144*240..222*240],history.as_slice(),"hf={hf}: a pan must neither erase nor shift historical rows");
        sweep(&mut t,9,70,3,false);
        assert_eq!(&t.fb.px[147*240..222*240],&history[..75*240]);
        assert_eq!(t.fb.px[144*240+9*(240/n)],scope::heat(30));
        assert_eq!(t.fb.px[147*240+10*(240/n)],scope::heat(30));
        // A different point spacing changes the meaning of every column and starts fresh history.
        if hf {t.app.hf_scope_cfg.step*=2;} else {t.app.set.scope_step=(t.app.set.scope_step+1)%crate::slot::STEPS.len() as u8;}
        sweep(&mut t,9,70,4,false);
        assert_eq!(t.px(147,222,scope::heat(30)),0,"incompatible geometry must still clear old history");
    }
}

#[test]
fn newly_exposed_scope_columns_use_the_theme_background_until_measured() {
    for hf in [false,true] {for direction in [-1,1] {
        let mut t=open();
        if let Screen::Scope(mut s)=t.app.screen {s.hf=hf;t.app.screen=Screen::Scope(s);}
        if hf {t.app.radio.centre=710_000;t.app.set.hf.freq=710_000;}
        sweep(&mut t,10,70,1,false);
        let n=scope::bars_n(&t.app);
        let bw=240/n;
        t.knob(direction);
        let edge=if direction>0 {n-1}else{0};
        for y in 50..122 {for x in edge*bw..(edge+1)*bw {
            assert_eq!(t.fb.px[y*240+x],ferrite_ui::theme::map_bg(ferrite_ui::gfx::BG),"hf={hf}, direction={direction}, at {x},{y}");
        }}
        sweep(&mut t,edge,65,2,false);
        assert_ne!(t.fb.px[121*240+edge*bw],ferrite_ui::theme::map_bg(ferrite_ui::gfx::BG),"a received measurement must replace the empty column");
    }}
}

#[test]
fn waterfall_readback_is_bounded_and_matches_the_visible_row_for_every_scope_width() {
    for hf in [false,true] { for (index,n) in [30,60,120].into_iter().enumerate() {
        let mut t=open();
        t.app.set.scope_bars=index as u8;
        t.app.set.theme=4;t.app.set.theme_color=255;
        t.app.hf_scope_cfg.bars=n;
        if let Screen::Scope(mut s)=t.app.screen { s.hf=hf; t.app.screen=Screen::Scope(s); }
        sweep(&mut t,3,60,255,false);
        let mut colours=Vec::new();
        for i in 0..200 {
            let mut line=crate::term::cmd::Line::new();
            if !crate::uistate::line_all(&mut t.app,&t.s,&t.dev,&t.live,true,i,&mut line) { break; }
            let text=std::str::from_utf8(line.as_bytes()).unwrap();
            if text.starts_with("scopewf ") {
                assert!(text.len()<=ferrite_core::liveview::LINE_ROOM,"readback must fit both UI replies and compact events: {text}");
                let data=text.split(" data=c").nth(1).unwrap();
                for c in data.as_bytes().chunks(4) { colours.push(u16::from_str_radix(std::str::from_utf8(c).unwrap(),16).unwrap()); }
            }
        }
        assert_eq!(colours.len(),n as usize,"hf={hf}, n={n}: include chunks even in text-only readback");
        for (i,c) in colours.into_iter().enumerate() { assert_eq!(c,t.fb.px[144*240+i*(240/n as usize)]); }
    } }
}

/// SCOPE-6.1: with the waterfall on the graph stands on y 122 and the waterfall has 26 rows of 3 px (144..222);
/// off, the graph is full height (base 162) and the band is cleared; on again, the shorter graph comes back.
/// The trigger line counts on the full graph either way (SCOPE-10).
#[test]
fn waterfall_layout() {
    let mut t = open();
    let line = |t: &T, y: i32| t.px(y, y + 1, LINE);
    t.app.set.scope_wf = true;
    for k in 1..=27 {
        sweep(&mut t, 3, 200, k, false);
    }
    assert!(line(&t, 122) >= 200, "the graph's base line at 122");
    assert!(t.px(216, 219, scope::heat(0)) > 0, "row 26 (the last) painted");
    assert!(t.px(219, 222, scope::heat(0)) > 0 || t.px(144, 147, scope::heat(0)) > 0, "history reaches the bottom");
    assert_eq!(t.px(222, 224, scope::heat(0)), 0, "nothing under the 26th row");
    t.app.set.scope_wf = false;
    sweep(&mut t, 3, 200, 28, false);
    assert!(line(&t, 162) >= 200, "off: the full graph's base at 162");
    assert_eq!(line(&t, 122), 0, "the short graph's base cleared");
    assert_eq!(t.px(166, 224, scope::heat(0)), 0, "the waterfall's band cleared");
    t.app.set.scope_wf = true;
    sweep(&mut t, 3, 200, 29, false);
    assert!(line(&t, 122) >= 200, "on again: base at 122");
    assert_eq!(line(&t, 162), 0, "the full graph's base cleared");
}

/// SCOPE-2: the step label, short: hundreds of kHz in M, fractions kept.
#[test]
fn step_labels() {
    let mut b = Buf::<40>::new();
    for (f, want) in [(140_000u32, "1.4M"), (100_000, "1M"), (1_250, "12.5k"), (80_000, "800k"), (125, "1.25k")] {
        b.clear();
        scope::khz(f, &mut b);
        assert_eq!(b.as_bytes(), want.as_bytes(), "{f}");
    }
}

/// The scope with the scale set by hand to lo..hi (levels, dBm + 160).
fn manual(t: &mut T, lo: u8, hi: u8) {
    let s = sc(t);
    t.app.screen = Screen::Scope(Scope { lo, hi, ..s });
}

fn scale(t: &T) -> String {
    let u = t.ui();
    let l = u.lines().find(|l| l.starts_with("scope centre=")).unwrap_or("");
    let a = l.find("scale=\"").map(|i| i + 7).unwrap_or(0);
    String::from(l[a..].split('"').next().unwrap_or(""))
}

/// SCOPE-3, SCOPE-8, SCOPE-15: from autogain over noise at -120 dBm (-120/-64), each press from the one before:
/// up lowers the scale 5 dB (the signals rise), down raises it, 2 zooms in, 5 zooms out; the first of them is manual
/// gain (amber); 9 is autogain again (grey).
#[test]
fn gain_keys() {
    let mut t = open();
    sweep(&mut t, 5, 40, 1, false);
    assert_eq!(scale(&t), "-120/-64 dBm");
    t.reads("manual=0");
    t.shows("-120/-64 dBm");
    let amber_head = |t: &T| t.px(21, 39, ferrite_ui::gfx::AMBER);
    assert_eq!(amber_head(&t), 0, "autogain: grey");
    for (k, want) in [(Key::Up, "-125/-69"), (Key::Down, "-120/-64"), (Key::Down, "-115/-59"), (Key::Digit(2), "-110/-64"), (Key::Digit(5), "-115/-59"), (Key::Digit(5), "-120/-54")] {
        t.tap(k);
        assert_eq!(scale(&t), std::format!("{want} dBm"), "{k:?}");
        t.reads("manual=1");
    }
    t.shows("-120/-54 dBm");
    assert!(amber_head(&t) > 0, "manual gain: amber");
    sweep(&mut t, 5, 70, 2, false);
    assert_eq!(scale(&t), "-120/-54 dBm", "a sweep doesn't move a manual scale");
    t.tap(Key::Digit(9));
    assert_eq!(scale(&t), "-120/-64 dBm", "9: autogain again");
    t.reads("manual=0");
    assert_eq!(amber_head(&t), 0, "autogain: grey again");
}

/// SCOPE-8: before a sweep autogain reads "auto"; manual gain then starts from -120 dBm. Holding up repeats.
#[test]
fn gain_before_a_sweep_and_held() {
    let mut t = open();
    assert_eq!(scale(&t), "auto");
    t.shows("auto");
    t.tap(Key::Up);
    assert_eq!(scale(&t), "-125/-69 dBm");
    t.press(Key::Up, 1500);
    let s = sc(&t);
    assert!(s.lo < 30, "held: it repeats ({})", s.lo as i16 - 160);
    assert_eq!(s.hi - s.lo, 56, "the span kept");
}

/// SCOPE-8: the scale stays within -150 to +40 dBm and at least 10 dB wide: a zoom in past 10 dB does nothing, a
/// move at a limit stops there with the span kept, a zoom out stops at the limits.
#[test]
fn gain_limits() {
    let mut t = open();
    sweep(&mut t, 5, 40, 1, false);
    for _ in 0..60 {
        t.tap(Key::Down);
    }
    assert_eq!(scale(&t), "-16/40 dBm", "down to the top limit, the span kept");
    for _ in 0..60 {
        t.tap(Key::Up);
    }
    assert_eq!(scale(&t), "-150/-94 dBm", "up to the bottom limit, the span kept");
    for _ in 0..10 {
        t.tap(Key::Digit(2));
    }
    assert_eq!(scale(&t), "-130/-114 dBm", "zoomed in to 16 dB: one more would be 6");
    t.tap(Key::Up);
    t.tap(Key::Up);
    assert_eq!(scale(&t), "-140/-124 dBm");
    t.tap(Key::Up);
    t.tap(Key::Up);
    t.tap(Key::Up);
    assert_eq!(scale(&t), "-150/-134 dBm", "the span kept at the limit");
    manual(&mut t, 10, 30);
    t.tap(Key::Digit(2));
    assert_eq!(scale(&t), "-145/-135 dBm", "zoomed in to 10 dB");
    t.tap(Key::Digit(2));
    assert_eq!(scale(&t), "-145/-135 dBm", "no closer than 10 dB");
    for _ in 0..40 {
        t.tap(Key::Digit(5));
    }
    assert_eq!(scale(&t), "-150/40 dBm", "zoomed out to both limits");
}

/// SCOPE-8: manual gain isn't saved: it survives the centre's entry and coming back, and the scope opens in
/// autogain again.
#[test]
fn gain_not_saved() {
    let mut t = open();
    sweep(&mut t, 5, 40, 1, false);
    t.tap(Key::Up);
    t.tap(Key::Digit(0));
    assert!(matches!(t.screen(), Screen::Entry(_)), "{}", t.name());
    t.tap(Key::Exit);
    assert_eq!(t.name(), "Scope");
    assert_eq!(scale(&t), "-125/-69 dBm", "back from the entry: still by hand");
    t.app.go_home();
    t.open(Dest::BandScope);
    assert_eq!(sc(&t).lo, 0, "opened again: autogain");
}

/// SCOPE-8: on a manual scale a bar at max is the full graph, halfway half of it, min a pixel.
#[test]
fn bars_on_a_manual_scale() {
    let tallest = |t: &T| (50..122).find(|&y| t.px(y, y + 1, ferrite_ui::gfx::AMBER) > 0);
    let mut t = open();
    let mid = scope::bars_n(&t.app) / 2;
    manual(&mut t, 40, 80);
    for (k, (v, top)) in [(80u8, 50), (60, 122 - 36), (40, 121), (20, 121)].into_iter().enumerate() {
        sweep(&mut t, mid, v, k as u8 + 1, false);
        assert_eq!(tallest(&t), Some(top), "level {v} on 40..80 (the marker's bar)");
    }
}

/// SCOPE-6: each waterfall row is coloured on the scale in effect when its sweep came in: a peak 20 dB over the
/// noise reaches white on a 20 dB scale, a cooler colour on autogain's 56 dB.
#[test]
fn waterfall_follows_the_scale() {
    let mut t = open();
    sweep(&mut t, 3, 60, 1, false);
    let row = |t: &T, k: i32, c: u16| t.px(144 + 3 * k, 147 + 3 * k, c);
    let full = scope::heat_on_scale(60, 40, 60);
    assert_eq!(row(&t, 1, full), 0, "autogain: below full scale");
    manual(&mut t, 40, 60);
    sweep(&mut t, 3, 60, 2, false);
    let bw = 240 / scope::bars_n(&t.app);
    assert_eq!(row(&t, 0, full), bw * 3, "the new row reaches full scale");
    assert_eq!(row(&t, 1, full), 0, "the earlier row stays as it was");
}

/// SCOPE-8, SCOPE-10: the trigger line is judged on the scale showing: the same peak is over it in autogain and
/// under it on a wide manual scale.
#[test]
fn trigger_on_the_scale() {
    for (wide, listens) in [(false, true), (true, false)] {
        let mut t = open();
        t.app.set.scope_trig = 1;
        t.app.set.scope_line = 5;
        if wide {
            manual(&mut t, 40, 200);
        }
        for k in 1..=3 {
            sweep(&mut t, 7, 80, k, false);
        }
        assert_eq!(sc(&t).listen == 3, listens, "wide {wide}");
    }
}

/// SCOPE-3, SCOPE-9: 1 steps Bars, 3 steps Step (each wrapping; Step from 5 kHz), saved as the settings are, each
/// with a popup: listening stops, the marker goes back to the centre and the sweep starts again around the same
/// centre.
#[test]
fn bars_and_step_keys() {
    let mut t = open();
    sweep(&mut t, 5, 90, 1, false);
    t.tap(Key::Right);
    t.tap(Key::Side(1));
    assert_eq!(sc(&t).listen, 1);
    let c = t.app.radio.centre;
    t.cmds();
    t.tap(Key::Digit(1));
    assert_eq!(scope::bars_n(&t.app), 120);
    assert_eq!(t.toast(), "Bars / 120");
    assert_eq!((sc(&t).listen, sc(&t).marker), (0, 60), "listening stopped, the marker in the centre");
    let cmds = t.cmds();
    assert!(cmds.iter().any(|x| matches!(x, RadioCmd::ScopeListen { freq: 0, .. })), "{cmds:?}");
    assert!(cmds.contains(&RadioCmd::Sweep { centre: c, step: 2500, on: true }), "{cmds:?}");
    for want in [240, 30, 60] {
        t.tap(Key::Digit(1));
        assert_eq!(scope::bars_n(&t.app), want);
    }
    t.tap(Key::Right);
    t.tap(Key::Digit(3));
    assert_eq!((t.toast().as_str(), scope::step_of(&t.app), sc(&t).marker), ("Step / 50 kHz", 5000, 30));
    t.tap(Key::Digit(3));
    assert_eq!(t.toast(), "Step / 100 kHz");
    t.tap(Key::Digit(3));
    assert_eq!((t.toast().as_str(), scope::step_of(&t.app)), ("Step / 5 kHz", 500), "wraps to 5 kHz, nothing under it");
    assert!(t.cmds().contains(&RadioCmd::Sweep { centre: c, step: 500, on: true }));
    assert_eq!(t.app.set.scope_step as usize, scope::STEP_MIN, "saved");
}

/// SCOPE-9: a saved step under 5 kHz is 5 kHz on the scope; the scope's Step list starts at 5 kHz.
#[test]
fn no_step_under_5k() {
    let mut t = open();
    t.app.set.scope_step = 5; // 2.5 kHz
    assert_eq!(scope::step_of(&t.app), 500);
    t.tap(Key::Digit(3));
    assert_eq!(t.toast(), "Step / 6.25 kHz");
    let v = crate::screens::groups::all_values();
    let (_, steps) = v.iter().find(|(p, _)| *p == [3, 1, 2]).unwrap();
    assert_eq!(steps.first().map(|s| s.as_str()), Some("5 kHz"), "{steps:?}");
    assert_eq!(steps.len(), 8, "{steps:?}");
}

/// SCOPE-3: 0, 4, 6, 7 and 8 open the centre's entry with nothing typed.
#[test]
fn digits_open_an_empty_entry() {
    for d in [0, 4, 6, 7, 8] {
        let mut t = open();
        t.tap(Key::Digit(d));
        match t.screen() {
            Screen::Entry(e) => assert_eq!((e.to, e.n), (crate::screens::entry::EntryFor::ScopeCentre, 0), "{d}"),
            s => panic!("{d}: {}", s.name()),
        }
    }
}

/// SCOPE-2: the marker box gives the level in dBm, "- dBm" with no reading; listening, the level of the bar heard.
#[test]
fn marker_level_in_dbm() {
    let mut t = open();
    t.shows("- dBm");
    let mid = scope::bars_n(&t.app) / 2;
    sweep(&mut t, mid, 90, 1, false);
    t.shows("-70 dBm");
    t.tap(Key::Side(2)); // the strongest: the marker's bar here
    sweep(&mut t, mid, 100, 2, true);
    t.shows("-60 dBm");
}

#[test]
fn listener_takes_the_slot_mode_including_nam_and_cycles_all_four() {
    for mode in [0, 1, 2, 7] {
        let mut t = open();
        t.app.go_home();
        let cfg = crate::slot::SlotCfg { mode, ..*t.app.slot(0).cfg() };
        t.app.set_vfo_cfg(0, cfg);
        t.open(Dest::BandScope);
        t.cmds();
        t.tap(Key::Side(1));
        assert!(t.cmds().iter().any(|c| matches!(c, RadioCmd::ScopeListen { mode: m, freq, .. } if *m == mode && *freq != 0)));
        for _ in 0..4 { t.tap(Key::Star); }
        assert_eq!(sc(&t).mode, mode);
        assert_eq!(ferrite_core::msg::scope_rx(mode), (matches!(mode, 2 | 7), matches!(mode, 1 | 7)));
    }
}

/// SCOPE-2, SCOPE-15: the widest readouts fit (the cut-off check): the scale, the band name beside the centre, and
/// the marker box's level beside a four-digit frequency.
#[test]
fn readouts_fit() {
    for c in [ferrite_core::freq::mhz(136) + 97_500, ferrite_core::freq::mhz(1299) + 97_500, ferrite_core::freq::mhz(156) + 80_000] {
        let mut t = open();
        t.app.radio.centre = c;
        let n = scope::bars_n(&t.app);
        let mut bars = [0u8; SCOPE_BARS];
        bars[..n].fill(1);
        bars[n / 2] = 255;
        t.live.mode = ModeLive::Scope { centre: c, bars, n: n as u8, sweeps: 1, listen: 0, open: false };
        manual(&mut t, 10, 20);
        t.wait(100);
        t.shows("-150/-140 dBm");
        t.shows("95 dBm");
        bars[n / 2] = 1;
        t.live.mode = ModeLive::Scope { centre: c, bars, n: n as u8, sweeps: 2, listen: 0, open: false };
        t.wait(100);
        t.shows("-159 dBm");
    }
}
