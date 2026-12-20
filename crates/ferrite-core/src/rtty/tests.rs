use super::*;
use std::vec::Vec;

// Independent continuous-phase audio generator, not the decoder's oscillator or slicer.
pub(super) fn audio(c: Config, codes: &[u8], reverse: bool, offset: f64, noise: i32) -> Vec<i16> {
    let mut symbols = std::vec![(true, 6.0)];
    for &b in codes {
        symbols.push((false, 1.0));
        for bit in 0..c.bits() { symbols.push((b & (1 << bit) != 0, 1.0)); }
        symbols.push((true, if c.bits() == 5 { 1.5 } else { 1.0 }));
    }
    symbols.push((true, 5.0));
    let (mut end, mut phase, mut seed) = (0.0, 0.0, 7u32);
    let mut out = Vec::new();
    for (mark, duration) in symbols {
        end += duration * 24_000_000.0 / c.baud() as f64;
        let freq = if mark != reverse { c.mark() } else { c.mark() - c.shift() } as f64 + offset;
        while (out.len() as f64) < end {
            phase = (phase + core::f64::consts::TAU * freq / 24_000.0) % core::f64::consts::TAU;
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let random = (seed >> 16) as i32 - 32768;
            out.push((phase.sin() * 6000.0 + (random * noise / 32768) as f64) as i16);
        }
    }
    out
}
fn decode(c: Config, samples: &[i16], block: usize) -> Vec<u8> {
    let mut d = Demod::EMPTY; d.reset(c);
    let mut text = Vec::new();
    for b in samples.chunks(block) { d.push(b, |x| text.push(x)); }
    text
}

#[test]
fn ita2_letters_figures_and_controls_across_audio_blocks() {
    // RY, LTRS/FIGS, 123, CR LF and TEST, independent of the decoder's tables.
    let codes = [31, 10, 21, 27, 23, 19, 1, 8, 2, 31, 16, 1, 5, 16];
    let c = Config::NEW;
    let samples = audio(c, &codes, false, 0.0, 0);
    for block in [1, 113, 192, 4096] { assert_eq!(decode(c, &samples, block), b"RY123\r\nTEST", "block {block}"); }
}

#[test]
fn rates_shifts_polarity_and_moderate_noise() {
    for baud in 0..6 {
        for shift in 0..5 {
            if baud == 5 && shift < 2 { continue; } // narrow shift is not suitable for 300 baud
            for reversed in [false, true] {
                let c = Config::NEW.changed(0, baud).changed(1, shift).changed(3, reversed as i32);
                let wave = audio(c, &[31, 16, 1, 5, 16, 4, 23, 24], reversed, 8.0, 400);
                assert_eq!(decode(c, &wave, 173), b"TEST QO", "baud {} shift {} reversed {reversed}", c.baud(), c.shift());
            }
        }
    }
}

#[test]
fn ascii_seven_and_eight_bit_and_reset_clear_partial_frame_and_figures() {
    for alphabet in [1, 2] {
        let c = Config::NEW.changed(4, alphabet).changed(0, 1);
        assert_eq!(decode(c, &audio(c, b"Open FSK 123\r\n", false, -8.0, 200), 191), b"Open FSK 123\r\n");
    }
    let mut d = Demod::EMPTY; d.reset(Config::NEW);
    d.push(&audio(Config::NEW, &[27, 23], false, 0.0, 0), |_| {});
    d.reset(Config::NEW);
    let mut text = Vec::new();
    d.push(&audio(Config::NEW, &[23], false, 0.0, 0), |b| text.push(b));
    assert_eq!(text, b"Q");
}

#[test]
fn silence_single_tone_and_break_do_not_make_text() {
    let c = Config::NEW;
    assert!(decode(c, &[0; 24000], 192).is_empty());
    assert!(decode(c, &audio(c, &[], false, 0.0, 0), 192).is_empty());
    let mut d = Demod::EMPTY; d.reset(c);
    let mut text = Vec::new();
    let mut phase = 0.0f64;
    let samples: Vec<i16> = (0..24000).map(|_| { phase += core::f64::consts::TAU * 1955.0 / 24000.0; (phase.sin() * 6000.0) as i16 }).collect();
    d.push(&samples, |b| text.push(b));
    assert!(text.is_empty());
}

#[test]
fn broadband_noise_truncated_frame_and_bad_stop_are_not_text() {
    let c = Config::NEW.changed(4, 1);
    let mut seed = 12u32;
    let noise: Vec<i16> = (0..240_000).map(|_| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((seed >> 16) as i32 - 32768) as i16
    }).collect();
    assert!(decode(c, &noise, 192).is_empty());
    let mut wave = audio(c, b"A", false, 0.0, 0);
    let cut = (13.0 * 24_000_000.0 / c.baud() as f64) as usize;
    assert!(decode(c, &wave[..cut], 192).is_empty());
    // The first stop (after 6 idle, 1 start and 7 data bits) and the tail are space.
    let start = (14.0 * 24_000_000.0 / c.baud() as f64) as usize;
    for (i, sample) in wave[start..].iter_mut().enumerate() {
        *sample = ((i as f64 * core::f64::consts::TAU * (c.mark() - c.shift()) as f64 / 24000.0).sin() * 6000.0) as i16;
    }
    assert!(decode(c, &wave, 192).is_empty());
}

#[test]
fn terminal_wrap_crlf_and_bounded_scrollback() {
    let mut bytes = [0; TEXT]; let mut t = Text::new(); t.clear(&mut bytes);
    for &b in b"FIRST\r\nSECOND\r\n" { t.push(&mut bytes, b); }
    assert_eq!(&t.line(&bytes, 0, 12)[..5], b"FIRST");
    assert_eq!(&t.line(&bytes, 1, 12)[..6], b"SECOND");
    for _ in 0..40 { for &b in b"OPEN TEXT\r\n" { t.push(&mut bytes, b); } }
    assert_eq!(t.rows, 32);
    t.moved(1000, 12); assert_eq!(t.scroll, 20);
    t.moved(-1000, 12); assert_eq!(t.scroll, 0);
    t.clear(&mut bytes);
    for _ in 0..COLS { t.push(&mut bytes, b'A'); }
    t.push(&mut bytes, b'B');
    assert_eq!(t.line(&bytes, 0, 12), &[b'A'; COLS]);
    assert_eq!(t.line(&bytes, 1, 12)[0], b'B');
    t.push(&mut bytes, b'\r'); t.push(&mut bytes, b'Z');
    assert_eq!(t.line(&bytes, 1, 12)[0], b'Z');
}

#[test]
fn options_are_bounded_and_demodulator_reuses_the_existing_slot() {
    let mut c = Config::NEW;
    for _ in 0..1000 { for row in 0..5 { c = c.changed(row, -1); assert!(c.mark() >= c.shift() + 100); } }
    assert!(core::mem::size_of::<Demod>() < 256);
    assert!(core::mem::size_of::<Capture>() <= 12);
}
