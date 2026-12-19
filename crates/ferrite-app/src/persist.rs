//! What survives a power cycle, as bytes: the radio-wide settings and the slots (frequencies, VFO settings, the
//! channel each is on, watch and Battery Save). Each type writes its fields in a fixed order, little-endian, so
//! the format doesn't depend on the compiler's struct layout; a reader that runs out of bytes leaves the rest at
//! their current values (the defaults), so a record from an older firmware that had fewer fields still loads
//! (a version change migrates what it can). Values are not trusted: everything that indexes a table is taken
//! modulo or checked where it is used, as for a fresh setting.
//!
//! The storage crate streams these through its own sink and source, so no buffer of the whole record exists.

use crate::chan::ChannelStore;
use crate::screens::hf::HfMem;
use crate::settings::{Settings, Text};
use crate::slot::SlotCfg;
use crate::{App, SLOTS};
use ferrite_core::msg::{RadioCmd, XbCfg};

/// Where bytes go (a CRC, a flash page buffer, a test vector).
pub trait Sink {
    fn put(&mut self, b: &[u8]);
}

/// Where bytes come from. `take` fills `out` and returns true, or returns false (and leaves `out`) when fewer
/// bytes are left.
pub trait Source {
    fn take(&mut self, out: &mut [u8]) -> bool;
    /// Remaining bytes when the source represents a bounded record.
    fn remaining(&self) -> Option<usize> { None }
}

/// A type that saves and loads itself, field by field.
pub trait Persist {
    fn save(&self, s: &mut dyn Sink);
    fn load(&mut self, r: &mut dyn Source);
}

macro_rules! int {
    ($($t:ty),*) => {$(
        impl Persist for $t {
            fn save(&self, s: &mut dyn Sink) {
                s.put(&self.to_le_bytes());
            }
            fn load(&mut self, r: &mut dyn Source) {
                let mut b = [0u8; core::mem::size_of::<$t>()];
                if r.take(&mut b) {
                    *self = <$t>::from_le_bytes(b);
                }
            }
        }
    )*};
}
int!(u8, i8, u16, i16, u32, i32);

impl Persist for bool {
    fn save(&self, s: &mut dyn Sink) {
        s.put(&[*self as u8]);
    }
    fn load(&mut self, r: &mut dyn Source) {
        let mut b = [0u8];
        if r.take(&mut b) {
            *self = b[0] != 0;
        }
    }
}

/// A channel number or none: 0xFFFF is none.
impl Persist for Option<u16> {
    fn save(&self, s: &mut dyn Sink) {
        self.unwrap_or(0xFFFF).save(s);
    }
    fn load(&mut self, r: &mut dyn Source) {
        let mut v = self.unwrap_or(0xFFFF);
        v.load(r);
        *self = (v != 0xFFFF).then_some(v);
    }
}

impl<T: Persist, const N: usize> Persist for [T; N] {
    fn save(&self, s: &mut dyn Sink) {
        self.iter().for_each(|x| x.save(s));
    }
    fn load(&mut self, r: &mut dyn Source) {
        self.iter_mut().for_each(|x| x.load(r));
    }
}

impl<const N: usize> Persist for Text<N> {
    fn save(&self, s: &mut dyn Sink) {
        s.put(&self.0);
    }
    fn load(&mut self, r: &mut dyn Source) {
        let mut b = [0u8; N];
        if r.take(&mut b) {
            self.0 = b;
        }
    }
}

/// `persist!(Type { field, ... })`: saves and loads the fields in this order. New fields go at the end only.
macro_rules! persist {
    // Booleans after the fields share one byte, bit 0 first, each stored as "differs from the type's DEFAULT": a
    // record from before a flag joined reads the old byte (one bool, 0 or 1) as the first flag, and the flags it
    // didn't have read 0, their defaults.
    // Fields in `then` come after the flag byte, so an older record's flag byte stays where it was.
    // An optional upgrade reserves its mask in that byte: new records set it, older ones call the upgrade
    // after all fields load. Settings reserves bit 7 for its software-squelch default policy.
    ($t:ty { $($f:ident),* $(,)? } bits { $($b:ident),* $(,)? } $(then { $($g:ident),* $(,)? })? $(upgrade $mask:expr => $upgrade:ident)? $(extension $more_save:ident, $more_load:ident)?) => {
        impl Persist for $t {
            fn save(&self, s: &mut dyn Sink) {
                $(self.$f.save(s);)*
                let d = <$t>::DEFAULT;
                let mut v = 0u8;
                let mut _i = 0;
                $(v |= ((self.$b != d.$b) as u8) << _i; _i += 1;)*
                $(v |= $mask;)?
                v.save(s);
                $($(self.$g.save(s);)*)?
                $(self.$more_save(s);)?
            }
            fn load(&mut self, r: &mut dyn Source) {
                $(let _record_len = { let _ = $mask; r.remaining() };)?
                $(self.$f.load(r);)*
                let d = <$t>::DEFAULT;
                let mut v = 0u8;
                let mut _i = 0;
                $(v |= ((self.$b != d.$b) as u8) << _i; _i += 1;)*
                v.load(r);
                let mut _i = 0;
                $(self.$b = d.$b ^ (v >> _i & 1 != 0); _i += 1;)*
                $($(self.$g.load(r);)*)?
                $(self.$more_load(r, v);)?
                $(if v & $mask != $mask { self.$upgrade(_record_len, v); })?
            }
        }
    };
    ($t:ty { $($f:ident),* $(,)? }) => {
        impl Persist for $t {
            fn save(&self, s: &mut dyn Sink) {
                $(self.$f.save(s);)*
            }
            fn load(&mut self, r: &mut dyn Source) {
                $(self.$f.load(r);)*
            }
        }
    };
}

persist!(crate::data::Pos { lat, lon });
persist!(XbCfg { side1, side2, power, timeout_10s, hang_ds, flags });
persist!(HfMem { freq, mode, step, bw, agc, lna, bfo, recent, bands, band_bfo });
/// A slot's settings. Split rides in the reverse byte (bit 0 reverse, bit 1 split) so the record keeps its
/// length and older records (0 or 1 there) read as not split.
impl Persist for SlotCfg {
    fn save(&self, s: &mut dyn Sink) {
        self.mode.save(s);
        self.narrow.save(s);
        self.rx_tone.save(s);
        self.tx_tone.save(s);
        self.offset.save(s);
        self.power.save(s);
        self.step.save(s);
        self.squelch.save(s);
        self.busy.save(s);
        (self.reverse as u8 | (self.split as u8) << 1).save(s);
    }
    fn load(&mut self, r: &mut dyn Source) {
        self.mode.load(r);
        self.narrow.load(r);
        self.rx_tone.load(r);
        self.tx_tone.load(r);
        self.offset.load(r);
        self.power.load(r);
        self.step.load(r);
        self.squelch.load(r);
        self.busy.load(r);
        let mut f = self.reverse as u8 | (self.split as u8) << 1;
        f.load(r);
        (self.reverse, self.split) = (f & 1 != 0, f & 2 != 0);
        self.fold_bw(); // VFO-20: a saved FM + narrow reads as NFM
    }
}

impl Settings {
    fn save_more(&self, s: &mut dyn Sink) {
        self.pocsag_named.save(s);
        self.air_freq.save(s);
        self.email_more.save(s);
        self.permit_on.save(s);
        self.permit_hz.save(s);
        self.permit_ms.save(s);
        self.ptt_b.save(s); self.dim.save(s); self.dim_off.save(s);
        self.tx_hpf.save(s); self.preemph.save(s); self.rx_hpf.save(s); self.deemph.save(s);
        self.spk_gain.save(s); self.permit_vol.save(s); self.rx_gate.save(s);
    }
    fn load_more(&mut self, r: &mut dyn Source, flags: u8) {
        // Dipole keeps Named only in its own byte. Ferrite stores it in flag bit 6 and
        // starts this tail with Airband instead. The marker selects the source format.
        if flags & 0x80 != 0 { self.pocsag_named.load(r); }
        self.air_freq.load(r);
        self.email_more.load(r);
        self.permit_on.load(r);
        self.permit_hz.load(r);
        self.permit_ms.load(r);
        self.ptt_b.load(r); self.dim.load(r); self.dim_off.load(r);
        self.tx_hpf.load(r); self.preemph.load(r); self.rx_hpf.load(r); self.deemph.load(r);
        self.spk_gain.load(r); self.permit_vol.load(r); self.rx_gate.load(r);
    }
}
/// The settings record's fields, in their order: `$m!(Type { ... } bits { ... } then { ... })`. One list for the
/// table the radio saves and loads by ([`SETTINGS`]) and, in the tests, the field-by-field [`persist!`] it replaced.
macro_rules! settings_fields {
    ($m:ident, $t:ty) => {
        $m! { $t {
            callsign, owner, boot_card, region, extend_tx, extend_warned, tz, clock, clock_gps, units,
            layout, theme, pin_mode, pin, pin_len, pin_misses, pin_wait, bt, same, fm_freq, fm_step,
            fm_agc, fm_monitor, setup_done, home_ch, xb, hf, cable_port, coord_fmt, fixed_on, fixed,
            fixed_alt, same_codes, scope_bars, scope_step, scope_dwell, scope_trig, scope_line, scope_wf,
            scope_mode, spare_colour, aprs_mode, predictive, lpm, lpm_below, spare_tokens, backlight,
            keypad_light, leds, auto_off, auto_lock, dtmf_sidetone, arrival_tone,
        } bits {
            show_hidden, chan_only, cable_log, aprs_fixed, scan_tx, acars_text, channel_sql,
        } then {
            pon, pon_text, tone_level, scan_resume, scan_prio, tail_mode, tail_phase, end_tone, dtmf_ms,
            dtmf_delay, cw_id, gps, gps_rxtx, arrival, kiss_port, pocsag_on, pocsag_freq, pocsag_cap,
            popups, key_beep, beep_vol, alert_tones, vox, vox_level, vox_tail, fm_sleep, brightness,
            brightness_night, tx_light, wake_on, spare_temp, mic_gain, tx_timeout, menu_timeout,
            pause_time, spare_lock, busy_default, smeter_dbm, ch_display, scan_down, scan_return_hit,
            msg_vol, mcu_fixed, sq_chip_old, aprs_mute, dtmf_rx, aprs_share, local, sat_min_el,
            decode_log, sq_soft, tracker, kiss_via, mic_v2, pocsag_fast, acars_freq, resume_tool,
            theme_color,
        } upgrade 0x80 => software_sql_default extension save_more, load_more }
    };
}

