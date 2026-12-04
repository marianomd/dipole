//! Reuse scope measurements only at their original frequencies when the window moves.
use crate::freq::Freq10;

/// Shift by whole bins. Positive centre movement moves existing signals left; zero means no movement.
/// Non-overlapping or off-grid windows have no reusable measurements.
pub fn shift(bars: &mut [u8], from: Freq10, to: Freq10, step: Freq10) -> Option<i32> {
    let delta = to as i64 - from as i64;
    let count = if step != 0 && delta % step as i64 == 0 { delta / step as i64 } else { bars.len() as i64 };
    if count.unsigned_abs() >= bars.len() as u64 {
        bars.fill(0);
        return None;
    }
    let n = bars.len();
    if count > 0 {
        let d = count as usize;
        bars.copy_within(d.., 0);
        bars[n - d..].fill(0);
    } else if count < 0 {
        let d = count.unsigned_abs() as usize;
        bars.copy_within(..n - d, d);
        bars[..d].fill(0);
    }
    Some(count as i32)
}

/// Visit newly exposed bins first, then every remaining bin once. Wrapping the index alone is not a
/// completed sweep when a pan starts near the right edge.
pub struct Pass { pub at: u8, left: u8 }
impl Pass {
    pub fn new(n: u8, shifted: Option<i32>) -> Self {
        let at = shifted.filter(|&d| d > 0 && d < n as i32).map_or(0, |d| n - d as u8);
        Self { at, left: n }
    }
    pub fn advance(&mut self, n: u8) -> bool {
        self.at = if self.at + 1 >= n { 0 } else { self.at + 1 };
        self.left = self.left.saturating_sub(1);
        if self.left != 0 { return false; }
        self.left = n;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn measurements_follow_frequency_in_both_directions_and_exposed_bins_are_unknown() {
        let mut b = [10,20,30,40,50,60];
        assert_eq!(shift(&mut b, 1000, 1200, 100), Some(2));
        assert_eq!(b, [30,40,50,60,0,0]);
        assert_eq!(shift(&mut b, 1200, 1100, 100), Some(-1));
        assert_eq!(b, [0,30,40,50,60,0]);
        for (from,to,step) in [(1000,1600,100),(1000,1001,100),(1000,1000,0)] {
            b.fill(99);
            assert_eq!(shift(&mut b,from,to,step),None);
            assert_eq!(b,[0;6]);
        }
    }
    #[test]
    fn newly_exposed_edge_is_first_and_only_a_full_pass_completes_a_sweep() {
        for d in [-5,-2,-1,0,1,2,5] {
            let mut p = Pass::new(6,Some(d));
            assert_eq!(p.at,if d>0 {6-d as u8} else {0});
            let mut seen = 0u8;
            for i in 0..6 {
                assert_eq!(seen & 1 << p.at,0);
                seen |= 1 << p.at;
                assert_eq!(p.advance(6),i==5);
            }
            assert_eq!(seen,0x3f);
        }
    }
}
