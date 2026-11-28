//! Speaker gating around HF retunes. Ordinary SI4732 retunes keep the amplifier powered; receiver/mode
//! transitions and recovery still gate it. The chip's own tune and error handling are unchanged.

#[derive(Clone, Copy, Debug, Default)]
pub struct Audio {
    ready: bool,
    mode: u8,
}

impl Audio {
    pub const fn new() -> Self { Self { ready: false, mode: 0 } }

    /// `continuous` requires the same, already powered SI4732 on the receive path and no active transmission.
    pub fn begin(&mut self, mode: u8, continuous: bool, mut speaker: impl FnMut(bool)) {
        if !self.ready || self.mode != mode || !continuous {
            speaker(false);
        }
        self.ready = false;
        self.mode = mode;
    }

    pub fn finish(&mut self, ok: bool, muted: bool, mut speaker: impl FnMut(bool)) {
        self.ready = ok;
        speaker(ok && !muted);
    }

    /// Leaving HF or transmitting ends continuity even if the saved frequency and mode are unchanged.
    pub fn invalidate(&mut self) { self.ready = false; }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::vec::Vec;

    #[test]
    fn holding_tune_keeps_the_amplifier_on_in_am_and_ssb() {
        for mode in [2, 3, 4, 5] {
            let mut audio = Audio::new();
            let mut writes = Vec::new();
            audio.begin(mode, false, |on| writes.push(on));
            audio.finish(true, false, |on| writes.push(on));
            assert_eq!(writes, [false, true]);
            writes.clear();
            for _ in 0..20 {
                audio.begin(mode, true, |on| writes.push(on));
                audio.finish(true, false, |on| writes.push(on));
            }
            assert_eq!(writes, [true; 20], "no amplifier-off pulse during repeated retunes");
        }
    }

    #[test]
    fn transitions_failure_and_return_from_tx_do_not_keep_stale_audio() {
        let mut audio = Audio::new();
        let mut writes = Vec::new();
        audio.begin(2, false, |on| writes.push(on));
        audio.finish(true, false, |on| writes.push(on));
        writes.clear();
        audio.begin(3, true, |on| writes.push(on)); // AM to SSB
        audio.finish(true, false, |on| writes.push(on));
        assert_eq!(writes, [false, true]);
        writes.clear();
        audio.begin(3, false, |on| writes.push(on)); // path/receiver changed
        audio.finish(false, false, |on| writes.push(on));
        audio.begin(3, true, |on| writes.push(on)); // recovery after failed tune
        audio.finish(true, true, |on| writes.push(on)); // owner muted
        assert_eq!(writes, [false, false, false, false]);
        writes.clear();
        audio.invalidate(); // TX or HF off
        audio.begin(3, true, |on| writes.push(on));
        audio.finish(true, false, |on| writes.push(on));
        assert_eq!(writes, [false, true]);
    }
}