impl Persist for Settings {
    fn save(&self, s: &mut dyn Sink) {
        // SAFETY: SETTINGS is Settings' own table (built by `fields!` from its fields, each by `offset_of!`).
        unsafe { table_save((self as *const Settings).cast(), (&Settings::DEFAULT as *const Settings).cast(), &SETTINGS, s) }
        self.save_more(s);
    }
    fn load(&mut self, r: &mut dyn Source) {
        let len = r.remaining();
        // SAFETY: as in `save`.
        let flags = unsafe { table_load((self as *mut Settings).cast(), (&Settings::DEFAULT as *const Settings).cast(), &SETTINGS, r) };
        self.load_more(r, flags);
        if flags & 0x80 == 0 { self.software_sql_default(len, flags); }
    }
}

// ---- Persisting by a table (ferrite#470: the settings' ~130 fields saved and loaded by one loop, not by code per
// field: about 3 KB less) ----

/// One field of a table: where it is in its struct and how it is stored. `code` is the kind (top 3 bits) and the
/// size of one element in bytes, or for [`K_SUB`] the nested struct's index in [`SUBS`] (low 5 bits); `n` is the
/// number of elements (an array's length, 1 for a plain field), or for [`K_FLAGS`] the bools after it in the table.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Field {
    off: u16,
    code: u8,
    n: u8,
}

/// Little-endian bytes, as `to_le_bytes`: copied as they are in memory (the radio and the hosts are little-endian).
const K_BYTES: u8 = 0;
/// A bool: one byte, 0 or 1; a stored byte loads as `!= 0`.
const K_BOOL: u8 = 1;
/// An `Option<u16>`: 2 bytes, 0xFFFF none (as its [`Persist`]).
const K_OPT16: u8 = 2;
/// A nested struct, by its own table ([`SUBS`]).
const K_SUB: u8 = 3;
/// The flag byte: the `n` bools after it, bit 0 first, each "differs from the type's DEFAULT" (see [`persist!`]).
const K_FLAGS: u8 = 4;
const _: () = assert!(cfg!(target_endian = "little"));

/// A type a table can hold, with its [`Field::code`] and element count.
pub(crate) trait Leaf {
    const CODE: u8;
    const N: u8 = 1;
}

macro_rules! leaf {
    ($($t:ty),*) => {$(
        impl Leaf for $t {
            const CODE: u8 = K_BYTES << 5 | core::mem::size_of::<$t>() as u8;
        }
    )*};
}
leaf!(u8, i8, u16, i16, u32, i32);

impl Leaf for bool {
    const CODE: u8 = K_BOOL << 5 | 1;
}

impl Leaf for Option<u16> {
    const CODE: u8 = K_OPT16 << 5 | 2;
}

impl<const N: usize> Leaf for Text<N> {
    const CODE: u8 = {
        assert!(N < 32 && core::mem::size_of::<Text<N>>() == N && core::mem::offset_of!(Text<N>, 0) == 0);
        K_BYTES << 5 | N as u8
    };
}

/// An array: its elements one after another, each loaded on its own (a short record loads the ones it has).
impl<T: Leaf, const N: usize> Leaf for [T; N] {
    const CODE: u8 = {
        // plain bytes or bools only: their stride is their size
        assert!(T::N == 1 && (T::CODE >> 5 == K_BYTES || T::CODE >> 5 == K_BOOL) && N < 256);
        assert!((T::CODE & 31) as usize == core::mem::size_of::<T>());
        T::CODE
    };
    const N: u8 = N as u8;
}

/// The nested structs' tables, each by its index ([`K_SUB`]): their [`Leaf`] and their table made together.
macro_rules! subs {
    ($($i:literal => $t:ty { $($f:ident),* $(,)? }),* $(,)?) => {
        $(impl Leaf for $t {
            const CODE: u8 = K_SUB << 5 | $i;
        })*
        /// The nested structs' tables, by their [`K_SUB`] index.
        #[cfg_attr(target_os = "none", link_section = ".slow_rodata")]
        static SUBS: [&[Field]; [$($i),*].len()] = [$(&[$(field::<$t, _>(|s| &s.$f, core::mem::offset_of!($t, $f))),*]),*];
        const _: () = { let mut k = 0; $(assert!($i == k); k += 1;)* let _ = k; };
    };
}
subs! {
    0 => crate::data::Pos { lat, lon },
    1 => XbCfg { side1, side2, power, timeout_10s, hang_ds, flags },
    2 => HfMem { freq, mode, step, bw, agc, lna, bfo, recent, bands, band_bfo },
}

/// A field of `S` at `off`: its type `T` (from the accessor) gives its kind. Type-checked: the accessor names the
/// same field as the offset (`fields!`).
const fn field<S, T: Leaf>(_: fn(&S) -> &T, off: usize) -> Field {
    assert!(off <= u16::MAX as usize);
    Field { off: off as u16, code: T::CODE, n: T::N }
}

/// A bool of the flag byte.
const fn flag<S>(_: fn(&S) -> &bool, off: usize) -> Field {
    assert!(off <= u16::MAX as usize);
    Field { off: off as u16, code: K_BOOL << 5 | 1, n: 1 }
}

/// The table of `persist!`'s three-part form: the fields, the flag byte and its bools, the fields after it.
macro_rules! fields {
    ($t:ty { $($f:ident),* $(,)? } bits { $($b:ident),* $(,)? } then { $($g:ident),* $(,)? } $($tail:tt)*) => {
        [
            $(field::<$t, _>(|s| &s.$f, core::mem::offset_of!($t, $f)),)*
            Field { off: 0x80, code: K_FLAGS << 5, n: { let n = [$(stringify!($b)),*].len(); assert!(n <= 8); n as u8 } },
            $(flag::<$t>(|s| &s.$b, core::mem::offset_of!($t, $b)),)*
            $(field::<$t, _>(|s| &s.$g, core::mem::offset_of!($t, $g)),)*
        ]
    };
}

/// The number of entries `fields!` makes.
macro_rules! fields_len {
    ($t:ty { $($f:ident),* $(,)? } bits { $($b:ident),* $(,)? } then { $($g:ident),* $(,)? } $($tail:tt)*) => {
        [$(stringify!($f),)* "flags", $(stringify!($b),)* $(stringify!($g),)*].len()
    };
}

/// The settings record's table. Read only when the settings are saved or loaded: slow flash.
#[cfg_attr(target_os = "none", link_section = ".slow_rodata")]
static SETTINGS: [Field; settings_fields!(fields_len, Settings)] = settings_fields!(fields, Settings);

/// What `persist!` saves, by `t`: the struct at `base`, its type's DEFAULT at `dflt` (for the flag byte).
///
/// # Safety
/// `t` is the table of the struct `base` and `dflt` point to.
#[inline(never)]
unsafe fn table_save(base: *const u8, dflt: *const u8, t: &[Field], s: &mut dyn Sink) {
    let mut i = 0;
    while i < t.len() {
        let f = t[i];
        let (off, size, n) = (f.off as usize, (f.code & 31) as usize, f.n as usize);
        // SAFETY: the table's offsets and kinds are its struct's fields' (`field`, `offset_of!`)
        unsafe {
            match f.code >> 5 {
                K_SUB => table_save(base.add(off), dflt.add(off), SUBS[size], s),
                K_OPT16 => base.add(off).cast::<Option<u16>>().read().save(s),
                K_FLAGS => {
                    let mut v = f.off as u8;
                    for (j, e) in t[i + 1..i + 1 + n].iter().enumerate() {
                        v |= ((*base.add(e.off as usize) != *dflt.add(e.off as usize)) as u8) << j;
                    }
                    s.put(&[v]);
                    i += n;
                }
                // bytes, and a bool's 0 or 1
                _ => (0..n).for_each(|k| s.put(core::slice::from_raw_parts(base.add(off + k * size), size))),
            }
        }
        i += 1;
    }
}

/// What `persist!` loads, by `t`: each field (each array element) from the bytes it takes; one past the record's
/// end keeps its current value.
///
/// # Safety
/// `t` is the table of the struct `base` and `dflt` point to.
#[inline(never)]
unsafe fn table_load(base: *mut u8, dflt: *const u8, t: &[Field], r: &mut dyn Source) -> u8 {
    let mut flags = 0;
    let mut i = 0;
    while i < t.len() {
        let f = t[i];
        let (off, size, n) = (f.off as usize, (f.code & 31) as usize, f.n as usize);
        // SAFETY: the table's offsets and kinds are its struct's fields' (`field`, `offset_of!`); a bool is written
        // 0 or 1 only
        unsafe {
            match f.code >> 5 {
                K_SUB => { table_load(base.add(off), dflt.add(off), SUBS[size], r); },
                K_OPT16 => {
                    let p = base.add(off).cast::<Option<u16>>();
                    let mut v = p.read();
                    v.load(r);
                    p.write(v);
                }
                K_FLAGS => {
                    let bits = &t[i + 1..i + 1 + n];
                    let mut v = 0u8;
                    for (j, e) in bits.iter().enumerate() {
                        v |= ((*base.add(e.off as usize) != *dflt.add(e.off as usize)) as u8) << j;
                    }
                    v.load(r);
                    flags = v;
                    for (j, e) in bits.iter().enumerate() {
                        *base.add(e.off as usize) = *dflt.add(e.off as usize) ^ (v >> j & 1);
                    }
                    i += n;
                }
                kind => {
                    let mut b = [0u8; 31];
                    for k in 0..n {
                        if r.take(&mut b[..size]) {
                            if kind == K_BOOL {
                                b[0] = (b[0] != 0) as u8;
                            }
                            core::ptr::copy_nonoverlapping(b.as_ptr(), base.add(off + k * size), size);
                        }
                    }
                }
            }
        }
        i += 1;
    }
    flags
}

#[cfg(test)]
pub(crate) const PERMIT_BYTES: usize = 1 + 4 * ferrite_core::permit::SLOTS;

/// KEY-7.7, DISP-15.8, DISP-15.9, SND-15: the bytes after the talk permit (0 9 1 4's PTT B, 0 7 4 6's Dim, 0 7 4 7's
/// time, then 0 8 8 6 to 0 8 8 9's four filters), a byte each, and the bytes after them ([`SPK_GAIN_BYTES`], then [`BYTES_0915`]): a test
/// that cuts a record to an older one's length cuts these too.
#[cfg(test)]
pub(crate) const KEYS_DIM_AF_BYTES: usize = 7 + SPK_GAIN_BYTES + BYTES_0915;

