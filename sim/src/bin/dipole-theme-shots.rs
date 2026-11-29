//! Display-theme captures using only the repository's synthetic demo configuration.
#[path = "../../tests/common/mod.rs"]
mod common;

use common::Radio;
use ferrite_core::{keys::Key, msg::RadioCmd};
use std::path::Path;

fn save(r: &Radio, out: &Path, key: &str, view: &str) {
    let rgb: Vec<u8> = r.sim.screen_rgb().iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
    let mut png = png::Encoder::new(std::fs::File::create(out.join(format!("{key}-{view}.png"))).unwrap(), 240, 320);
    png.set_color(png::ColorType::Rgb);
    png.set_compression(png::Compression::Best);
    png.write_header().unwrap().write_image_data(&rgb).unwrap();
}

fn main() {
    let out = std::env::args_os().nth(1).map(std::path::PathBuf::from).expect("output directory required");
    std::fs::create_dir_all(&out).unwrap();
    let names = ["current", "daylight", "night-red", "cyberpunk", "yaesu", "kenwood", "yellow-black", "orange", "green-lcd", "orange-lcd", "graphite", "emerald", "lcd-personal"];
    for (theme, key) in ferrite_ui::theme::IDS.into_iter().zip(names) {
        for view in ["home", "menu", "hf", "tx"] {
            let mut r = Radio::new();
            r.sim.radio_mut().cmd(RadioCmd::Scan { slot: 2, on: false });
            r.sim.radio_mut().quiet = true;
            r.sim.app_mut().settings_mut().theme = theme;
            r.wait(100);
            r.sim.radio_mut().carrier_on = 1;
            r.wait(1200);
            match view {
                "menu" => { r.run("press MENU"); },
                "hf" => { r.run("menu 0 3 3; wait 3s"); },
                "tx" => {
                    r.sim.radio_mut().carrier_on = 0;
                    r.wait(200);
                    r.down(Key::Ptt(0));
                    r.wait(200);
                },
                _ => {}
            }
            r.sim.app_mut().redraw_all();
            r.wait(10);
            save(&r, &out, key, view);
        }
        println!("{}: four synthetic screens", ferrite_ui::theme::name(theme));
    }
}
