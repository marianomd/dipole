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
    let (v,_,_,_) = value(app.sql_config,p)?;
    if p == [1,7,1] { b.set(if v == 0 { b"Calibrated" } else { b"Adaptive" }); }
    else { let _ = uwrite!(b,"{}{}",v,if p[1] == 8 || p == [1,9,2] { " ms" } else if p[1] == 7 && p[2] <= 4 { " dB" } else { "" }); }
    Some(v != value(Config::DEFAULT,p)?.0)
}
pub(crate) fn change(app: &mut App, p: &[u8], d: i32, reset: bool) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcuts_wrap_at_dependent_bounds_and_each_edit_keeps_a_valid_policy() {
        let mut app = App::new(crate::tests::set(),crate::tests::alert());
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
}
