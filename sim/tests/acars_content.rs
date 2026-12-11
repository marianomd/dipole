mod common;
use common::Radio;
use ferrite_app::chan::ChannelStore;
use ferrite_core::{acars::{encode, Fields, NAK}, keys::Key};

fn receive(r: &mut Radio, number: &[u8], text: &[u8]) {
    let fields = Fields { mode: b'2', reg: b"TEST001", ack: NAK, label: *b"H1", block: b'1', msgno: number, flight: b"ZZ0123", text, more: false };
    let mut bytes=[0u8;300];
    let n=encode(&fields,&mut bytes);
    r.sim.store().data().acars().unwrap().frame(&bytes[..n],13_155_000,r.t/1000).unwrap();
    r.wait(100);
}

fn shot(r: &Radio, name: &str) {
    if let Some(dir)=std::env::var_os("DIPOLE_ACARS_SHOTS") {
        let dir=std::path::Path::new(&dir);std::fs::create_dir_all(dir).unwrap();
        ferrite_sim::save_rgb(&r.sim.screen_rgb(),240,320,&dir.join(name));
    }
}

#[test]
fn read_decoded_and_original_while_live_receptions_continue() {
    let mut r=Radio::new();
    r.sim.store().data().acars().unwrap().clear();
    r.run("menu 0 3 8");
    let body=b"PRG/FNZZ123/DTTEST,08R,78,235959";
    let text=format!("#M1B{}{:04X}",String::from_utf8_lossy(body),ferrite_core::acars_content::checksum(body));
    receive(&mut r,b"T01A",text.as_bytes());
    r.press(Key::Menu);
    r.expect_text("Flight progress").expect_text("Destination: TEST").expect_text("Held");
    shot(&r,"acars-decoded.png");
    receive(&mut r,b"T02A",b"NEXT MESSAGE");
    r.expect_text("Destination: TEST").expect_no_text("NEXT MESSAGE");
    for theme in [0,1,2,4,5,7,8,9,10,11,12] {
        r.sim.app_mut().settings_mut().theme=theme;
        r.sim.app_mut().redraw_all();r.wait(40);
        r.expect_text("Destination: TEST");
    }
    r.press(Key::Menu);
    r.expect_text("#M1BPRG");
    shot(&r,"acars-original.png");
    r.press(Key::Left);
    r.expect_text("NEXT MESSAGE");
    r.press(Key::Right);
    r.expect_text("Destination: TEST");
    r.press(Key::Exit);
    r.expect_screen("ACARS");
}

#[test]
fn weather_fields_scroll_without_clipping_or_retuning() {
    let mut r=Radio::new();r.sim.store().data().acars().unwrap().clear();
    r.run("menu 0 3 8");
    receive(&mut r,b"T03A",b"METAR TEST 111230Z 18012KT 9999 BKN020 M05/M10 Q1009");
    r.press(Key::Menu);r.expect_text("Airport weather").expect_text("Pressure: 1009 hPa");
    shot(&r,"acars-weather.png");
    for _ in 0..30 {r.press(Key::Down);}
    r.press(Key::Menu);r.expect_text("METAR TEST");
    r.press(Key::Menu);r.expect_text("Airport weather");
}
