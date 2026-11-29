//! Volatile, read-only receiver measurements. No settings or calibration writes.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sample {
    pub at: u32,
    pub freq: u32,
    pub raw: u16,
    pub limits: (u16, u16),
    pub age: u16,
    pub lost: u16,
    pub tone: u16,
    pub slot: u8,
    pub chip: u8,
    pub noise: u8,
    pub sql: u8,
    /// Chip, detector, admitted carrier, audio gate, fresh pass, scan step, AM, software detector.
    pub flags: u8,
    pub mhz: u8,
}

impl Sample {
    pub const EMPTY: Self = Self { at: 0, freq: 0, raw: 0, limits: (0, 0), age: 0, lost: 0, tone: 0, slot: 0, chip: 0, noise: 0, sql: 0, flags: 0, mhz: 0 };
}
