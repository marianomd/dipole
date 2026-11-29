//! Single-master bit-banged I2C. Normal traffic releases SDA high through its internal pull-up. The patch
//! profile actively drives transmitted bits high, releasing SDA for every ACK and slave data bit.
use super::gpio::{Mode, Pin};
use super::time::{delay_ns, delay_us};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timing {
    Normal,
    PatchSafe,
    /// At least 1.5 us low + 1.0 us high: never above 400 kHz, before GPIO/execution overhead.
    PatchFast,
}

pub struct I2c {
    pub scl: Pin,
    pub sda: Pin,
    timing: Timing,
}

impl I2c {
    pub const fn new(scl: Pin, sda: Pin) -> Self {
        Self { scl, sda, timing: Timing::Normal }
    }

    pub fn set_timing(&mut self, timing: Timing) -> Timing {
        self.sda_rel();
        core::mem::replace(&mut self.timing, timing)
    }

    fn sda_low(&self) {
        self.sda.output(false, if self.timing == Timing::PatchFast { Mode::OutPpFast } else { Mode::OutPp });
    }
    fn sda_rel(&self) {
        self.sda.config(Mode::InPu);
    }
    fn low(&self) {
        match self.timing {
            Timing::Normal => delay_us(5),
            Timing::PatchSafe => delay_us(3),
            Timing::PatchFast => delay_ns(1500),
        }
    }

    fn high(&self) {
        match self.timing {
            Timing::Normal => delay_us(5),
            Timing::PatchSafe => delay_us(3),
            Timing::PatchFast => delay_ns(1000),
        }
    }

    pub fn init(&self) {
        self.sda_rel();
        self.scl.output(true, Mode::OutPp);
        // Unstick a slave holding SDA low mid-byte: clock until it lets go, then STOP.
        for _ in 0..9 {
            if self.sda.read() {
                break;
            }
            self.scl.clr();
            self.low();
            self.scl.set();
            self.high();
        }
        self.sda_low();
        self.high();
        self.sda_rel();
        self.low();
    }

    /// Both lines to inputs.
    pub fn release(&self) {
        self.scl.config(Mode::InPu);
        self.sda.config(Mode::InPu);
    }

    fn start(&self) {
        self.sda_rel();
        self.scl.set();
        self.high();
        self.sda_low();
        self.high();
        self.scl.clr();
        self.low();
    }

    fn stop(&self) {
        self.sda_low();
        self.low();
        self.scl.set();
        self.high();
        if self.timing == Timing::PatchFast {
            self.sda.output(true, Mode::OutPpFast);
        } else {
            self.sda_rel();
        }
        self.low(); // STOP-to-START bus-free time; leave the idle line released afterward.
        self.sda_rel();
    }

    fn put(&self, v: u8) -> bool {
        let active = self.timing == Timing::PatchFast;
        if active { self.sda.output(false, Mode::OutPpFast); }
        for i in (0..8).rev() {
            let bit = v >> i & 1 != 0;
            if active { self.sda.write(bit); } else if bit { self.sda_rel(); } else { self.sda_low(); }
            self.low();
            self.scl.set();
            self.high();
            self.scl.clr();
        }
        self.sda_rel();
        self.low();
        self.scl.set();
        self.high();
        let ack = !self.sda.read();
        self.scl.clr();
        self.low();
        ack
    }

    fn get(&self, ack: bool) -> u8 {
        let mut v = 0;
        self.sda_rel();
        for _ in 0..8 {
            self.low();
            self.scl.set();
            self.high();
            v = v << 1 | self.sda.read() as u8;
            self.scl.clr();
        }
        if ack {
            self.sda_low();
        }
        self.low();
        self.scl.set();
        self.high();
        self.scl.clr();
        self.sda_rel();
        v
    }

    /// False on NACK.
    pub fn write(&self, addr7: u8, buf: &[u8]) -> bool {
        self.start();
        let mut ok = self.put(addr7 << 1);
        for &b in buf {
            if !ok {
                break;
            }
            ok = self.put(b);
        }
        self.stop();
        ok
    }

    pub fn read(&self, addr7: u8, buf: &mut [u8]) -> bool {
        self.start();
        let ok = self.put(addr7 << 1 | 1);
        if ok {
            let n = buf.len();
            for (i, b) in buf.iter_mut().enumerate() {
                *b = self.get(i + 1 < n);
            }
        }
        self.stop();
        ok
    }
}
