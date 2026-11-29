//! Persistent scan exclusions must follow the channel shown on Home and survive later channel edits.

mod common;

use common::Radio;
use ferrite_app::chan::ChannelStore;
use ferrite_core::msg::RadioCmd;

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
