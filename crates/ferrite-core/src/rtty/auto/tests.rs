use super::*;
use crate::rtty::tests::audio;
use std::vec::Vec;

fn receive(samples: &[i16]) -> (Receiver, Vec<u16>) {
    let mut d = Receiver::EMPTY; d.reset(Config::NEW, true);
    let mut events = Vec::new();
    for block in samples.chunks(192) {
        let start = events.len(); d.push(block, |e| events.push(e));
        assert!(events.len() - start <= 8, "fits the radio's existing event queue");
    }
    (d, events)
}

#[test]
fn finds_supported_rates_tones_alphabets_and_both_polarities() {
    for (baud, shift, alphabet, reverse, offset) in [
        (0,0,0,false,38.0), (1,3,0,true,-57.0), (2,2,0,false,65.0),
        (3,4,1,true,-80.0), (4,4,1,false,25.0), (5,4,2,true,0.0),
    ] {
        let config = Config::NEW.changed(0,baud).changed(1,shift).changed(4,alphabet).changed(3,reverse as i32);
        let codes: Vec<u8> = if alphabet == 0 { [31,16,1,5,16,4,23,24,8,2].repeat(6) } else { b"OPEN TEXT 1234\r\n".repeat(6) };
        let wave = audio(config, &codes, reverse, offset, 200);
        let (d, events) = receive(&wave);
        let mut peaks: Vec<_> = d.auto.probe.smooth.iter().copied().enumerate().collect(); peaks.sort_by_key(|&(_,v)| core::cmp::Reverse(v));
        assert!(events.contains(&(STATE | Status::Locked as u16)), "baud {baud} shift {shift} alphabet {alphabet} reverse {reverse}: events {events:?}, high {}, peaks {:?}, best {:?}", d.auto.high, &peaks[..8], d.auto.banks.iter().map(|b| b.candidates.map(|c| (c.score,c.streak))).collect::<Vec<_>>());
        let format = *events.iter().rev().find(|&&e| e & 0xf000 == FORMAT).unwrap();
        assert_eq!(format & 511, config.format(), "detected format");
        let tone = *events.iter().rev().find(|&&e| e & 0xf000 == TONE).unwrap() & 4095;
        assert!((tone as f64 - config.mark() as f64 - offset).abs() < 12.0, "tone {tone}");
        let text: Vec<u8> = events.iter().filter(|&&e| e < 256).map(|&e| e as u8).collect();
        assert!(text.windows(4).any(|s| s == if alphabet == 0 { b"TEST" } else { b"TEXT" }), "{text:?}");
    }
}

#[test]
fn noise_single_carrier_and_unframed_interference_do_not_print_text() {
    let mut seed = 7u32;
    let noise: Vec<i16> = (0..96000).map(|_| { seed=seed.wrapping_mul(1664525).wrapping_add(1013904223); (seed >> 16) as i16 }).collect();
    let (_, events) = receive(&noise);
    assert!(!events.iter().any(|&e| e < 256));
    let config = Config::NEW;
    let one = audio(config, &[], false, 0.0, 0);
    let (_, events) = receive(&one.repeat(20));
    assert!(!events.contains(&(STATE | Status::Locked as u16)));
    assert!(!events.iter().any(|&e| e < 256));
    let (_, events) = receive(&[i16::MAX; 48000]);
    assert!(!events.iter().any(|&e| e < 256));
}

#[test]
fn manual_is_unchanged_and_reset_discards_old_acquisition() {
    let config=Config::NEW;
    let mut d=Receiver::EMPTY; d.reset(config,false);
    let mut events=Vec::new();
    d.push(&audio(config,&[31,16,1,5,16],false,0.0,0),|e|events.push(e));
    let text: Vec<u8>=events.iter().filter(|&&e| e<256).map(|&e|e as u8).collect();
    assert_eq!(text,b"TEST");
    d.reset(config,true); events.clear(); d.push(&[0;24000],|e|events.push(e));
    assert_eq!(events,[STATE | Status::Searching as u16]);
    assert_eq!(d.auto.winner,255);
    assert!(core::mem::size_of::<Receiver>() < core::mem::size_of::<usstv::Decoder>());
    assert_eq!(core::mem::size_of::<(u16,u8)>(),core::mem::size_of::<(u16,u16)>());
}

#[test]
fn silence_releases_a_lock_and_the_next_transmission_is_identified_again() {
    let config=Config::NEW;
    let wave=audio(config,&[31,16,1,5,16,4,23,24,8,2].repeat(6),false,0.0,400);
    let (mut d,events)=receive(&wave);
    assert!(events.contains(&(STATE | Status::Locked as u16)));
    let mut after=Vec::new();
    for _ in 0..500 { d.push(&[0;192],|e|after.push(e)); }
    assert!(!after.iter().any(|&e| e<256));
    assert!(after.contains(&(STATE | Status::Searching as u16)));
    let other=Config::NEW.changed(0,1).changed(1,3).changed(3,1);
    for block in audio(other,&[31,16,1,5,16,4,23,24,8,2].repeat(6),true,50.0,400).chunks(192) { d.push(block,|e|after.push(e)); }
    assert!(after.contains(&(STATE | Status::Locked as u16)));
    assert_eq!(after.iter().rev().find(|&&e| e&0xf000==FORMAT).unwrap() & 511,other.format());
}

#[test]
fn a_different_unframed_fsk_stream_is_not_reported_as_text() {
    for initial in [7u32,81,1021] {
        let mut seed=initial; let mut phase=0.0; let mut mark=false;
        let wave:Vec<i16>=(0..96000).map(|i| {
            if i % 187 == 0 { seed=seed.wrapping_mul(1664525).wrapping_add(1013904223); mark=seed&0x80000000!=0; }
            phase=(phase+core::f64::consts::TAU * if mark {2125.0} else {1275.0}/24000.0)%core::f64::consts::TAU;
            (phase.sin()*6000.0)as i16
        }).collect();
        let (_,events)=receive(&wave);
        assert!(!events.contains(&(STATE|Status::Locked as u16)),"{events:?}");
        assert!(!events.iter().any(|&e| e<256));
    }
}

#[test]
fn supported_rtty_rate_shift_pairs_acquire_without_manual_parameters() {
    for baud in 0..6 { for shift in 0..5 { for reverse in [false,true] {
        if baud==5 && shift<2 { continue; }
        let config=Config::NEW.changed(0,baud).changed(1,shift).changed(3,reverse as i32);
        let codes=[31,16,1,5,16,4,23,24,8,2].repeat(6);
        let (d,events)=receive(&audio(config,&codes,reverse,12.0,200));
        assert!(events.contains(&(STATE|Status::Locked as u16)),"baud {baud} shift {shift} rev {reverse}: {events:?}, high {}",d.auto.high);
        assert_eq!(events.iter().rev().find(|&&e|e&0xf000==FORMAT).unwrap()&511,config.format());
    } } }
}
