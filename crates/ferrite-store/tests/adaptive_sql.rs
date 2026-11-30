use ferrite_app::data::NoData;
use ferrite_app::persist::{Sink, SliceSource};
use ferrite_app::screens::alert::AlertInfo;
use ferrite_app::settings::Settings;
use ferrite_app::App;
use ferrite_core::adaptive_sql::Config;
use ferrite_core::layout::SETTINGS;
use ferrite_store::sim::SimFlash;
use ferrite_store::FlashStore;

fn app() -> App { App::new(Box::leak(Box::new(Settings::DEFAULT)), Box::leak(Box::new(AlertInfo::NONE))) }
struct Bytes(Vec<u8>);
impl Sink for Bytes { fn put(&mut self, b: &[u8]) { self.0.extend_from_slice(b); } }

#[test]
fn optional_policy_survives_power_cuts_without_writing_neighbouring_regions() {
    let store = FlashStore::mount(SimFlash::new(), NoData);
    let mut a = app();
    let old = Config::DEFAULT;
    let new = Config { profile: 1, margin_db: 8, learn_ms: 2000, ..old };
    assert!(store.save(&a));
    let before = store.into_parts().0;
    a.set_adaptive_sql_config(new);
    let store = FlashStore::mount(before.clone(), NoData);
    assert!(store.save(&a));
    let ops = store.into_parts().0.ops - before.ops;
    for cut in 0..=ops+1 {
        let mut flash = before.clone();
        flash.cut_at = Some(flash.ops + cut);
        let store = FlashStore::mount(flash, NoData);
        let _ = store.save(&a);
        let mut flash = store.into_parts().0;
        flash.power_on();
        assert_eq!(&flash.mem[..SETTINGS.start as usize], &before.mem[..SETTINGS.start as usize]);
        assert_eq!(&flash.mem[SETTINGS.end as usize..], &before.mem[SETTINGS.end as usize..]);
        let store = FlashStore::mount(flash, NoData);
        let mut b = app();
        assert!(store.restore(&mut b));
        assert!([old,new].contains(&b.adaptive_sql_config()), "cut {cut}");
        assert!(b.state_writable());
    }
}

#[test]
fn an_unknown_extension_cannot_be_overwritten_by_any_settings_save_path() {
    let store = FlashStore::mount(SimFlash::new(), NoData);
    let mut a = app();
    assert!(store.save(&a));
    let before = store.nor().mem.clone();
    let mut bytes = Bytes(Vec::new());
    a.save_state(&mut bytes);
    bytes.0.extend_from_slice(b"DPLS\x02\x12\0\0");
    bytes.0.extend_from_slice(&[0;18]);
    a.restore_state(&mut SliceSource(&bytes.0), &store);
    assert!(!a.state_writable());
    assert!(!store.save(&a));
    assert!(!store.flush(&a));
    assert!(!store.autosave(10_000,&a));
    assert!(!store.unsaved(&a));
    assert_eq!(store.nor().mem,before);
}
