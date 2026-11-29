//! Persistent scan exclusions must follow the channel shown on Home and survive later channel edits.

mod common;

use common::Radio;
use ferrite_app::chan::ChannelStore;
use ferrite_core::msg::RadioCmd;
use ferrite_sim::simcore::Stored;

fn prepare() -> Radio {
    let mut r = Radio::new();
    r.sim.radio_mut().cmd(RadioCmd::Scan { slot: 2, on: false });
    r.sim.radio_mut().quiet = true;
    r.sim.app_mut().set_watch(0);
    r.wait(100);
    r
}

fn term(r: &mut Radio, line: &str) {
    r.sim.term_feed(b"\x1b"); r.wait(200);
    r.sim.term_feed(format!("\r{line}\r").as_bytes()); r.wait(400);
    r.home();
}

#[test]
fn browser_unskip_is_not_undone_by_the_next_channel_edit() {
    let mut r = prepare();
    term(&mut r, ":ch 1 skip");
    r.run("press VM; type 1; press OK; wait 500ms");
    assert!(r.sim.app().slot(0).ch.unwrap().skip());
    r.run("menu 0 2 1; press OK; press OK; knob 5; press OK; home; wait 1s");
    assert!(!r.sim.store().get(0).unwrap().skip(), "browser did not save Skip Off");
    // Edit a different field through the real channel editor, which saves the complete channel.
    r.run("hold SLOT; press DOWN; press DOWN; press DOWN; knob 1; home; wait 1s");
    assert!(!r.sim.store().get(0).unwrap().skip(), "a stale slot copy restored Skip during a later channel edit");
    assert!(!r.sim.app().slot(0).ch.unwrap().skip());
}

#[test]
fn assigned_toggle_is_read_only_until_used_and_survives_reboot() {
    let mut r = prepare();
    r.run("press VM; type 1; press OK; wait 500ms");
    let original = r.sim.store().get(0).unwrap();
    r.run("menu 0 9 1 3; press 8; press RIGHT; press 1; press 6; press 7; home");
    assert_eq!(r.sim.store().get(0), Some(original), "picking an action must not execute it");
    for layout in 0..3 {
        r.sim.app_mut().settings_mut().layout = layout;
        r.wait(100);
        r.run("hold 8; wait 1s");
        assert!(r.sim.store().get(0).unwrap().skip());
        r.expect_text("SKIP");
        r.run("hold 8; wait 1s");
        assert_eq!(r.sim.store().get(0), Some(original));
    }
    r.run("hold 8; wait 2500ms");
    let image = r.sim.flash_image();
    drop(r);
    let mut r = Radio::with(Stored::Image(image));
    assert!(r.sim.store().get(0).unwrap().skip());
    r.run("hold 8; wait 1s");
    assert_eq!(r.sim.store().get(0), Some(original), "the saved binding must also unskip after reboot");
}
