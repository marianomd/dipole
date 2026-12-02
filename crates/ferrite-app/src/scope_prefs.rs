//! Optional HF survey preferences. The reserved prefix is opaque and round-trips unchanged.
use crate::App;
use ferrite_core::msg::HfScopeCfg;

pub const BYTES: usize = 12;
pub const RESERVED_DEFAULT: [u8; 7] = [0, 0, 0, 0, 60, 0, 4];

pub fn encode(reserved: [u8; 7], hf: HfScopeCfg) -> [u8; BYTES] {
    let mut b = [0; BYTES];
    b[..7].copy_from_slice(&reserved);
    b[7] = hf.bars;
    b[8..10].copy_from_slice(&hf.step.to_le_bytes());
    b[10..12].copy_from_slice(&hf.settle_ms.to_le_bytes());
    b
}

pub fn parse(b: &[u8]) -> Option<([u8; 7], HfScopeCfg)> {
    if b.len() != BYTES { return None; }
    let reserved = b[..7].try_into().ok()?;
    let hf = HfScopeCfg { bars: b[7], step: u16::from_le_bytes([b[8], b[9]]), settle_ms: u16::from_le_bytes([b[10], b[11]]) };
    (hf == hf.normalised()).then_some((reserved, hf))
}

impl App {
    pub(crate) fn scope_prefs_bytes(&self) -> [u8; BYTES] { encode(self.scope_reserved, self.hf_scope_cfg) }
}
