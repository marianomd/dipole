//! Optional receive preferences, versioned separately from common settings and saved HF memories.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ReceivePrefs {
    pub power_line: bool,
    pub am_fast: bool,
}

impl ReceivePrefs {
    pub const DEFAULT: Self = Self { power_line: false, am_fast: false };
    pub fn bytes(self) -> [u8; 2] { [self.power_line as u8, self.am_fast as u8] }
    pub fn parse(b: &[u8]) -> Option<Self> {
        (b.len() == 2 && b[0] <= 1 && b[1] <= 1).then(|| Self { power_line: b[0] != 0, am_fast: b[1] != 0 })
    }
}
