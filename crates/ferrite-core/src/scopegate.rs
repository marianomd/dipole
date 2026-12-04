//! Audio admission for the dedicated band scope, independent of a slot's squelch.

/// The red line is captured against the completed sweep's floor. Once listening, only fresh readings
/// of the held frequency decide when it ends; cached sweep bars cannot hold it open.
#[derive(Clone, Copy, PartialEq)]
pub struct Gate {
    open: bool,
    below: Option<u32>,
}

impl Gate {
    pub const NEW: Self = Self { open: false, below: None };
    /// Match the graph's dBm + 160 levels against the chip's half-dB RSSI. Zero means manual monitor.
    /// A 2 dB closing margin and 100 ms below it avoid chatter at the line and short speech gaps.
    pub fn step(&mut self, now: u32, raw: u16, threshold: u8) -> bool {
        if threshold == 0 || raw >= threshold as u16 * 2 {
            self.open = true;
            self.below = None;
        } else if self.open {
            if raw >= threshold.saturating_sub(2) as u16 * 2 {
                self.below = None;
            } else {
                let since = *self.below.get_or_insert(now);
                if now.wrapping_sub(since) >= 100 { self.open = false; }
            }
        }
        self.open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_listen_opens_even_with_no_carrier() {
        let mut g = Gate::NEW;
        for now in [0, 10, 100, 10_000] { assert!(g.step(now, 0, 0)); }
    }

    #[test]
    fn automatic_listen_uses_live_rssi_and_a_short_closing_hold() {
        let mut g = Gate::NEW;
        assert!(!g.step(0, 159, 80));
        assert!(g.step(10, 160, 80));
        assert!(g.step(20, 155, 80));
        assert!(g.step(110, 155, 80));
        assert!(!g.step(120, 155, 80));
        assert!(!g.step(130, 159, 80));
        assert!(g.step(140, 160, 80));
    }

    #[test]
    fn recovery_cancels_closing_and_the_hold_handles_clock_wrap() {
        let mut g = Gate::NEW;
        assert!(g.step(u32::MAX - 80, 160, 80));
        assert!(g.step(u32::MAX - 70, 155, 80));
        assert!(g.step(u32::MAX - 20, 156, 80));
        assert!(g.step(u32::MAX - 10, 155, 80));
        assert!(g.step(80, 155, 80));
        assert!(!g.step(90, 155, 80));
    }
}
