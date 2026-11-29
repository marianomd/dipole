//! Exercise the firmware's actual bit-bang routines with timestamped GPIOs and a scripted slave.

use std::cell::RefCell;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug)]
struct Edge { ns: u64, high: bool, sda: Option<bool> }

struct Trace {
    ns: u64,
    scl: bool,
    latch: bool,
    output: bool,
    edges: Vec<Edge>,
    reads: VecDeque<bool>,
}

impl Default for Trace {
    fn default() -> Self {
        Self { ns: 0, scl: true, latch: true, output: false, edges: Vec::new(), reads: VecDeque::new() }
    }
}

thread_local! { static TRACE: RefCell<Trace> = RefCell::new(Trace::default()); }

mod gpio {
    #[derive(Clone, Copy)]
    pub enum Mode { OutPp, OutPpFast, InPu }

    #[derive(Clone, Copy)]
    pub struct Pin(pub u8);

    impl Pin {
        pub fn write(self, high: bool) {
            super::TRACE.with(|cell| {
                let mut t = cell.borrow_mut();
                if self.0 == 0 {
                    if t.scl != high {
                        let edge = super::Edge { ns: t.ns, high, sda: t.output.then_some(t.latch) };
                        t.edges.push(edge);
                        t.scl = high;
                    }
                } else {
                    t.latch = high;
                }
            });
        }
        pub fn set(self) { self.write(true); }
        pub fn clr(self) { self.write(false); }
        pub fn config(self, mode: Mode) {
            if self.0 == 1 {
                super::TRACE.with(|cell| {
                    let mut t = cell.borrow_mut();
                    t.output = !matches!(mode, Mode::InPu);
                    if !t.output { t.latch = true; }
                });
            }
        }
        pub fn output(self, high: bool, mode: Mode) {
            self.write(high);
            self.config(mode);
        }
        pub fn read(self) -> bool {
            super::TRACE.with(|cell| {
                let mut t = cell.borrow_mut();
                assert_eq!(self.0, 1);
                assert!(!t.output, "SDA must be released while sampling ACK or slave data");
                t.reads.pop_front().expect("unexpected slave read")
            })
        }
    }
}

mod time {
    pub fn delay_ns(ns: u32) { super::TRACE.with(|t| t.borrow_mut().ns += ns as u64); }
    pub fn delay_us(us: u32) { delay_ns(us * 1000); }
}

#[allow(dead_code)]
#[path = "../../../firmware/src/hal/i2c.rs"]
mod i2c;

fn bus(reads: &[bool]) -> i2c::I2c {
    TRACE.with(|cell| {
        *cell.borrow_mut() = Trace { reads: reads.iter().copied().collect(), ..Trace::default() };
    });
    i2c::I2c::new(gpio::Pin(0), gpio::Pin(1))
}

#[test]
fn fast_write_meets_clock_limits_and_releases_each_ack() {
    let mut bus = bus(&[false; 3]);
    bus.set_timing(i2c::Timing::PatchFast);
    assert!(bus.write(0x11, &[0x15, 0xA5]));
    TRACE.with(|cell| {
        let t = cell.borrow();
        let rises: Vec<_> = t.edges.iter().filter(|e| e.high).collect();
        assert_eq!(rises.len(), 28, "address, two data bytes, then STOP");
        for (i, edge) in rises[..27].iter().enumerate() {
            if i % 9 == 8 {
                assert!(edge.sda.is_none(), "ACK {i} belongs to the slave");
            } else {
                assert!(edge.sda.is_some(), "data bit {i} must be actively driven");
            }
        }
        assert!(rises[..27].iter().any(|e| e.sda == Some(true)));
        let bytes: Vec<u8> = rises[..27].chunks(9).map(|byte| {
            byte[..8].iter().fold(0, |v, edge| v << 1 | edge.sda.unwrap() as u8)
        }).collect();
        assert_eq!(bytes, [0x22, 0x15, 0xA5], "address and payload stay MSB first");
        for pair in t.edges.windows(2) {
            let min = if pair[0].high { 600 } else { 1300 };
            assert!(pair[1].ns - pair[0].ns >= min, "clock phase below the device minimum: {pair:?}");
        }
        for pair in rises.windows(2) {
            assert!(pair[1].ns - pair[0].ns >= 2500, "clock above 400 kHz");
        }
        assert!(t.scl && !t.output && t.latch, "STOP must leave an idle, released bus");
        assert!(t.reads.is_empty());
    });
}

#[test]
fn fast_status_read_never_drives_slave_bits_or_the_final_nack() {
    let mut bus = bus(&[false, true, false, false, false, false, false, false, false]);
    bus.set_timing(i2c::Timing::PatchFast);
    let mut status = [0];
    assert!(bus.read(0x11, &mut status));
    assert_eq!(status, [0x80]);
    TRACE.with(|cell| {
        let t = cell.borrow();
        let rises: Vec<_> = t.edges.iter().filter(|e| e.high).collect();
        assert_eq!(rises.len(), 19);
        assert!(rises[8..18].iter().all(|e| e.sda.is_none()), "address ACK, status and master NACK are released");
        assert!(t.reads.is_empty());
        assert!(t.scl && !t.output);
    });
}

#[test]
fn multi_byte_reads_ack_only_between_bytes() {
    let mut slave = vec![false];
    for byte in [0xA5, 0x5A] {
        slave.extend((0..8).rev().map(|bit| byte >> bit & 1 != 0));
    }
    let mut bus = bus(&slave);
    bus.set_timing(i2c::Timing::PatchFast);
    let mut data = [0; 2];
    assert!(bus.read(0x11, &mut data));
    assert_eq!(data, [0xA5, 0x5A]);
    TRACE.with(|cell| {
        let t = cell.borrow();
        let rises: Vec<_> = t.edges.iter().filter(|e| e.high).collect();
        assert_eq!(rises[17].sda, Some(false), "ACK requests the next byte");
        assert_eq!(rises[26].sda, None, "NACK terminates the final byte");
    });
}

#[test]
fn nack_aborts_the_record_and_normal_timing_restores_passive_high_bits() {
    let mut bus = bus(&[true]);
    let saved = bus.set_timing(i2c::Timing::PatchFast);
    assert_eq!(saved, i2c::Timing::Normal);
    assert!(!bus.write(0x11, &[0x15; 8]));
    TRACE.with(|cell| {
        let t = cell.borrow();
        assert_eq!(t.edges.iter().filter(|e| e.high).count(), 10, "NACK stops before the first payload byte");
        assert!(t.scl && !t.output);
    });
    bus.set_timing(saved);
    TRACE.with(|cell| {
        let mut t = cell.borrow_mut();
        t.edges.clear();
        t.reads.extend([false, false]);
    });
    assert!(bus.write(0x11, &[0xFF]));
    TRACE.with(|cell| {
        let t = cell.borrow();
        assert!(t.edges.iter().all(|e| e.sda != Some(true)), "normal traffic retains released highs");
        for pair in t.edges.windows(2) { assert!(pair[1].ns - pair[0].ns >= 5000); }
    });
}

#[test]
fn safe_patch_profile_retains_three_microsecond_phases() {
    let mut bus = bus(&[false, false]);
    bus.set_timing(i2c::Timing::PatchSafe);
    assert!(bus.write(0x11, &[0xFF]));
    TRACE.with(|cell| {
        let t = cell.borrow();
        assert!(t.edges.iter().all(|e| e.sda != Some(true)));
        for pair in t.edges.windows(2) { assert!(pair[1].ns - pair[0].ns >= 3000); }
    });
}
