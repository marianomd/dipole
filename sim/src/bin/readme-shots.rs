//! README captures from the repository's synthetic demo configuration, never from a connected radio.

#[path = "../../tests/common/mod.rs"]
mod common;

use common::Radio;
use ferrite_core::msg::RadioCmd;
use std::path::Path;

fn save(r: &Radio, out: &Path, name: &str) {
    let pixels = r.sim.screen_rgb();
    let mut rgb = Vec::with_capacity(480 * 640 * 3);
    for y in 0..640 {
        for x in 0..480 {
            let p = pixels[(y / 2) * 240 + x / 2];
            rgb.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8]);
        }
    }
    let mut png = png::Encoder::new(std::fs::File::create(out.join(format!("{name}.png"))).unwrap(), 480, 640);
    png.set_color(png::ColorType::Rgb);
    png.write_header().unwrap().write_image_data(&rgb).unwrap();
    println!("{name}.png");
}

fn main() {
    let out = std::env::args_os().nth(1).map(std::path::PathBuf::from).expect("output directory required");
    std::fs::create_dir_all(&out).unwrap();
    if std::env::args().nth(2).as_deref() == Some("--scopes") {
        let mut scope = Radio::new();
        scope.run("hold 1; type 146520; wait 30s");
        save(&scope, &out, "scope-waterfall");
        scope.run("knob 3; wait 2s");
        save(&scope, &out, "scope-waterfall-pan");

        let mut hf = Radio::new();
        hf.sim.app_mut().settings_mut().hf.freq = 607_000;
        hf.run("menu 0 3 9 1; knob 2; press BACK; menu 0 3 9 2; knob -4; press BACK; menu 0 3 9 4; wait 600s");
        save(&hf, &out, "hf-scope-waterfall");
        return;
    }
    let mut r = Radio::new();
    r.run("menu 0 9 1 3; press 8; press RIGHT; press 3");
    save(&r, &out, "shortcut-target");
    r.run("press 3; wait 2s");
    save(&r, &out, "shortcuts");

    r.sim.radio_mut().cmd(RadioCmd::Scan { slot: 2, on: false });
    r.sim.radio_mut().quiet = true;
    r.sim.app_mut().set_channel(0, 1, 0, &ferrite_app::sample::Sample::new());
    r.sim.app_mut().set_watch(4);
    r.run("home; wait 2500ms");
    save(&r, &out, "zone-watch");

    r.sim.radio_mut().carrier_on = 1;
    r.wait(1200);
    r.run("press BACK");
    save(&r, &out, "watch-hits");
    r.run("press BACK");
    r.sim.radio_mut().carrier_on = 0;
    r.sim.app_mut().settings_mut().layout = 2;
    r.sim.radio_mut().quiet = false;
    r.wait(36_000);
    r.sim.radio_mut().quiet = true;
    r.wait(4000);
    save(&r, &out, "signal-history");

    r.run("menu 0 1 6 5");
    save(&r, &out, "am-scan-speed");
    r.run("home; press SIDE2; wait 2500ms");
    save(&r, &out, "scan-speed");
    r.run("press BACK; home; hold 3; wait 1500ms");
    save(&r, &out, "squelch");
    r.run("home; menu 0 3 3; wait 3s; hold 3; wait 100ms");
    save(&r, &out, "hf-seek");

    let mut hf = Radio::new();
    hf.run("menu 0 3 3; wait 3s; hold OK; press 5");
    save(&hf, &out, "hf-tuning-speed");
}