/// VOX-15.4: 0 8 3 2's Speaker mic gain, a byte after the audio filters (0.9.15's block follows).
#[cfg(test)]
pub(crate) const SPK_GAIN_BYTES: usize = 1;

/// 0.9.15's block: 0 7 5 8's talk permit volume (TONE-21.5) and 0 7 5 9's noise gate (SND-16), a byte each, after
/// the filters (counted in [`KEYS_DIM_AF_BYTES`] too, so a test that cuts back to the talk permit cuts them).
#[cfg(test)]
pub(crate) const BYTES_0915: usize = 2;

/// The format of [`App::save_state`]; a reader of a different one keeps the defaults. 2 (decision 333): a slot's
/// zone is 2 bytes; version 1's one byte (255 no zone, 254 Local) still reads, so a settings record copied over
/// from layout 2 by Console's update keeps its slots.
pub const STATE_VERSION: u8 = 2;

/// Largest native settings-and-state payload, including every optional Dipole extension.
/// The record format still accepts 1 KiB; this bounds the store's working buffer.
pub const MAX_SAVED_PAYLOAD: usize = 774;

/// Dipole's extension is identified independently of the upstream state. The common Watch byte stays
/// stock-compatible (A+B+C); version 1's 21-byte body holds ten LP bindings and the extra Zone flag.
const DIPOLE_HEADER: [u8; 8] = [b'D', b'P', b'L', b'E', 1, 21, 0, 0];
/// Optional additional Watch choice. Older Dipole readers retain LPs and fall back to active-slot only.
const WATCH_HEADER: [u8; 8] = [b'D', b'P', b'L', b'W', 1, 1, 0, 0];
/// Last enabled Watch mode when Off. An optional tail leaves all existing record offsets intact.
const WATCH_RESUME_HEADER: [u8; 8] = [b'D', b'P', b'L', b'R', 1, 1, 0, 0];
/// Optional tuning intervals; old readers ignore this tail and keep all earlier fields.
const TUNING_HEADER: [u8; 8] = [b'D', b'P', b'L', b'T', 1, 3, 0, 0];
const SQL_HEADER: [u8; 8] = [b'D', b'P', b'L', b'S', 1, 18, 0, 0];
const RECEIVE_HEADER: [u8; 8] = [b'D', b'P', b'L', b'F', 1, 2, 0, 0];
const SCOPE_HEADER: [u8; 8] = [b'D', b'P', b'L', b'X', 1, crate::scope_prefs::BYTES as u8, 0, 0];
const ZONE_AFTER_RX_HEADER: [u8; 8] = [b'D', b'P', b'L', b'Z', 1, 1, 0, 0];
const SCOPE_AUDIO_HEADER: [u8; 8] = [b'D', b'P', b'L', b'G', 1, 1, 0, 0];

impl App {
    /// The App's part of what survives a power cycle: the active slot, watch, Battery Save and each slot (VFO or
    /// channel mode, its VFO, the VFO's settings and band memories, its zone and position, the channel it is
    /// on). The radio-wide [`Settings`] are saved apart, as the boot screen needs them before the App exists.
    pub fn save_state(&self, s: &mut dyn Sink) {
        STATE_VERSION.save(s);
        (SLOTS as u8).save(s);
        self.active.save(s);
        (if self.watch == crate::zonewatch::ONLY { 0 } else { self.watch.min(2) }).save(s);
        self.bsave.save(s);
        for (i, current) in self.slots.iter().enumerate() {
            let sl = self.zone_watch.saved_slot(i as u8, current);
            sl.vfo_mode.save(s);
            sl.vfo.save(s);
            sl.cfg.save(s);
            sl.mem.save(s);
            sl.zone.save(s);
            sl.pos.save(s);
            sl.ch.map(|c| c.num).save(s);
        }
        s.put(&DIPOLE_HEADER);
        self.lp_shortcuts.save(s);
        (self.watch == crate::zonewatch::MODE).save(s);
        if self.watch == crate::zonewatch::ONLY {
            s.put(&WATCH_HEADER);
            self.watch.save(s);
        } else if self.watch == 0 && self.watch_resume > 1 {
            s.put(&WATCH_RESUME_HEADER);
            self.watch_resume.save(s);
        }
        if self.tuning != crate::tuning::Tuning::DEFAULT {
            s.put(&TUNING_HEADER);
            s.put(&self.tuning.bytes());
        }
        if self.sql_config != ferrite_core::adaptive_sql::Config::DEFAULT {
            s.put(&SQL_HEADER);
            s.put(&self.sql_config.bytes());
        }
        if self.receive_prefs != crate::receive_prefs::ReceivePrefs::DEFAULT {
            s.put(&RECEIVE_HEADER);
            s.put(&self.receive_prefs.bytes());
        }
        if self.scope_reserved != crate::scope_prefs::RESERVED_DEFAULT || self.hf_scope_cfg != ferrite_core::msg::HfScopeCfg::DEFAULT {
            s.put(&SCOPE_HEADER);
            s.put(&self.scope_prefs_bytes());
        }
        if self.zone_stay {
            s.put(&ZONE_AFTER_RX_HEADER);
            true.save(s);
        }
        if self.scope_sql {
            s.put(&SCOPE_AUDIO_HEADER);
            true.save(s);
        }
    }

    /// The saved state back, at power on before the first draw. A slot on a channel reads that channel from the
    /// store again (edits not saved to it are gone, as on the radio); a channel that no longer exists leaves the
    /// slot on its VFO. Then the radio gets every slot again.
    pub fn restore_state(&mut self, r: &mut dyn Source, store: &impl ChannelStore) {
        let (mut ver, mut n) = (0u8, 0u8);
        ver.load(r);
        n.load(r);
        if !(1..=STATE_VERSION).contains(&ver) || n as usize != SLOTS {
            self.state_readonly = true;
            return;
        }
        // MODE-6.5: everything App::new queued for the Radio task goes again below; its copies would overflow the
        // queue at power-on and push out the settings that matter (the active slot, the watch set, the APRS slot).
        self.out.q = ferrite_core::cmdq::CmdRing::new();
        self.active.load(r);
        self.active %= SLOTS as u8;
        self.watch.load(r);
        self.watch %= 3;
        self.bsave.load(r);
        self.bsave %= 4;
        for sl in &mut self.slots {
            sl.vfo_mode.load(r);
            sl.vfo.load(r);
            sl.cfg.load(r);
            sl.mem.load(r);
            if ver == 1 {
                let mut z = 0u8;
                z.load(r);
                sl.zone = match z {
                    255 => crate::chan::NO_ZONE,
                    254 => crate::local::LOCAL,
                    z => z as crate::chan::ZoneId,
                };
            } else {
                sl.zone.load(r);
            }
            sl.pos.load(r);
            let mut num: Option<u16> = None;
            num.load(r);
            sl.ch = None;
            if let Some((c, pos)) = num.and_then(|n| store.by_num(n)) {
                (sl.ch, sl.zone, sl.pos) = (Some(c), c.zone, pos);
            } else {
                sl.vfo_mode = true;
            }
        }
        self.lp_shortcuts = [0; 10];
        self.watch_resume = 1;
        self.tuning = crate::tuning::Tuning::DEFAULT;
        self.receive_prefs = crate::receive_prefs::ReceivePrefs::DEFAULT;
        self.zone_stay = false;
        self.scope_sql = false;
        self.scope_reserved = crate::scope_prefs::RESERVED_DEFAULT;
        self.hf_scope_cfg = ferrite_core::msg::HfScopeCfg::DEFAULT;
        self.sql_config = ferrite_core::adaptive_sql::Config::DEFAULT;
        self.state_readonly = false;
        let mut head = [0; 8];
        if r.take(&mut head) {
            if head[..4] == DIPOLE_HEADER[..4] {
                let mut body = [0; 21];
                if head == DIPOLE_HEADER && r.take(&mut body) {
                    self.lp_shortcuts.load(&mut SliceSource(&body[..20]));
                    if self.watch == 2 && body[20] == 1 { self.watch = crate::zonewatch::MODE; }
                    let mut header = [0; 8];
                    while r.take(&mut header) {
                        if header == WATCH_HEADER || header == WATCH_RESUME_HEADER {
                            let mut mode = [0];
                            if !r.take(&mut mode) { self.state_readonly = true; break; }
                            if self.watch == 0 {
                                if header == WATCH_HEADER && mode[0] == crate::zonewatch::ONLY {
                                    self.watch = crate::zonewatch::ONLY;
                                } else if header == WATCH_RESUME_HEADER && (1..=4).contains(&mode[0]) {
                                    self.watch_resume = mode[0];
                                }
                            }
                        } else if header == SCOPE_AUDIO_HEADER {
                            let mut value = [0];
                            if !r.take(&mut value) || value[0] > 1 { self.state_readonly = true; break; }
                            self.scope_sql = value[0] != 0;
                        } else if header == ZONE_AFTER_RX_HEADER {
                            let mut value = [0];
                            if !r.take(&mut value) { self.state_readonly = true; break; }
                            if value[0] > 1 { self.state_readonly = true; break; }
                            self.zone_stay = value[0] != 0;
                        } else if header == TUNING_HEADER {
                            let mut values = [0; 3];
                            if !r.take(&mut values) { self.state_readonly = true; break; }
                            if let Some(tuning) = crate::tuning::Tuning::parse(&values) { self.tuning = tuning; }
                            else { self.state_readonly = true; }
                        } else if header == SCOPE_HEADER {
                            let mut values = [0; crate::scope_prefs::BYTES];
                            if !r.take(&mut values) { self.state_readonly = true; break; }
                            if let Some((reserved, hf)) = crate::scope_prefs::parse(&values) {
                                self.scope_reserved = reserved;
                                self.hf_scope_cfg = hf;
                            } else { self.state_readonly = true; }
                        } else if header == RECEIVE_HEADER {
                            let mut values = [0; 2];
                            if !r.take(&mut values) { self.state_readonly = true; break; }
                            if let Some(prefs) = crate::receive_prefs::ReceivePrefs::parse(&values) { self.receive_prefs = prefs; }
                            else { self.state_readonly = true; }
                        } else if header == SQL_HEADER {
                            let mut values = [0; ferrite_core::adaptive_sql::CONFIG_LEN];
                            if !r.take(&mut values) { self.state_readonly = true; break; }
                            if let Some(config) = ferrite_core::adaptive_sql::Config::parse(&values) { self.sql_config = config; }
                            else { self.state_readonly = true; }
                        } else {
                            self.state_readonly = true;
                            break;
                        }
                    }
                    if r.take(&mut [0]) { self.state_readonly = true; }
                } else { self.state_readonly = true; }
            } else if ver == 2 {
                // Released Dipole used exactly twenty untagged bytes. Accept only that exact tail,
                // never a prefix of a longer, unknown upstream extension. Invalid targets keep defaults.
                let mut legacy = [0; 20];
                legacy[..8].copy_from_slice(&head);
                let mut extra = [0];
                if r.take(&mut legacy[8..]) && !r.take(&mut extra) {
                    let mut bindings = [0u16; 10];
                    bindings.load(&mut SliceSource(&legacy));
                    if bindings.iter().all(|b| *b == 0 || crate::screens::shortcut::binding_path(*b).is_some()) {
                        self.lp_shortcuts = bindings;
                    } else { self.state_readonly = true; }
                } else { self.state_readonly = true; }
            } else { self.state_readonly = true; }
        } else if r.take(&mut [0]) { self.state_readonly = true; }
        for binding in &mut self.lp_shortcuts {
            if crate::screens::shortcut::binding_path(*binding).is_none() {
                *binding = 0;
            }
        }
        if self.watch != 0 { self.watch_resume = self.watch; }
        self.out.push(RadioCmd::ScanAmDwell(self.tuning.am_dwell_ms));
        self.out.push(RadioCmd::ScanAmFast(self.receive_prefs.am_fast));
        for s in 0..SLOTS as u8 {
            self.send_slot(s);
        }
        self.out.push(RadioCmd::Active(self.active));
        self.out.push(RadioCmd::Watch(self.watch_mask()));
        self.send_aprs_slot();
        if self.mute != 0 {
            self.send_mute(); // APRS-15.2: C muted in APRS mode
        }
        self.c_settled();
        self.send_radio_settings();
        self.out.push(RadioCmd::BatterySave(crate::level(self.bsave)));
    }
}

