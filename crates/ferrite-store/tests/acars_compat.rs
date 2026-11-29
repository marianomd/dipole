//! The ACARS list shares a sector with presets and DTMF, while Dipole's custom state stays in SETTINGS.
//! A write or clear must preserve the other records through a mount as well as during normal operation.

use ferrite_app::data::{Data, NoData, Op};
use ferrite_app::screens::alert::AlertInfo;
use ferrite_app::settings::Settings;
use ferrite_app::App;
use ferrite_core::layout::{PRESETS, SETTINGS};
use ferrite_store::records::{acars_own_addr, ACARS_OWN_LEN};
use ferrite_store::sim::SimFlash;
use ferrite_store::FlashStore;

#[test]
fn acars_updates_preserve_settings_and_neighbouring_records() {
    let s = FlashStore::mount(SimFlash::new(), NoData);
    let set = Box::leak(Box::new(Settings::DEFAULT));
    let alert = Box::leak(Box::new(AlertInfo::NONE));
    let mut app = App::new(set, alert);
    app.set_watch(4);
    assert!(s.save(&app));
    let before = s.nor().mem.clone();
    let own = [13_112_500, 13_135_000, 0, 0, 0, 0, 0, 0];
    for list in [own, [0; 8], own] {
        s.request(Op::AcarsOwn(list));
        assert_eq!(s.acars_own(), list);
        let f = s.nor();
        assert_eq!(&f.mem[SETTINGS.start as usize..SETTINGS.end as usize], &before[SETTINGS.start as usize..SETTINGS.end as usize]);
        let start = acars_own_addr() as usize;
        assert_eq!(&f.mem[PRESETS.start as usize..start], &before[PRESETS.start as usize..start]);
        assert_eq!(&f.mem[start + ACARS_OWN_LEN..PRESETS.end as usize], &before[start + ACARS_OWN_LEN..PRESETS.end as usize]);
    }
    let s = FlashStore::mount(s.into_parts().0, NoData);
    assert_eq!(s.acars_own(), own);
    assert!(s.restore(&mut app));
    assert_eq!(app.watch(), 4);
    assert!(s.save(&app));
    assert_eq!(s.acars_own(), own, "a settings save keeps the ACARS record");
}
