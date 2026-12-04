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
