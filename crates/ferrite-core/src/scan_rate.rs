//! One-second scan throughput from backend counters. Polling may miss frequencies, but not their counts.

#[derive(Clone, Copy, Debug, Default)]
pub struct Rate {
    at: u32,
    last: u16,
    count: u16,
    value: Option<u16>,
    slot: u8,
}

impl Rate {
    pub const fn new() -> Self { Self { at: 0, last: 0, count: 0, value: None, slot: 0 } }
    pub fn value(&self) -> Option<u16> { self.value }

    pub fn update(&mut self, now: u32, source: Option<(u8, u16)>) {
        let Some((slot, checks)) = source else { self.value = None; self.count = 0; return; };
        if self.value.is_none() || self.slot != slot {
            (self.at, self.last, self.count, self.value, self.slot) = (now, checks, 0, Some(0), slot);
            return;
        }
        self.count = self.count.saturating_add(checks.wrapping_sub(self.last));
        self.last = checks;
        let elapsed = now.wrapping_sub(self.at);
        if elapsed >= 1000 {
            self.value = Some(((self.count as u32 * 1000 + elapsed / 2) / elapsed).min(999) as u16);
            self.at = now;
            self.count = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_backend_work_even_when_ui_polls_slowly_and_then_holds_on_a_signal() {
        let mut r = Rate::new();
        r.update(0, Some((0, 20)));
        r.update(500, Some((0, 40)));
        r.update(1000, Some((0, 60)));
        assert_eq!(r.value(), Some(40));
        r.update(2200, Some((0, 108)));
        assert_eq!(r.value(), Some(40), "normalize a delayed tick by its actual elapsed time");
        r.update(3200, Some((0, 108)));
        assert_eq!(r.value(), Some(0), "a held hit is not continuing to scan");
        r.update(3300, None);
        assert_eq!(r.value(), None);
    }
    #[test]
    fn wraps_both_counters_and_restarts_cleanly_when_slot_or_scan_changes() {
        let mut r = Rate::new();
        r.update(u32::MAX - 499, Some((0, u16::MAX - 9)));
        r.update(500, Some((0, 30)));
        assert_eq!(r.value(), Some(40));
        r.update(600, Some((1, 1000)));
        assert_eq!(r.value(), Some(0));
        r.update(1600, Some((1, 1010)));
        assert_eq!(r.value(), Some(10));
        r.update(1700, None);
        r.update(1800, Some((1, 2000)));
        assert_eq!(r.value(), Some(0));
    }
}
