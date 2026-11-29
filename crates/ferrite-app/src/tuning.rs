//! Dipole's durable tuning intervals, outside the common settings record.

pub const HF_MIN_MS: u16 = 30;
pub const HF_MAX_MS: u16 = 1000;
pub const HF_DEFAULT_MS: u16 = 150;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tuning {
    pub hf_repeat_ms: u16,
    pub am_dwell_ms: u8,
}

impl Tuning {
    pub const DEFAULT: Self = Self { hf_repeat_ms: HF_DEFAULT_MS, am_dwell_ms: ferrite_core::scan::AM_STEP_MS as u8 };

    pub fn bytes(self) -> [u8; 3] {
        let hf = self.hf_repeat_ms.to_le_bytes();
        [hf[0], hf[1], self.am_dwell_ms]
    }

    pub fn parse(b: &[u8]) -> Option<Self> {
        if b.len() != 3 { return None; }
        let hf_repeat_ms = u16::from_le_bytes([b[0], b[1]]);
        let am_dwell_ms = b[2];
        ((HF_MIN_MS..=HF_MAX_MS).contains(&hf_repeat_ms)
            && hf_repeat_ms.is_multiple_of(10)
            && (ferrite_core::scan::AM_MIN_MS..=ferrite_core::scan::AM_MAX_MS).contains(&am_dwell_ms)
            && am_dwell_ms.is_multiple_of(5))
            .then_some(Self { hf_repeat_ms, am_dwell_ms })
    }
}
