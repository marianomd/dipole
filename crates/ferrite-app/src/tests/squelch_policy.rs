use super::*;
use crate::screens::nav::Dest;
use crate::slot::Item;

fn channel() -> T {
    let mut t = T::new();
    let mut c = CHANNELS[0];
    c.cfg.squelch = 1;
    t.app.slots[0].ch = Some(c);
    t.app.slots[0].vfo_mode = false;
    t.app.slots[0].cfg.squelch = 6;
    t
}

#[test]
fn slot_sql_ignores_memory_overrides_in_fixed_receive_and_scans_by_default() {
    let mut t = channel();
    assert!(!t.app.set.channel_sql);
    for sql in [0, 1, 4, 9, crate::slot::SQ_GLOBAL] {
        let c = t.app.slots[0].ch.as_mut().unwrap();
        c.cfg.squelch = sql;
        let c = *c;
        assert_eq!(t.app.sq_level(0), 6);
        assert_eq!(crate::chanscan::profile(&t.app, 0, &c, false).squelch(), 6);
        assert_eq!(crate::chanscan::profile(&t.app, 0, &c, true).squelch(), 6);
    }
    t.app.set.channel_sql = true;
    t.app.slots[0].ch.as_mut().unwrap().cfg.squelch = 1;
    assert_eq!(t.app.sq_level(0), 1);
    assert_eq!(crate::chanscan::profile(&t.app, 0, &t.app.slots[0].ch.unwrap(), false).squelch(), 1);
}

#[test]
fn live_sql_and_undo_change_the_slot_without_rewriting_the_memory() {
    let mut t = channel();
    let memory = t.app.slots[0].ch;
    t.app.step_squelch(1);
    assert_eq!(t.app.sq_level(0), 7);
    assert_eq!(t.app.slots[0].ch, memory);
    assert!(t.app.pop_write().is_none());
    assert!(t.cmds().contains(&RadioCmd::SlotParam {slot:0,param:Param::Squelch,value:7}));
    t.app.undo_slot();
    assert_eq!(t.app.sq_level(0), 6);
    assert_eq!(t.app.slots[0].ch, memory);
}

#[test]
fn changing_the_menu_policy_resynchronizes_receive_and_running_scans() {
    let mut t = channel();
    t.app.scan_mask = 1;
    t.app.radio.refresh = 0;
    assert!(crate::screens::groups::change(&mut t.app, &[1, 6, 6], 1));
    assert!(t.app.set.channel_sql);
    assert_eq!(t.app.radio.refresh, 1);
    assert!(t.cmds().contains(&RadioCmd::SlotParam {slot:0,param:Param::Squelch,value:1}));
    assert!(crate::screens::groups::change(&mut t.app, &[1, 6, 6], -1));
    assert!(!t.app.set.channel_sql);
    assert!(t.cmds().contains(&RadioCmd::SlotParam {slot:0,param:Param::Squelch,value:6}));
}

#[test]
fn sql_editor_digits_back_and_default_use_the_effective_slot_level() {
    let mut t = channel();
    t.app.open(Dest::Value(Item::Squelch));
    t.tap(Key::Digit(0));
    assert_eq!(t.app.sq_level(0), 0);
    t.tap(Key::Exit);
    assert_eq!(t.app.sq_level(0), 0, "BACK keeps the live SQL choice");
    t.app.open(Dest::Value(Item::Squelch));
    t.tap(Key::Digit(9));
    assert_eq!(t.app.sq_level(0), 9);
    t.tap(Key::Hash);
    assert_eq!(t.app.sq_level(0), DEFAULT_CFG.squelch);
    assert_eq!(t.app.slots[0].ch.unwrap().cfg.squelch, 1);
    crate::screens::home::copy_to_vfo(&mut t.app);
    assert_eq!(t.app.sq_level(0), DEFAULT_CFG.squelch);
}
