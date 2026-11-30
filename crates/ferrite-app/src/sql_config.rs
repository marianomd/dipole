//! App-owned adaptive settings. Validation is shared with the link and persistence codecs.
use crate::App;
use ferrite_core::adaptive_sql::Config;
use ferrite_ui::text::Buf;
use ufmt::uwrite;

fn value(c: Config, p: &[u8]) -> Option<(i32, i32, i32, i32)> {
    Some(match p {
        [1,7,1] => (c.profile as i32,0,1,1),
        [1,7,2] => (c.margin_db as i32,0,20,1),
        [1,7,3] => (c.step_db as i32,0,6,1),
        [1,7,4] => (c.rssi_hyst_db as i32,0,12,1),
        [1,7,5] => (c.noise_open as i32,0,c.noise_close as i32-1,1),
        [1,7,6] => (c.noise_close as i32,c.noise_open as i32+1,c.ceiling.min(c.learn_noise) as i32,1),
        [1,7,7] => (c.ceiling as i32,c.noise_close as i32,127,1),
        [1,8,1] => (c.settle_ms as i32,10,100,5),
        [1,8,2] => (c.open_ms as i32,10,250,10),
        [1,8,3] => (c.close_ms as i32,10,500,10),
        [1,8,4] => (c.min_open_ms as i32,0,1000,10),
        [1,9,1] => (c.learn_noise as i32,c.noise_close as i32,127,1),
        [1,9,2] => (c.learn_ms as i32,100,10_000,100),
        _ => return None,
    })
}
pub(crate) fn choice(app: &App, p: &[u8]) -> (usize,usize) {
    let (v,lo,hi,step) = value(app.sql_config,p).unwrap_or((0,0,0,1));
    (((v-lo)/step) as usize, ((hi-lo)/step+1) as usize)
}
pub(crate) fn shown(app: &App, p: &[u8], b: &mut Buf<24>) -> Option<bool> {
    let (raw,n) = setting_path(p);
    let p = &raw[..n];
    if matches!(p, [9,5] | [1,7,1]) {
        b.set(["Chip","Calibrated","Adaptive"][app.squelch_method() as usize].as_bytes());
        return Some(app.squelch_method()!=1);
    }
    let (v,_,_,_) = value(app.sql_config,p)?;
    if p == [1,7,1] { b.set(if v == 0 { b"Calibrated" } else { b"Adaptive" }); }
    else { let _ = uwrite!(b,"{}{}",v,if p[1] == 8 || p == [1,9,2] { " ms" } else if p[1] == 7 && p[2] <= 4 { " dB" } else { "" }); }
    Some(v != value(Config::DEFAULT,p)?.0)
}
pub(crate) fn change(app: &mut App, p: &[u8], d: i32, reset: bool) -> bool {
    let (raw,n) = setting_path(p);
    let p = &raw[..n];
    if matches!(p, [9,5] | [1,7,1]) {
        let to = if reset { 1 } else { (app.squelch_method() as i32+d).rem_euclid(3) as u8 };
        app.set_squelch_method(to);
        return true;
    }
    let Some((v,lo,hi,step)) = value(app.sql_config,p) else { return false; };
    if !app.state_writable() { app.show_toast(b"Settings read-only",b"Newer firmware required",false); return true; }
    let x = if reset { value(Config::DEFAULT,p).map_or(v,|v|v.0) } else if p == [1,7,1] { (v+d).rem_euclid(2) } else { v.saturating_add(d.saturating_mul(step)) }.clamp(lo,hi);
    let mut c = app.sql_config;
    match p {
        [1,7,1] => c.profile=x as u8, [1,7,2] => c.margin_db=x as u8,
        [1,7,3] => c.step_db=x as u8, [1,7,4] => c.rssi_hyst_db=x as u8,
        [1,7,5] => c.noise_open=x as u8, [1,7,6] => c.noise_close=x as u8,
        [1,7,7] => c.ceiling=x as u8, [1,8,1] => c.settle_ms=x as u16,
        [1,8,2] => c.open_ms=x as u16, [1,8,3] => c.close_ms=x as u16,
        [1,8,4] => c.min_open_ms=x as u16, [1,9,1] => c.learn_noise=x as u8,
        [1,9,2] => c.learn_ms=x as u16, _=>{},
    }
    app.set_adaptive_sql_config(c);
    true
}

/// Existing setting identities stay stable for saved shortcuts and terminal backups. Navigation and
/// labels use one Squelch menu; Timing and Learning link to these same settings, never copies.
pub(crate) fn setting_path(p: &[u8]) -> ([u8;3],usize) {
    match *p {
        [9,5,k @ 1..=7] => ([1,7,k],3),
        [9,5,8,k] => ([1,8,k],3),
        [9,5,9,k] => ([1,9,k],3),
        [9,5,8] => ([1,8,0],2),
        [9,5,9] => ([1,9,0],2),
        _ => { let mut raw=[0;3]; let n=p.len().min(3); raw[..n].copy_from_slice(&p[..n]); (raw,n) }
    }
}
pub(crate) fn menu_path(p: &[u8]) -> ([u8;4],usize) {
    match *p {
        [1,7] => ([9,5,0,0],2),
        [1,7,k] => ([9,5,k,0],3),
        [1,s @ (8|9)] => ([9,5,s,0],3),
        [1,s @ (8|9),k] => ([9,5,s,k],4),
        _ => { let mut path=[0;4]; let n=p.len().min(4); path[..n].copy_from_slice(&p[..n]); (path,n) }
    }
}
pub(crate) fn inactive(app: &App, p: &[u8]) -> Option<&'static str> {
    let (raw,n)=setting_path(p);
    if app.squelch_method()!=2 && matches!(&raw[..n], [1,7,2..=7] | [1,8,..] | [1,9,..]) {
        Some("Select Adaptive")
    } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcuts_wrap_at_dependent_bounds_and_each_edit_keeps_a_valid_policy() {
        let mut app = App::new(crate::tests::set(),crate::tests::alert());
        assert!(app.set_squelch_method(2));
        for path in [&[1,7,5][..], &[1,7,6], &[1,7,7], &[1,9,1]] {
            change(&mut app,path,1000,false);
            let (_,count) = choice(&app,path);
            assert!(count > 1);
            assert!(crate::screens::groups::cycle_choice(&mut app,path,"Noise"));
            assert_eq!(choice(&app,path).0,0);
            assert_eq!(Config::parse(&app.sql_config.bytes()),Some(app.sql_config));
            change(&mut app,path,0,true);
        }
    }

    #[test]
    fn one_method_selector_controls_engine_and_profile_without_resetting_parameters() {
        let mut app=App::new(crate::tests::set(),crate::tests::alert());
        app.sql_config.margin_db=8;
        for method in [0,1,2,0] {
            assert!(app.set_squelch_method(method));
            assert_eq!(app.squelch_method(),method);
            assert_eq!(app.sql_config.margin_db,8);
            assert_eq!(inactive(&app,&[9,5,2]).is_some(),method!=2);
            assert_eq!(inactive(&app,&[9,5,8]).is_some(),method!=2);
            assert_eq!(inactive(&app,&[1,9,3]).is_some(),method!=2);
            assert_eq!(inactive(&app,&[9,5,1]),None);
        }
        assert!(!app.set_squelch_method(3));
    }
}