/// A byte slice as a [`Source`] (tests, the simulator).
pub struct SliceSource<'a>(pub &'a [u8]);

impl Source for SliceSource<'_> {
    fn remaining(&self) -> Option<usize> { Some(self.0.len()) }
    fn take(&mut self, out: &mut [u8]) -> bool {
        if self.0.len() < out.len() {
            return false;
        }
        let (a, b) = self.0.split_at(out.len());
        out.copy_from_slice(a);
        self.0 = b;
        true
    }
}

/// Counts what is saved (sizing a record before writing it).
pub struct Count(pub usize);

impl Sink for Count {
    fn put(&mut self, b: &[u8]) {
        self.0 += b.len();
    }
}

/// Settings and the slots' state from any bytes (ferrite-fuzzkit).
#[cfg(test)]
mod fuzz;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::Sample;

    struct Vec2(std::vec::Vec<u8>);
    impl Sink for Vec2 {
        fn put(&mut self, b: &[u8]) {
            self.0.extend_from_slice(b);
        }
    }

    /// The field-by-field `persist!` the settings' table replaced (ferrite#470), kept as the reference.
    mod old {
        use super::super::*;

        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct Old(pub Settings);
        impl core::ops::Deref for Old {
            type Target = Settings;
            fn deref(&self) -> &Settings {
                &self.0
            }
        }
        impl core::ops::DerefMut for Old {
            fn deref_mut(&mut self) -> &mut Settings {
                &mut self.0
            }
        }
        impl Old {
            pub const DEFAULT: Old = Old(Settings::DEFAULT);
        }
        settings_fields!(persist, Old);
    }

    fn saved(p: &dyn Persist) -> std::vec::Vec<u8> {
        let mut v = Vec2(std::vec::Vec::new());
        p.save(&mut v);
        v.0
    }

    /// ferrite#470: the settings saved and loaded by their table ([`SETTINGS`]) as by the field-by-field code it
    /// replaced: the same bytes saved, and the same settings loaded from every prefix of a record (an older,
    /// shorter one: what it lacks keeps its value), over the defaults and over settings that differ from them
    /// everywhere, from records of the defaults, of changed settings and of arbitrary bytes (bools as `!= 0`).
    #[test]
    fn the_table_saves_and_loads_as_the_fields_did() {
        let base = saved(&Settings::DEFAULT);
        // every byte changed, then whatever loading that makes of it: settings that differ from the defaults
        let bump: std::vec::Vec<u8> = base.iter().enumerate().map(|(i, b)| b.wrapping_add(1 + (i % 7) as u8)).collect();
        let mut changed = old::Old::DEFAULT;
        changed.load(&mut SliceSource(&bump));
        // arbitrary records: each flag of the flag byte set and clear among them
        let mut seed = 0x2545_F491u32;
        let mut noise = || -> std::vec::Vec<u8> {
            (0..base.len() + 8)
                .map(|_| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (seed >> 24) as u8
                })
                .collect()
        };
        let noise: std::vec::Vec<std::vec::Vec<u8>> = (0..8).map(|_| noise()).collect();
        let mut sample = crate::sample::settings();
        sample.set_callsign(b"ve3abc");
        for s in [Settings::DEFAULT, changed.0, sample] {
            assert_eq!(saved(&s), saved(&old::Old(s)), "save");
        }
        assert_ne!(changed.0, Settings::DEFAULT);
        for rec in [base.clone(), saved(&changed.0), bump].into_iter().chain(noise) {
            for start in [Settings::DEFAULT, changed.0] {
                for n in 0..=rec.len() {
                    let (mut a, mut b) = (start, old::Old(start));
                    a.load(&mut SliceSource(&rec[..n]));
                    b.load(&mut SliceSource(&rec[..n]));
                    assert!(a == b.0, "a record cut to {n} bytes loads differently");
                }
            }
        }
    }

    #[test]
    fn settings_round_trip_and_short_records_keep_defaults() {
        let mut a = crate::sample::settings();
        a.set_callsign(b"ve3abc");
        a.home_ch = Some(11);
        a.hf.bfo = -120;
        let mut v = Vec2(std::vec::Vec::new());
        a.save(&mut v);
        let mut b = Settings::DEFAULT;
        b.load(&mut SliceSource(&v.0));
        assert_eq!(a, b);
        // An older, shorter record: what it has loads, the rest stays default.
        let mut c = Settings::DEFAULT;
        c.load(&mut SliceSource(&v.0[..10]));
        assert_eq!(c.callsign, a.callsign);
        assert_eq!(c.hf, Settings::DEFAULT.hf);
    }

    #[test]
    fn channel_sql_uses_one_unused_flag_bit_without_moving_settings() {
        let mut a = Settings::DEFAULT;
        let mut old = Vec2(std::vec::Vec::new());
        a.save(&mut old);
        a.channel_sql = true;
        let mut new = Vec2(std::vec::Vec::new());
        a.save(&mut new);
        assert_eq!(old.0.len(), new.0.len());
        assert_eq!(old.0.iter().zip(&new.0).filter(|(a,b)| a != b).map(|(a,b)| a ^ b).collect::<std::vec::Vec<_>>(), [0x40]);
        let mut loaded = Settings::DEFAULT;
        loaded.load(&mut SliceSource(&new.0));
        assert!(loaded.channel_sql);
        loaded.load(&mut SliceSource(&old.0));
        assert!(!loaded.channel_sql, "older records ignore memory overrides by default");
    }

    /// The byte that held 0 9 9 3's Terminal colour (gone with the VT100 pages, decision 570) stays where it was: an
    /// older record with it on loads into the spare, changes nothing else, and saves back as read, the same length.
    #[test]
    fn old_terminal_colour_is_ignored() {
        let mut v = Vec2(std::vec::Vec::new());
        Settings::DEFAULT.save(&mut v);
        let mut on = Vec2(std::vec::Vec::new());
        Settings { spare_colour: 1, ..Settings::DEFAULT }.save(&mut on);
        assert_eq!(on.0.len(), v.0.len());
        let at: std::vec::Vec<usize> = (0..v.0.len()).filter(|&i| v.0[i] != on.0[i]).collect();
        assert_eq!(at.len(), 1, "one byte, where Terminal colour was");
        let mut b = Settings::DEFAULT;
        b.load(&mut SliceSource(&on.0));
        assert_eq!(Settings { spare_colour: 0, ..b }, Settings::DEFAULT);
        let mut x = Vec2(std::vec::Vec::new());
        b.save(&mut x);
        assert_eq!(x.0, on.0, "saved back as read");
    }

    /// KEY-14.5: the byte that held 0 9 1 2's Lock covers (decision 302) stays where it was, so the record keeps
    /// its length; a stored choice loads into the spare and changes nothing (the mode is chosen at each lock).
    #[test]
    fn old_lock_covers_is_ignored() {
        let mut v = Vec2(std::vec::Vec::new());
        Settings::DEFAULT.save(&mut v);
        let at = v.0.len() - AFTER_SPARE + 4; // mic gain, TX timeout, menu timeout, pause time, then it
        for stored in [1, 2] {
            let mut w = v.0.clone();
            w[at] = stored;
            let mut b = Settings::DEFAULT;
            b.load(&mut SliceSource(&w));
            assert_eq!(Settings { spare_lock: 0, ..b }, Settings::DEFAULT);
            let mut x = Vec2(std::vec::Vec::new());
            b.save(&mut x);
            assert_eq!(x.0, w, "saved back as read, the same length");
        }
    }

    /// Decision 112: the byte that held 0 9 7 4's MCU temperature offset (SBAR-21, withdrawn) stays where it was,
    /// so the record keeps its layout (settings added since come after it: 0 8 3's mic gain); an old offset still
    /// in it loads into the spare and changes nothing.
    #[test]
    fn old_mcu_temp_offset_is_ignored() {
        let mut v = Vec2(std::vec::Vec::new());
        Settings::DEFAULT.save(&mut v);
        let n = v.0.len() - AFTER_SPARE;
        assert_eq!(v.0[n - 1], 0, "the spare");
        v.0[n - 1] = (-5i8) as u8; // an offset of -5 saved by the firmware that had it
        let mut b = Settings::DEFAULT;
        b.load(&mut SliceSource(&v.0));
        assert_eq!(Settings { spare_temp: 0, ..b }, Settings::DEFAULT);
    }

    /// The bytes saved after the spare: 0 8 3's mic gain, 0 8 1's timeout, then the eight settings wired in
    /// decision 243 (menu timeout to scan return), 0 7 5 6's message volume, 0 9 9 3's MCU clock (PWR-26.5), 0 9
    /// 5's squelch (SQL-18.3), 0 5 9 6's APRS mute, 0 4 3's DTMF decode, 0 5 9 7's shared VHF (WATCH-17.3), 0 2
    /// 5's Local zone (CHAN-34), the satellite list's minimum elevation (SAT-22) and 0 5 9 8's decode log
    /// (APRS-56), a byte each; then 0 9 5's squelch again at the end (SQL-18.3, SQL-18.7: the old byte is ignored);
    /// then 0 5 3's Tracker and 0 5 8's KISS port (APRS-29.2, KISS-6.1), 0.9.6's mark (VOX-15.1), 0 4 2 5's speed
    /// (DEC-23), the ACARS frequency (ACARS-3) and the tool to reopen (BOOT-19); then 0 7 1 2's colour (DISP-18.2); then 0 7 3 4's airband
    /// display (VFO-18.3); then the e-mail's characters 21 to 40 (SETUP-11, ferrite#378); then 0 7 5 7's talk
    /// permit (TONE-21); then PTT B, Dim and the audio filters (KEY-7.7, DISP-15.8, SND-15), last.
    const AFTER_SPARE: usize = 29 + EMAIL_MORE + PERMIT_BYTES + KEYS_DIM_AF_BYTES;

    /// The bytes of the e-mail's rest at the record's end (SETUP-11, ferrite#378).
    const EMAIL_MORE: usize = 20;

    /// SETUP-11, ferrite#378: a record from before the e-mail's rest (it ends at 0 7 3 4's byte) loads the owner
    /// card's name, phone and e-mail unchanged, a 20-character e-mail too; a 40-character e-mail round-trips, its
    /// first 20 where the e-mail always was.
    #[test]
    fn setup_11_old_owner_card_loads_and_a_40_character_email_round_trips() {
        let mut a = Settings::DEFAULT;
        a.set_owner_line(0, b"Sam Fernandez Junior");
        a.set_owner_line(1, b"+1 604 555 0142");
        a.set_owner_line(2, b"va7fer@example.org12"); // 20: the most a 0.9.9 radio held
        let mut v = Vec2(std::vec::Vec::new());
        a.save(&mut v);
        let old = &v.0[..v.0.len() - EMAIL_MORE - PERMIT_BYTES - KEYS_DIM_AF_BYTES]; // as the firmware before this saved it
        let mut b = Settings::DEFAULT;
        b.load(&mut SliceSource(old));
        assert_eq!(b, a, "the old record's card loads unchanged");
        for i in 0..3 {
            assert_eq!(b.owner_line(i), a.owner_line(i));
        }
        assert_eq!(b.owner_line(2).as_bytes(), b"va7fer@example.org12");

        let long = b"firstname.lastname@mail.example-club.org"; // 40
        assert_eq!(long.len(), 40);
        a.set_owner_line(2, long);
        let mut w = Vec2(std::vec::Vec::new());
        a.save(&mut w);
        assert_eq!(w.0.len(), v.0.len(), "the same length: the rest has its bytes either way");
        assert_eq!(w.0[..old.len()].iter().zip(old).filter(|(x, y)| x != y).count(), 20, "only the e-mail's first 20 changed in place");
        let mut c = Settings::DEFAULT;
        c.load(&mut SliceSource(&w.0));
        assert_eq!(c.owner_line(2).as_bytes(), long);
        assert_eq!(c.owner_line(0).as_bytes(), b"Sam Fernandez Junior");
        // the firmware before this reads the first 20 of it
        let mut d = Settings::DEFAULT;
        d.load(&mut SliceSource(&w.0[..old.len()]));
        assert_eq!(d.owner_line(2).as_bytes(), &long[..20]);
        // a shorter e-mail written over the long one leaves nothing of it behind
        c.set_owner_line(2, b"a@b.ca");
        assert_eq!((c.owner_line(2).as_bytes(), c.email_more), (&b"a@b.ca"[..], Text::EMPTY));
        c.set_owner_line(2, &[b'x'; 50]);
        assert_eq!(c.owner_line(2).len(), 40, "cut at 40");
        c.set_owner_line(0, &[b'x'; 30]);
        assert_eq!(c.owner_line(0).len(), 20, "the name stays 20");
    }

    /// APRS-29.2, KISS-6.1: 0 5 3's Tracker and 0 5 8's KISS port are saved; a record from before them (0.9.5) loads
    /// with Tracker off and the port Bluetooth, so no radio starts beaconing on its own after the update.
    #[test]
    fn tracker_and_kiss_port_round_trip() {
        let a = Settings { tracker: true, kiss_via: 1, ..Settings::DEFAULT };
        let mut v = Vec2(std::vec::Vec::new());
        a.save(&mut v);
        let mut b = Settings::DEFAULT;
        b.load(&mut SliceSource(&v.0));
        assert_eq!((b.tracker, b.kiss_via, b.aprs_select()), (true, 1, 1));
        let mut old = Settings::DEFAULT;
        old.load(&mut SliceSource(&v.0[..v.0.len() - 9 - EMAIL_MORE - PERMIT_BYTES - KEYS_DIM_AF_BYTES])); // 0.9.5's: no Tracker, KISS port, 0.9.6 mark, 0 4 2 5, ACARS frequency, tool or colour
        assert_eq!((old.tracker, old.kiss_via, old.aprs_select()), (false, 2, 0));
    }

    /// GPS-1.4: a radio keeps the setting it has. 0 6 1's byte is where the old on/off bool was, with Off and On
    /// its 0 and 1 and Auto 2: an old record set to Off reads Off, one set to On reads On, the record's length is
    /// unchanged, and a value out of range reads Auto.
    #[test]
    fn old_gps_on_off_is_kept() {
        use crate::settings::{GPS_AUTO, GPS_OFF, GPS_ON};
        let save = |gps: u8| {
            let mut v = Vec2(std::vec::Vec::new());
            Settings { gps, ..Settings::DEFAULT }.save(&mut v);
            v.0
        };
        let (off, on, auto) = (save(GPS_OFF), save(GPS_ON), save(GPS_AUTO));
        assert_eq!((on.len(), auto.len()), (off.len(), off.len()), "the record's length stays");
        let at = off.iter().zip(&on).position(|(a, b)| a != b).unwrap();
        assert_eq!((off[at], on[at], auto[at]), (false as u8, true as u8, 2), "as the old bool saved Off and On");
        for (rec, want) in [(&off, GPS_OFF), (&on, GPS_ON), (&auto, GPS_AUTO)] {
            let mut b = Settings::DEFAULT;
            b.load(&mut SliceSource(rec));
            assert_eq!(b.gps, want);
        }
        let mut b = Settings::DEFAULT;
        b.load(&mut SliceSource(&on[..at]));
        assert_eq!(b.gps, GPS_AUTO, "a record from before the byte: the default, Auto");
        let mut w = on.clone();
        w[at] = 7;
        b.load(&mut SliceSource(&w));
        b.sanitize();
        assert_eq!(b.gps, GPS_AUTO, "out of range: Auto");
    }

    /// A scan priority period past 0 1 3's choices (a damaged record) loads as the default (found by fuzzing).
    #[test]
    fn scan_priority_out_of_range_loads_as_the_default() {
        for (v, want) in [(5u8, 5u8), (6, Settings::DEFAULT.scan_prio), (195, Settings::DEFAULT.scan_prio)] {
            let mut b = Settings { scan_prio: v, ..Settings::DEFAULT };
            b.sanitize();
            assert_eq!(b.scan_prio, want, "{v}");
        }
    }

    /// VFO-18.3: 0 7 3 5's airband display is saved, and a record from before it (0.9.10's) loads the ICAO
    /// channel names, as before, with every other setting as saved.
    /// SCOPE-6 (decision 533): the waterfall is on for a new radio, but it has its own byte in the record, so a
    /// radio that saved it off still loads it off, and on stays on.
    #[test]
    fn scope_6_a_saved_waterfall_choice_survives_the_new_default() {
        const { assert!(Settings::DEFAULT.scope_wf, "on out of the box") };
        for saved in [false, true] {
            let mut v = Vec2(std::vec::Vec::new());
            Settings { scope_wf: saved, ..Settings::DEFAULT }.save(&mut v);
            let mut b = Settings::DEFAULT;
            b.load(&mut SliceSource(&v.0));
            assert_eq!(b.scope_wf, saved);
        }
    }

    #[test]
    fn vfo_18_3_the_airband_display_round_trips() {
        let mut v = Vec2(std::vec::Vec::new());
        Settings { air_freq: true, theme_color: 2, ..Settings::DEFAULT }.save(&mut v);
        let mut b = Settings::DEFAULT;
        b.load(&mut SliceSource(&v.0));
        assert!(b.air_freq, "saved and loaded");
        let mut old = Settings::DEFAULT;
        old.load(&mut SliceSource(&v.0[..v.0.len() - 1 - EMAIL_MORE - PERMIT_BYTES - KEYS_DIM_AF_BYTES])); // before 0 7 3 5's byte
        assert!(!old.air_freq, "an older record shows the channel names");
        assert_eq!(old.theme_color, 2, "the settings before it load as saved");
    }

    /// DISP-18.2: 0 7 3 4's colour is saved, a record from before it loads Phosphor, and a damaged one loads as
    /// the default.
    #[test]
    fn disp_18_2_the_colour_round_trips() {
        let mut v = Vec2(std::vec::Vec::new());
        Settings { theme: ferrite_ui::theme::COLOR, theme_color: 5, ..Settings::DEFAULT }.save(&mut v);
        let mut b = Settings::DEFAULT;
        b.load(&mut SliceSource(&v.0));
        assert_eq!((b.theme, b.theme_color), (ferrite_ui::theme::COLOR, 5), "saved and loaded");
        let mut old = Settings { theme_color: 3, ..Settings::DEFAULT };
        old.load(&mut SliceSource(&v.0[..v.0.len() - 3 - EMAIL_MORE - PERMIT_BYTES - KEYS_DIM_AF_BYTES])); // before 0 7 3 4's byte
        assert_eq!(old.theme_color, 3, "an older record leaves the colour as it was (Phosphor, the default, at power-on)");
        assert_eq!(old.theme, ferrite_ui::theme::COLOR, "the settings before it load as saved");
        let mut fresh = Settings::DEFAULT;
        fresh.load(&mut SliceSource(&v.0[..v.0.len() - 3 - EMAIL_MORE - PERMIT_BYTES - KEYS_DIM_AF_BYTES]));
        assert_eq!(fresh.theme_color, 0, "from the defaults: Phosphor");
        let mut b = Settings { theme_color: crate::settings::COLORS.len() as u8, ..Settings::DEFAULT };
        b.sanitize();
        assert_eq!(b.theme_color, 0, "out of range: Phosphor");
    }

    /// VOX-15.1 (decision 436): a record from before 0.9.6 (no `mic_v2`, its last byte then; ACARS-3's byte is after it) with Mic gain at the old
    /// default 5 loads with the new default 8; another choice stays; a 0.9.6 record keeps a 5 chosen since.
    #[test]
    fn an_old_records_default_mic_gain_goes_to_9() {
        for (stored, want) in [(5, 8), (7, 7), (1, 1)] {
            let mut a = Settings::DEFAULT;
            a.mic_gain = stored;
            let mut v = Vec2(std::vec::Vec::new());
            a.save(&mut v);
            let mut b = Settings::DEFAULT;
            b.mic_v2 = false; // as the store's loader sets it
            b.load(&mut SliceSource(&v.0[..v.0.len() - 7 - EMAIL_MORE - PERMIT_BYTES - KEYS_DIM_AF_BYTES])); // before `mic_v2`, 0 4 2 5's speed, the ACARS frequency, the resumed tool and the colour
            b.mic_upgrade();
            assert_eq!((b.mic_gain, b.mic_v2), (want, true), "old record at {stored}");
        }
        let mut a = Settings::DEFAULT;
        a.mic_gain = 5;
        let mut v = Vec2(std::vec::Vec::new());
        a.save(&mut v);
        let mut b = Settings::DEFAULT;
        b.mic_v2 = false;
        b.load(&mut SliceSource(&v.0));
        b.mic_upgrade();
        assert_eq!(b.mic_gain, 5, "a 0.9.6 record's 5 is a choice");
    }

    /// VOX-15: a record from before 0 8 3 existed (it ends at the spare) loads with Mic gain at its default, 8.
    #[test]
    fn record_without_mic_gain_loads_the_default() {
        let mut a = Settings::DEFAULT;
        a.mic_gain = 8;
        let mut v = Vec2(std::vec::Vec::new());
        a.save(&mut v);
        let mut b = Settings::DEFAULT;
        b.load(&mut SliceSource(&v.0[..v.0.len() - AFTER_SPARE]));
        assert_eq!((b.mic_gain, b.tx_timeout_s()), (8, 120), "TX-30: an older record's timeout is the default");
        b.load(&mut SliceSource(&v.0));
        assert_eq!(b.mic_gain, 8);
    }

    /// The settings' length, the settings and the slots must fit the store's 1 KB record (ferrite-store
    /// `settings::MAX_PAYLOAD`).
    #[test]
    fn record_fits_the_store() {
        let leak = || -> &'static mut Settings { std::boxed::Box::leak(std::boxed::Box::new(Settings::DEFAULT)) };
        let alert = || std::boxed::Box::leak(std::boxed::Box::new(crate::screens::alert::AlertInfo::NONE));
        let mut a = App::new(leak(), alert());
        let mut c = Count(2);
        Settings::DEFAULT.save(&mut c);
        a.save_state(&mut c);
        assert!(c.0 <= 1024, "{} bytes", c.0);
        a.set_watch(crate::zonewatch::ONLY);
        a.tuning = crate::tuning::Tuning { hf_repeat_ms: 30, am_dwell_ms: 20 };
        a.sql_config.profile = 1;
        let mut c = Count(2);
        Settings::DEFAULT.save(&mut c);
        a.save_state(&mut c);
        assert_eq!(c.0, 671 + EMAIL_MORE + PERMIT_BYTES + KEYS_DIM_AF_BYTES, "maximum Dipole tail, within the existing 1 KB record");
        a.receive_prefs.power_line = true;
        a.scope_reserved[0] = 1;
        a.zone_stay = true;
        a.scope_sql = true;
        let mut c = Count(2);
        Settings::DEFAULT.save(&mut c);
        a.save_state(&mut c);
        assert_eq!(c.0, MAX_SAVED_PAYLOAD, "every optional extension must fit the store's save buffer");
    }

    #[test]
    fn legacy_dipole_flags_and_new_pager_preference_are_independent() {
        for channel_sql in [false, true] {
            for named in [false, true] {
                let original = Settings { channel_sql, pocsag_named: named, theme: ferrite_ui::theme::YAESU, theme_color: 8, ..Settings::DEFAULT };
                let mut bytes = Vec2(std::vec::Vec::new());
                original.save(&mut bytes);
                assert_eq!(bytes.0.len(), 427 + EMAIL_MORE + PERMIT_BYTES + KEYS_DIM_AF_BYTES);
                let mut full = Settings::DEFAULT;
                full.load(&mut SliceSource(&bytes.0));
                assert_eq!(full, original);
                let mut legacy = Settings::DEFAULT;
                legacy.load(&mut SliceSource(&bytes.0[..424]));
                assert_eq!(legacy.channel_sql, channel_sql);
                assert!(!legacy.pocsag_named);
                assert_eq!(legacy.theme, ferrite_ui::theme::YAESU);
                assert_eq!(legacy.theme_color, 0);
                let mut different = Vec2(std::vec::Vec::new());
                Settings { pocsag_named: !named, ..original }.save(&mut different);
                assert_eq!(&bytes.0[..425], &different.0[..425], "Named only must never reuse Channel SQL's flag");
            }
        }
    }

    #[test]
    fn ferrite_099_record_maps_named_only_and_colour_without_enabling_channel_sql() {
        for named in [false, true] {
            let settings = Settings { theme: 4, theme_color: 8, ..Settings::DEFAULT };
            let mut bytes = Vec2(std::vec::Vec::new());
            settings.save(&mut bytes);
            let mut toggled = Vec2(std::vec::Vec::new());
            Settings { show_hidden: !settings.show_hidden, ..settings }.save(&mut toggled);
            let flags = bytes.0.iter().zip(&toggled.0).position(|(a,b)| a != b).unwrap();
            let mut legacy = bytes.0[..425].to_vec();
            legacy[flags] = (legacy[flags] & !0xc0) | if named { 0x40 } else { 0 };
            let mut loaded = Settings::DEFAULT;
            loaded.load(&mut SliceSource(&legacy));
            assert_eq!(loaded.pocsag_named, named);
            assert!(!loaded.channel_sql);
            assert_eq!(loaded.theme, ferrite_ui::theme::COLOR);
            assert_eq!(loaded.theme_color, 8);
            let mut saved = Vec2(std::vec::Vec::new());
            loaded.save(&mut saved);
            assert_eq!(saved.0.len(), 427 + EMAIL_MORE + PERMIT_BYTES + KEYS_DIM_AF_BYTES);
            let mut rebooted = Settings::DEFAULT;
            rebooted.load(&mut SliceSource(&saved.0));
            assert_eq!(rebooted, loaded);
        }
    }

    #[test]
    fn ferrite_airband_byte_maps_without_changing_native_pager_or_sql_preferences() {
        for named in [false, true] {
            for air_freq in [false, true] {
                let original = Settings { channel_sql: true, pocsag_named: named, air_freq,
                    theme: ferrite_ui::theme::YAESU, theme_color: 9, sq_soft: false, ..Settings::DEFAULT };
                let mut native = Vec2(std::vec::Vec::new());
                original.save(&mut native);
                let mut toggled = Vec2(std::vec::Vec::new());
                Settings { show_hidden: !original.show_hidden, ..original }.save(&mut toggled);
                let flags = native.0.iter().zip(&toggled.0).position(|(a,b)| a != b).unwrap();
                // Dipole 1.0.1 is 426 bytes and carries the policy mark, so byte 425 stays Named only.
                let mut previous = Settings::DEFAULT;
                previous.load(&mut SliceSource(&native.0[..426]));
                assert_eq!(previous, Settings { air_freq: false, ..original });
                // Official post-0.9.10 records have no mark and put Airband in byte 425 instead.
                let mut official = native.0[..425].to_vec();
                official.push(air_freq as u8);
                official[flags] = (official[flags] & !0xc0) | if named { 0x40 } else { 0 };
                let mut imported = Settings::DEFAULT;
                imported.load(&mut SliceSource(&official));
                assert_eq!(imported, Settings { channel_sql: false, sq_soft: true,
                    theme: ferrite_ui::theme::COLOR, ..original });
                let mut saved = Vec2(std::vec::Vec::new());
                imported.save(&mut saved);
                let mut reloaded = Settings::DEFAULT;
                reloaded.load(&mut SliceSource(&saved.0));
                assert_eq!(reloaded, imported);
            }
        }
    }

    #[test]
    fn native_427_prefix_survives_the_new_settings_tail() {
        let original = Settings { channel_sql: true, pocsag_named: true, air_freq: true,
            theme: ferrite_ui::theme::YAESU, sq_soft: false, ..Settings::DEFAULT };
        let mut bytes = Vec2(std::vec::Vec::new()); original.save(&mut bytes);
        assert_eq!(bytes.0.len(), 482);
        let mut old = Settings::DEFAULT; old.load(&mut SliceSource(&bytes.0[..427]));
        assert_eq!(old, original);
        let mut saved = Vec2(std::vec::Vec::new()); old.save(&mut saved);
        assert_eq!(&saved.0[..427], &bytes.0[..427]);
    }

    #[test]
    fn native_479_settings_default_only_the_three_appended_fields() {
        let original = Settings { channel_sql: true, pocsag_named: true, air_freq: true,
            sq_soft: false, mic_gain: 6, spk_gain: 12, permit_vol: 8, rx_gate: false,
            theme: ferrite_ui::theme::YAESU, ..Settings::DEFAULT };
        let mut bytes = Vec2(std::vec::Vec::new()); original.save(&mut bytes);
        let mut old = Settings::DEFAULT; old.load(&mut SliceSource(&bytes.0[..479]));
        assert_eq!(old, Settings { spk_gain: Settings::DEFAULT.spk_gain,
            permit_vol: Settings::DEFAULT.permit_vol, rx_gate: Settings::DEFAULT.rx_gate, ..original });
        let mut saved = Vec2(std::vec::Vec::new()); old.save(&mut saved);
        assert_eq!(&saved.0[..479], &bytes.0[..479]);
        let mut current = Settings::DEFAULT; current.load(&mut SliceSource(&bytes.0));
        assert_eq!(current, original);
    }

    #[test]
    fn upstream_extended_settings_map_without_shifting_email_permit_or_audio_filters() {
        let mut original = Settings { pocsag_named: true, air_freq: true, theme_color: 9,
            permit_on: true, ptt_b: 1, dim: true, dim_off: 2, tx_hpf: false,
            preemph: false, rx_hpf: false, deemph: false, ..Settings::DEFAULT };
        original.set_owner_line(2, b"firstname.lastname@mail.example-club.org");
        original.hf.mode=crate::screens::hf::USB;original.hf.step=4;
        let mut bytes = Vec2(std::vec::Vec::new()); original.save(&mut bytes);
        let mut toggled = Vec2(std::vec::Vec::new());
        Settings { show_hidden: true, ..original }.save(&mut toggled);
        let flags=bytes.0.iter().zip(&toggled.0).position(|(a,b)| a!=b).unwrap();
        bytes.0[flags]=(bytes.0[flags]&!0xc0)|0x40;
        // HF.step is stored after its frequency and mode; use a differing record to find it.
        let mut other=Vec2(std::vec::Vec::new());
        let mut other_set=original;other_set.hf.step=0;other_set.save(&mut other);
        let step_at=bytes.0.iter().zip(&other.0).position(|(a,b)|a!=b).unwrap();
        bytes.0[step_at]=2; // Upstream 500 Hz, native 500 Hz remains ID 4.
        bytes.0.remove(425); // Upstream keeps Named only in the flags, without this byte.
        let mut loaded=Settings::DEFAULT;loaded.load(&mut SliceSource(&bytes.0));
        assert_eq!(loaded,original);
        let mut saved=Vec2(std::vec::Vec::new());loaded.save(&mut saved);
        assert_eq!(saved.0.len(),482);
        let mut again=Settings::DEFAULT;again.load(&mut SliceSource(&saved.0));assert_eq!(again,original);
    }

    /// The last Active, Watch and AprsSlot the Radio task gets from the power-on burst (None: lost).
    fn boot_cmds(a: &mut App) -> [Option<u8>; 3] {
        let mut got = [None; 3];
        while let Some(c) = a.pop_cmd() {
            match c {
                crate::RadioCmd::Active(x) => got[0] = Some(x),
                crate::RadioCmd::Watch(x) => got[1] = Some(x),
                crate::RadioCmd::AprsSlot(x) => got[2] = Some(x),
                _ => {}
            }
        }
        got
    }

    /// MODE-6.5: the same with APRS mode on and C muted (black, Nov 3, 2026: A stayed active underneath, its
    /// squelch held the watch hop on it and the speaker played it while the cards said C).
    #[test]
    fn app_state_round_trip_aprs_muted() {
        let store = Sample::new();
        let leak = |aprs| -> &'static mut Settings {
            let mut s = Settings::DEFAULT;
            s.aprs_mode = aprs;
            std::boxed::Box::leak(std::boxed::Box::new(s))
        };
        let alert = || std::boxed::Box::leak(std::boxed::Box::new(crate::screens::alert::AlertInfo::NONE));
        let mut a = App::new(leak(true), alert());
        a.set_watch(0);
        a.active = 2;
        a.mute = 0b100;
        let mut v = Vec2(std::vec::Vec::new());
        a.save_state(&mut v);
        let mut b = App::new(leak(true), alert());
        b.restore_state(&mut SliceSource(&v.0), &store);
        assert_eq!(b.active, 2);
        assert!(b.out.q.len() <= 28, "{} waiting: the queue (32) keeps room past the burst", b.out.q.len());
        assert_eq!(boot_cmds(&mut b)[0], Some(2), "MODE-6.5: the saved active slot reaches the Radio task");
    }

    /// MODE-6.5: the power-on burst, App::new and then the saved state, fits the UI's queue: the Radio task gets the
    /// saved active slot and watch set (until Oct 22, 2026 both were pushed out, and A stayed active underneath).
    #[test]
    fn app_state_round_trip() {
        let store = Sample::new();
        let leak = || -> &'static mut Settings { std::boxed::Box::leak(std::boxed::Box::new(Settings::DEFAULT)) };
        let alert = || std::boxed::Box::leak(std::boxed::Box::new(crate::screens::alert::AlertInfo::NONE));
        let mut a = App::new(leak(), alert());
        a.set_channel(1, 1, 1, &store);
        a.set_watch(2);
        a.slots[0].vfo = 14_652_000;
        a.active = 2;
        let mut v = Vec2(std::vec::Vec::new());
        a.save_state(&mut v);
        let mut b = App::new(leak(), alert());
        b.restore_state(&mut SliceSource(&v.0), &store);
        assert_eq!(b.active, 2);
        assert_eq!(b.watch, 2);
        assert_eq!(boot_cmds(&mut b), [Some(2), Some(0b111), Some(0)], "MODE-6.5: active, watch, APRS slot");
        assert_eq!(boot_cmds(&mut App::new(leak(), alert()))[0], Some(0), "first boot: App::new alone");

        assert_eq!(b.slots[0].vfo, 14_652_000);
        assert_eq!(b.slots[1].ch.map(|c| c.num), a.slots[1].ch.map(|c| c.num));
        assert!(!b.slots[1].vfo_mode);
        // A record of another format leaves everything as it was.
        let mut c = App::new(leak(), alert());
        v.0[0] = 99;
        c.restore_state(&mut SliceSource(&v.0), &store);
        assert_eq!(c.active, 0);
    }

    fn fresh() -> App { App::new(crate::tests::set(), crate::tests::alert()) }

    #[test]
    fn learned_policy_round_trips_and_future_or_partial_tails_block_rewrites() {
        use ferrite_core::adaptive_sql::Config;
        let store = Sample::new();
        let mut a = fresh();
        a.sql_config = Config { profile: 1, margin_db: 7, open_ms: 80, ..Config::DEFAULT };
        let mut bytes = Vec2(std::vec::Vec::new());
        a.save_state(&mut bytes);
        let base = bytes.0.len() - 26;
        assert_eq!(&bytes.0[base..base+8], &SQL_HEADER);
        let mut b = fresh();
        b.restore_state(&mut SliceSource(&bytes.0), &store);
        assert_eq!(a.sql_config, b.sql_config);
        assert!(b.state_writable());
        let mut old = fresh();
        old.restore_state(&mut SliceSource(&bytes.0[..base]), &store);
        assert_eq!(old.sql_config, Config::DEFAULT);
        assert!(old.state_writable());
        for cut in base+1..bytes.0.len() {
            let mut b = fresh();
            b.restore_state(&mut SliceSource(&bytes.0[..cut]), &store);
            assert!(!b.state_writable(), "partial tail {cut}");
        }
        for at in [base+4,base+5,base+8,base+12] {
            let mut bad = bytes.0.clone();
            bad[at] = 255;
            let mut b = fresh();
            b.restore_state(&mut SliceSource(&bad), &store);
            assert!(!b.state_writable());
            assert!(!b.set_adaptive_sql_config(Config::DEFAULT));
        }
    }

    #[test]
    fn dipole_extension_round_trip_and_legacy_migration() {
        let store = Sample::new();
        let mut a = fresh();
        a.set_watch(3);
        a.lp_shortcuts[8] = crate::screens::shortcut::binding_code(&[3, 3]);
        let mut bytes = Vec2(std::vec::Vec::new());
        a.save_state(&mut bytes);
        let base = bytes.0.len() - 29;
        assert_eq!(bytes.0[3], 2, "stock Watch remains A+B+C");
        assert_eq!(&bytes.0[base..base + 8], &DIPOLE_HEADER);
        let mut b = fresh();
        b.restore_state(&mut SliceSource(&bytes.0), &store);
        assert_eq!(b.watch, 3);
        assert_eq!(b.lp_shortcuts, a.lp_shortcuts);

        let mut legacy = bytes.0[..base].to_vec();
        legacy.extend_from_slice(&bytes.0[base + 8..base + 28]);
        let mut b = fresh();
        b.restore_state(&mut SliceSource(&legacy), &store);
        assert_eq!(b.watch, 2);
        assert_eq!(b.lp_shortcuts, a.lp_shortcuts);

        // Upstream state without any extension; unknown longer tails must not be mistaken for legacy LPs.
        for raw in [&legacy[..base], &[legacy.as_slice(), &[42]].concat()] {
            let mut b = fresh();
            b.restore_state(&mut SliceSource(raw), &store);
            assert_eq!(b.watch, 2);
            assert_eq!(b.lp_shortcuts, [0; 10]);
        }
    }

    #[test]
    fn truncated_or_unknown_dipole_extensions_keep_safe_defaults() {
        let store = Sample::new();
        let mut a = fresh();
        a.set_watch(3);
        a.lp_shortcuts[8] = crate::screens::shortcut::binding_code(&[3, 3]);
        let mut bytes = Vec2(std::vec::Vec::new());
        a.save_state(&mut bytes);
        let base = bytes.0.len() - 29;
        for end in base..bytes.0.len() {
            let mut b = fresh();
            b.restore_state(&mut SliceSource(&bytes.0[..end]), &store);
            assert_eq!(b.watch, 2, "truncated at {end}");
            assert_eq!(b.lp_shortcuts, [0; 10], "truncated at {end}");
        }
        for field in [4, 5, 6, 7] {
            let mut raw = bytes.0.clone();
            raw[base + field] = 255;
            let mut b = fresh();
            b.restore_state(&mut SliceSource(&raw), &store);
            assert_eq!(b.watch, 2);
            assert_eq!(b.lp_shortcuts, [0; 10]);
        }
    }

    #[test]
    fn zone_only_extension_keeps_lp_prefix_and_safe_older_reader_fallback() {
        let store = Sample::new();
        let mut a = fresh();
        a.set_watch(crate::zonewatch::ONLY);
        a.lp_shortcuts[8] = crate::screens::shortcut::binding_code(&[3, 3]);
        let mut bytes = Vec2(std::vec::Vec::new());
        a.save_state(&mut bytes);
        let end = bytes.0.len();
        assert_eq!(bytes.0[3], 0, "older readers watch only the active slot");
        assert_eq!(&bytes.0[end - 9..end - 1], &WATCH_HEADER);
        let mut b = fresh();
        b.restore_state(&mut SliceSource(&bytes.0), &store);
        assert_eq!(b.watch, crate::zonewatch::ONLY);
        assert_eq!(b.lp_shortcuts, a.lp_shortcuts);
        // The previous Dipole reader consumes this exact DPLE prefix and ignores the later tail.
        for cut in end - 9..end {
            let mut b = fresh();
            b.restore_state(&mut SliceSource(&bytes.0[..cut]), &store);
            assert_eq!(b.watch, 0);
            assert_eq!(b.lp_shortcuts, a.lp_shortcuts);
        }
        for field in 0..9 {
            let mut bad = bytes.0.clone();
            bad[end - 9 + field] = 255;
            let mut b = fresh();
            b.restore_state(&mut SliceSource(&bad), &store);
            assert_eq!(b.watch, 0);
            assert_eq!(b.lp_shortcuts, a.lp_shortcuts);
        }
    }

    #[test]
    fn off_watch_remembers_mode_after_reboot_with_an_optional_compatible_tail() {
        let store = Sample::new();
        for mode in 1..=4 {
            let mut a = fresh();
            a.set_watch(mode);
            a.toggle_watch();
            let mut bytes = Vec2(std::vec::Vec::new());
            a.save_state(&mut bytes);
            assert_eq!(bytes.0[3], 0, "all older readers still see Watch Off");
            let mut b = fresh();
            b.restore_state(&mut SliceSource(&bytes.0), &store);
            assert_eq!(b.watch, 0);
            b.toggle_watch();
            assert_eq!(b.watch, mode);
            if mode > 1 {
                let base = bytes.0.len() - 9;
                assert_eq!(&bytes.0[base..base + 8], &WATCH_RESUME_HEADER);
                for cut in base..bytes.0.len() {
                    let mut b = fresh();
                    b.restore_state(&mut SliceSource(&bytes.0[..cut]), &store);
                    assert_eq!(b.watch, 0);
                    b.toggle_watch();
                    assert_eq!(b.watch, 1, "an incomplete tail has a safe A+B fallback");
                }
                for invalid in [0, 5, 255] {
                    let mut raw = bytes.0.clone();
                    raw[base + 8] = invalid;
                    let mut b = fresh();
                    b.restore_state(&mut SliceSource(&raw), &store);
                    b.toggle_watch();
                    assert_eq!(b.watch, 1);
                }
            }
        }
    }

    #[test]
    fn receive_tail_survives_restart_and_partial_or_unknown_tails_are_not_overwritten() {
        let store = Sample::new();
        let mut a = fresh();
        a.receive_prefs = crate::receive_prefs::ReceivePrefs { power_line: true, am_fast: true };
        a.tuning.am_dwell_ms = 100;
        a.lp_shortcuts[8] = 0x2330;
        a.set_watch(4);
        let mut bytes = Vec2(std::vec::Vec::new());
        a.save_state(&mut bytes);
        let base = bytes.0.len() - 10;
        let mut b = fresh();
        b.restore_state(&mut SliceSource(&bytes.0), &store);
        assert_eq!(b.receive_prefs, a.receive_prefs);
        assert_eq!(b.tuning, a.tuning);
        assert_eq!(b.watch, 4);
        assert_eq!(b.lp_shortcuts, a.lp_shortcuts);
        assert!(b.state_writable());
        let cmds = core::iter::from_fn(|| b.pop_cmd()).collect::<std::vec::Vec<_>>();
        assert!(cmds.contains(&RadioCmd::ScanAmFast(true)));
        for end in base..bytes.0.len() {
            let mut b = fresh();
            b.restore_state(&mut SliceSource(&bytes.0[..end]), &store);
            assert_eq!(b.receive_prefs, crate::receive_prefs::ReceivePrefs::DEFAULT);
            assert_eq!(b.tuning, a.tuning);
            assert_eq!(b.watch, 4);
            assert_eq!(b.state_writable(), end == base, "unknown or torn extension must be preserved");
        }
        for offset in [4, 5, 8, 9] {
            let mut bad = bytes.0.clone();
            bad[base + offset] = 0xff;
            let mut b = fresh();
            b.restore_state(&mut SliceSource(&bad), &store);
            assert!(!b.state_writable());
        }
    }

    #[test]
    fn zone_after_rx_appends_without_changing_older_records_and_rejects_torn_data() {
        let store = Sample::new();
        let mut a = fresh();
        a.set_watch(4);
        a.receive_prefs.am_fast = true;
        a.lp_shortcuts[8] = 0x3169;
        let mut legacy = Vec2(std::vec::Vec::new());
        a.save_state(&mut legacy);
        a.zone_stay = true;
        let mut saved = Vec2(std::vec::Vec::new());
        a.save_state(&mut saved);
        assert_eq!(&saved.0[..legacy.0.len()], legacy.0.as_slice());
        assert_eq!(&saved.0[legacy.0.len()..], b"DPLZ\x01\x01\x00\x00\x01");
        for (bytes, expected) in [(&legacy.0, false), (&saved.0, true)] {
            let mut b = fresh();
            b.zone_stay = !expected;
            b.restore_state(&mut SliceSource(bytes), &store);
            assert_eq!(b.zone_stay, expected);
            assert_eq!(b.watch, 4);
            assert_eq!(b.receive_prefs, a.receive_prefs);
            assert_eq!(b.lp_shortcuts, a.lp_shortcuts);
            assert!(b.state_writable());
        }
        for end in legacy.0.len() + 1..saved.0.len() {
            let mut b = fresh();
            b.restore_state(&mut SliceSource(&saved.0[..end]), &store);
            assert!(!b.zone_stay);
            assert!(!b.state_writable(), "preserve a torn extension");
        }
        *saved.0.last_mut().unwrap() = 2;
        let mut b = fresh();
        b.restore_state(&mut SliceSource(&saved.0), &store);
        assert!(!b.zone_stay && !b.state_writable());
    }

    #[test]
    fn scope_audio_roundtrips_without_changing_the_common_prefix_and_rejects_torn_tails() {
        let store = Sample::new();
        let mut a = fresh();
        a.set_watch(4);
        a.zone_stay = true;
        let mut old = Vec2(std::vec::Vec::new());
        a.save_state(&mut old);
        a.scope_sql = true;
        let mut saved = Vec2(std::vec::Vec::new());
        a.save_state(&mut saved);
        assert_eq!(&saved.0[..old.0.len()], old.0.as_slice());
        assert_eq!(&saved.0[old.0.len()..], b"DPLG\x01\x01\x00\x00\x01");
        for (bytes, expected) in [(&old.0, false), (&saved.0, true)] {
            let mut b = fresh();
            b.scope_sql = !expected;
            b.restore_state(&mut SliceSource(bytes), &store);
            assert_eq!(b.scope_sql, expected);
            assert!(b.zone_stay && b.state_writable());
            assert_eq!(b.watch, a.watch);
        }
        for end in old.0.len() + 1..saved.0.len() {
            let mut b = fresh();
            b.restore_state(&mut SliceSource(&saved.0[..end]), &store);
            assert!(!b.scope_sql && !b.state_writable());
        }
        *saved.0.last_mut().unwrap() = 2;
        let mut b = fresh();
        b.restore_state(&mut SliceSource(&saved.0), &store);
        assert!(!b.scope_sql && !b.state_writable());
    }

    #[test]
    fn hf_scope_settings_append_without_moving_older_records_and_reject_torn_tails() {
        let store = Sample::new();
        let mut a = fresh();
        let mut legacy = Vec2(std::vec::Vec::new());
        a.save_state(&mut legacy);
        a.scope_reserved = [1, 2, 0, 1, 67, 128, 4];
        a.hf_scope_cfg.bars = 60;
        a.hf_scope_cfg.settle_ms = 55;
        let mut saved = Vec2(std::vec::Vec::new());
        a.save_state(&mut saved);
        assert_eq!(&saved.0[..legacy.0.len()], legacy.0.as_slice());
        assert!(saved.0.len() <= 1024);
        let mut b = fresh();
        b.restore_state(&mut SliceSource(&saved.0), &store);
        assert_eq!(b.scope_reserved, a.scope_reserved);
        assert_eq!(b.hf_scope_cfg, a.hf_scope_cfg);
        assert!(b.state_writable());
        for end in legacy.0.len()..saved.0.len() {
            let mut b = fresh();
            b.restore_state(&mut SliceSource(&saved.0[..end]), &store);
            assert_eq!(b.scope_reserved, crate::scope_prefs::RESERVED_DEFAULT);
            assert_eq!(b.hf_scope_cfg, ferrite_core::msg::HfScopeCfg::DEFAULT);
            assert_eq!(b.state_writable(), end == legacy.0.len());
        }
        let mut bad = saved.0.clone();
        bad[legacy.0.len()+8+7] = 31;
        let mut b = fresh();
        b.restore_state(&mut SliceSource(&bad), &store);
        assert!(!b.state_writable());
        assert_eq!(b.scope_reserved, crate::scope_prefs::RESERVED_DEFAULT);
    }

    #[test]
    fn tuning_intervals_survive_boot_and_incomplete_or_unknown_tails_keep_defaults() {
        let store = Sample::new();
        for watch in [0, 3, 4] {
            let mut a = fresh();
            a.set_watch(watch);
            a.tuning = crate::tuning::Tuning { hf_repeat_ms: 30, am_dwell_ms: 20 };
            let mut bytes = Vec2(std::vec::Vec::new());
            a.save_state(&mut bytes);
            let base = bytes.0.len() - 11;
            let mut b = fresh();
            b.restore_state(&mut SliceSource(&bytes.0), &store);
            assert_eq!(b.tuning, a.tuning);
            assert_eq!(b.watch, watch);
            let cmds = core::iter::from_fn(|| b.pop_cmd()).collect::<std::vec::Vec<_>>();
            assert!(cmds.contains(&RadioCmd::ScanAmDwell(20)), "stored dwell must reach the receiver");
            for end in base..bytes.0.len() {
                let mut b = fresh();
                b.restore_state(&mut SliceSource(&bytes.0[..end]), &store);
                assert_eq!(b.tuning, crate::tuning::Tuning::DEFAULT);
                assert_eq!(b.watch, watch);
            }
            for body in [[29, 0, 50], [30, 0, 0], [0xff, 0xff, 50]] {
                let mut bad = bytes.0.clone();
                bad[base + 8..].copy_from_slice(&body);
                let mut b = fresh();
                b.restore_state(&mut SliceSource(&bad), &store);
                assert_eq!(b.tuning, crate::tuning::Tuning::DEFAULT);
            }
            for offset in [0, 4, 5] {
                let mut bad = bytes.0.clone();
                bad[base + offset] = 0xff;
                let mut b = fresh();
                b.restore_state(&mut SliceSource(&bad), &store);
                assert_eq!(b.tuning, crate::tuning::Tuning::DEFAULT);
                assert_eq!(b.watch, watch);
            }
        }
    }
}
