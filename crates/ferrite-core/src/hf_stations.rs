//! Seasonal HF station schedules in SPI flash. Eight bytes per programme plus packed validity IDs (ten bytes in legacy format 1), shared strings and frequencies;
//! nothing proportional to the full database lives in MCU RAM. A schedule is not a received-station ID.

use crate::{freq::Freq10, part};

#[cfg(not(target_arch = "arm"))]
pub const BODY: &[u8] = include_bytes!("../../../assets/hf-stations.bin");

fn read(at: u32, out: &mut [u8]) -> bool {
    if part::has_reader() { return part::read_body(&part::STATIONS, at, out); }
    #[cfg(not(target_arch = "arm"))]
    if let Some(b) = BODY.get(at as usize..at as usize + out.len()) { out.copy_from_slice(b); return true; }
    false
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Catalogue { pub count: u16, row_bytes: u8, counts: [u16; 6], offsets: [u32; 8], pub season: [u8; 4], pub begin: u32, pub end: u32 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry { pub freq: Freq10, pub start: u16, pub end: u16, pub name: u16, pub language: u16, pub country: u16, pub rule: u16, dates: u16 }

/// Optional HFGL trailer. Programme rows and string offsets stay compatible with catalogues without locations.
#[derive(Clone, Copy)]
struct Geo { sites: usize, mapping: usize, count: u16, bits: u8 }
fn geo(footer: &[u8], len: usize, rows: u16) -> Option<Geo> {
    if footer.len() != 16 || &footer[..4] != b"HFGL" || footer[10] != 1 || footer[14..] != [0, 0] { return None; }
    let sites = u32::from_le_bytes(footer[4..8].try_into().ok()?) as usize;
    let count = u16::from_le_bytes(footer[8..10].try_into().ok()?);
    let bits = footer[11];
    let bytes = u16::from_le_bytes(footer[12..14].try_into().ok()?) as usize;
    let mapping = sites.checked_add(count as usize * 8)?;
    (count > 0 && count <= 8192 && bits == (u16::BITS - count.leading_zeros()) as u8
        && sites > 64 && bytes == (rows as usize * bits as usize).div_ceil(8)
        && mapping.checked_add(bytes + 16) == Some(len)).then_some(Geo { sites, mapping, count, bits })
}
fn position(bytes: &[u8]) -> Option<(i32, i32)> {
    let lat = i32::from_le_bytes(bytes.get(..4)?.try_into().ok()?);
    let lon = i32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?);
    ((-900_000_000..=900_000_000).contains(&lat) && (-1_800_000_000..=1_800_000_000).contains(&lon)).then_some((lat, lon))
}
fn site_id(bytes: &[u8], row: u16, bits: u8) -> Option<u16> {
    let at = row as usize * bits as usize;
    let n = ((at % 8 + bits as usize).div_ceil(8)).min(3);
    let mut word = [0; 4]; word[..n].copy_from_slice(bytes.get(at / 8..at / 8 + n)?);
    Some(((u32::from_le_bytes(word) >> (at % 8)) & ((1 << bits) - 1)) as u16)
}

/// Validate a downloaded/imported body before an installer writes it. The SPI part adds its CRC separately.
pub fn validate_body(b: &[u8]) -> bool {
    if b.len() < 64 || b.len() + part::HEADER > part::STATIONS.slot.len() || &b[..4] != b"HFBC" || !(b[5] == 0 && (1..=2).contains(&b[4])) { return false; }
    let n = |i| u16::from_le_bytes([b[i], b[i + 1]]) as usize;
    let at = |i| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
    let count = n(6); let counts: [usize; 6] = core::array::from_fn(|i| n(8 + i * 2));
    let offsets: [usize; 8] = core::array::from_fn(|i| at(20 + i * 4));
    if count == 0 || count > 8192 || counts.iter().zip([2048, 512, 256, 128, 128, 256]).any(|(&v, max)| v == 0 || v > max)
        || offsets[0] != 64 || offsets[7] >= b.len() || b.last() != Some(&0) || at(56) >= at(60) { return false; }
    let row_bytes = if b[4] == 2 { 8 } else { 10 };
    let date_bits = (usize::BITS - (counts[5] - 1).leading_zeros()) as u8;
    let lengths = [count * row_bytes + if row_bytes == 8 { (count * date_bits as usize).div_ceil(8) } else { 0 }, counts[0] * 3, counts[1] * 2, counts[2] * 2, counts[3] * 2, counts[4] * 2, counts[5] * 4];
    if lengths.iter().enumerate().any(|(i, &len)| offsets[i].checked_add(len) != Some(offsets[i + 1])) { return false; }
    let footer = &b[b.len() - 16..];
    if b[55] > 1 { return false; }
    let locations = if b[55] == 1 {
        let Some(g) = geo(footer, b.len(), count as u16) else { return false; };
        if g.sites <= offsets[7] || b[g.sites - 1] != 0
            || b[g.sites..g.mapping].as_chunks::<8>().0.iter().any(|p| position(p).is_none())
            || (0..count as u16).any(|row| site_id(&b[g.mapping..], row, g.bits).is_none_or(|id| id > g.count)) { return false; }
        Some(g)
    } else { None };
    let pool_len = locations.map_or(b.len(), |g| g.sites) - offsets[7];
    for table in 2..=5 {
        for i in 0..counts[table - 1] { if n(offsets[table] + i * 2) >= pool_len { return false; } }
    }
    let mut previous = 0;
    for (i, row) in b[offsets[0]..offsets[0] + count * row_bytes].chunks_exact(row_bytes).enumerate() {
        let mut bytes = [0; 8]; bytes.copy_from_slice(&row[..8]); let w = u64::from_le_bytes(bytes);
        let ids = [(w & 2047) as usize, (w >> 33 & 511) as usize, (w >> 42 & 255) as usize,
                   (w >> 50 & 127) as usize, (w >> 57) as usize, if row_bytes == 10 { u16::from_le_bytes([row[8], row[9]]) as usize } else { site_id(&b[offsets[0] + count * 8..offsets[1]], i as u16, date_bits).unwrap_or(u16::MAX) as usize }];
        if ids.iter().zip(counts).any(|(&id, max)| id >= max) || ids[0] < previous || (w >> 11 & 2047) >= 1440 || (w >> 22 & 2047) > 1440 { return false; }
        previous = ids[0];
    }
    true
}

impl Catalogue {
    pub fn open() -> Option<Self> {
        let mut h = [0u8; 64];
        if !read(0, &mut h) || &h[..4] != b"HFBC" || !(h[5] == 0 && (1..=2).contains(&h[4])) { return None; }
        let u16_at = |i| u16::from_le_bytes([h[i], h[i + 1]]);
        let u32_at = |i| u32::from_le_bytes([h[i], h[i + 1], h[i + 2], h[i + 3]]);
        let count = u16_at(6);
        let counts = core::array::from_fn(|i| u16_at(8 + 2 * i));
        let offsets: [u32; 8] = core::array::from_fn(|i| u32_at(20 + 4 * i));
        if count == 0 || count > 8192 || counts.iter().zip([2048, 512, 256, 128, 128, 256]).any(|(&n, max)| n == 0 || n > max)
            || offsets[0] != 64 || offsets.windows(2).any(|w| w[0] > w[1])
            || offsets[7] >= part::STATIONS.slot.len() as u32 - part::HEADER as u32 { return None; }
        let row_bytes = if h[4] == 2 { 8 } else { 10 };
        let date_bits = u16::BITS - (counts[5] - 1).leading_zeros();
        let sizes = [count as u32 * row_bytes as u32 + if row_bytes == 8 { (count as u32 * date_bits).div_ceil(8) } else { 0 }, counts[0] as u32 * 3, counts[1] as u32 * 2, counts[2] as u32 * 2,
                     counts[3] as u32 * 2, counts[4] as u32 * 2, counts[5] as u32 * 4];
        if sizes.iter().enumerate().any(|(i, &n)| offsets[i].checked_add(n) != Some(offsets[i + 1])) { return None; }
        let mut season = [0; 4]; season[..3].copy_from_slice(&h[52..55]);
        let cat = Self { count, row_bytes, counts, offsets, season, begin: u32_at(56), end: u32_at(60) };
        (cat.begin < cat.end).then_some(cat)
    }

    pub fn entry(self, i: u16) -> Option<Entry> {
        if i >= self.count { return None; }
        let mut b = [0u8; 10];
        if !read(self.offsets[0] + i as u32 * self.row_bytes as u32, &mut b[..self.row_bytes as usize]) { return None; }
        let mut w = [0; 8]; w.copy_from_slice(&b[..8]); let w = u64::from_le_bytes(w);
        let dates = if self.row_bytes == 10 { u16::from_le_bytes([b[8], b[9]]) } else {
            let bits = u16::BITS - (self.counts[5] - 1).leading_zeros();
            let bit = i as u32 * bits;
            let mut packed = [0; 2]; let n = ((bit % 8 + bits).div_ceil(8)) as usize;
            if !read(self.offsets[0] + self.count as u32 * 8 + bit / 8, &mut packed[..n]) { return None; }
            (u16::from_le_bytes(packed) >> (bit % 8)) & ((1 << bits) - 1)
        };
        let ids = [(w & 2047) as u16, (w >> 33 & 511) as u16, (w >> 42 & 255) as u16,
                   (w >> 50 & 127) as u16, (w >> 57) as u16, dates];
        if ids.iter().zip(self.counts).any(|(&v, n)| v >= n) { return None; }
        let mut f = [0u8; 3];
        if !read(self.offsets[1] + ids[0] as u32 * 3, &mut f) { return None; }
        let freq = u32::from_le_bytes([f[0], f[1], f[2], 0]);
        let e = Entry { freq, start: (w >> 11 & 2047) as u16, end: (w >> 22 & 2047) as u16,
                        name: ids[1], language: ids[2], country: ids[3], rule: ids[4], dates: ids[5] };
        (e.start < 1440 && e.end <= 1440 && (160_000..3_000_000).contains(&freq)).then_some(e)
    }

    /// Transmitting site's latitude/longitude in degrees x 1e7; absent for old, unknown or ambiguous entries.
    pub fn position(self, row: u16) -> Option<(i32, i32)> {
        if row >= self.count { return None; }
        let mut flag = [0];
        if !read(55, &mut flag) || flag != [1] { return None; }
        let len = if part::has_reader() { part::len(&part::STATIONS) as usize } else {
            #[cfg(not(target_arch = "arm"))] { BODY.len() }
            #[cfg(target_arch = "arm")] { 0 }
        };
        let mut footer = [0; 16];
        if len < 80 || !read((len - 16) as u32, &mut footer) { return None; }
        let g = geo(&footer, len, self.count)?;
        if g.sites <= self.offsets[7] as usize { return None; }
        let bit = row as usize * g.bits as usize;
        let n = (bit % 8 + g.bits as usize).div_ceil(8);
        let mut packed = [0; 4];
        if !read((g.mapping + bit / 8) as u32, &mut packed[..n]) { return None; }
        let id = ((u32::from_le_bytes(packed) >> (bit % 8)) & ((1 << g.bits) - 1)) as u16;
        if id == 0 || id > g.count { return None; }
        let mut p = [0; 8];
        read((g.sites + (id as usize - 1) * 8) as u32, &mut p).then(|| position(&p)).flatten()
    }

    /// HF receiver mode (AM=2, USB=3, LSB=4, CW=5). A rule suffix preserves the original weekdays.
    pub fn mode(self, e: Entry) -> u8 {
        let mut b = [0; 24]; let n = self.text(3, e.rule, &mut b); let r = &b[..n];
        if r == b"USB" || r.ends_with(b"|USB") { 3 }
        else if r == b"LSB" || r.ends_with(b"|LSB") { 4 }
        else if r == b"CW" || r.ends_with(b"|CW") { 5 } else { 2 }
    }

    /// Text table: 0 station, 1 language, 2 country, 3 day rule. Always NUL-terminates when room permits.
    pub fn text(self, table: usize, id: u16, out: &mut [u8]) -> usize {
        out.fill(0);
        if table > 3 || id >= self.counts[table + 1] || out.is_empty() { return 0; }
        let mut b = [0; 2];
        if !read(self.offsets[table + 2] + id as u32 * 2, &mut b) { return 0; }
        let at = self.offsets[7] + u16::from_le_bytes(b) as u32;
        // Byte reads stop at the terminator, including the final string next to the end of the part.
        for i in 0..out.len().saturating_sub(1) {
            let mut c = [0];
            if !read(at + i as u32, &mut c) || c[0] == 0 { return i; }
            out[i] = c[0];
        }
        out.len() - 1
    }

    pub fn nearest(self, f: Freq10) -> u16 {
        let (mut lo, mut hi) = (0, self.count);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.entry(mid).is_some_and(|e| e.freq < f) { lo = mid + 1; } else { hi = mid; }
        }
        lo.min(self.count - 1)
    }

    pub fn scheduled(self, e: Entry, utc: Option<u32>) -> Option<bool> {
        let utc = utc?;
        if utc < self.begin || utc >= self.end { return Some(false); }
        let minute = (utc % 86400 / 60) as u16;
        let within = if e.start < e.end { minute >= e.start && minute < e.end } else { minute >= e.start || minute < e.end };
        if !within { return Some(false); }
        let day = utc / 86400 - u32::from(e.start >= e.end && minute < e.end);
        self.schedule(e)?.day_matches(day, self.begin)
    }

    /// The next scheduled start, respecting weekdays, seasonal dates and expiry. Unknown rules stay unknown.
    pub fn next_start(self, e: Entry, utc: u32) -> Option<u32> {
        self.schedule(e)?.next_start(e.start, utc, self.begin, self.end)
    }

    /// A name at this exact frequency only while its programme is scheduled; no off-air fallback.
    pub fn active(self, freq: Freq10, utc: Option<u32>) -> Option<Entry> {
        let utc = utc?;
        if utc < self.begin || utc >= self.end { return None; }
        (self.nearest(freq)..self.count).filter_map(|i| self.entry(i)).take_while(|e| e.freq == freq)
            .find(|e| self.scheduled(*e, Some(utc)) == Some(true))
    }

    fn schedule(self, e: Entry) -> Option<Schedule> {
        let mut dates = [0; 4];
        if !read(self.offsets[6] + e.dates as u32 * 4, &mut dates) { return None; }
        let mmdd = |i| { let n = u16::from_le_bytes([dates[i], dates[i + 1]]); n % 100 * 100 + n / 100 };
        let mut rule = [0; 24]; let n = self.text(3, e.rule, &mut rule);
        Some(Schedule { start: mmdd(0), end: mmdd(2), rule, n })
    }
}

struct Schedule { start: u16, end: u16, rule: [u8; 24], n: usize }
impl Schedule {
    fn day_matches(&self, day: u32, season: u32) -> Option<bool> {
        let (month, dom) = civil(day);
        let (sm, sd) = civil(season / 86400);
        if !date_matches(self.start, self.end, month as u16 * 100 + dom as u16, sm as u16 * 100 + sd as u16) { return Some(false); }
        rule_matches(&self.rule[..self.n], day, month, dom)
    }
    fn next_start(&self, start: u16, utc: u32, begin: u32, end: u32) -> Option<u32> {
        if utc >= end { return None; }
        let first = utc.max(begin) / 86400;
        // One season is at most seven months. Dates are read once, not from SPI on each candidate day.
        for day in first..(end.div_ceil(86400)).min(first + 370) {
            let at = day * 86400 + start as u32 * 60;
            if at >= utc && at >= begin && at < end && self.day_matches(day, begin)? { return Some(at); }
        }
        None
    }
}

/// Anchor partial dates to the season, including winter schedules spanning the new year.
fn date_matches(start: u16, end: u16, today: u16, season: u16) -> bool {
    let anchor = |v: u16| v as u32 + if v < season { 10000 } else { 0 };
    let now = anchor(today);
    let (mut a, b) = (if start == 0 { 0 } else { anchor(start) }, if end == 0 { u32::MAX } else { anchor(end) });
    if start != 0 && end != 0 && a > b { a = a.saturating_sub(10000); }
    now >= a && now <= b
}

/// Month and day in UTC, Gregorian civil calendar.
fn civil(day: u32) -> (u8, u8) {
    let z = day + 719468; let era = z / 146097; let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153;
    ((if mp < 10 { mp + 3 } else { mp - 9 }) as u8, (doy - (153 * mp + 2) / 5 + 1) as u8)
}

fn rule_matches(rule: &[u8], day: u32, month: u8, dom: u8) -> Option<bool> {
    let rule = [b"|USB".as_slice(), b"|LSB", b"|CW"].iter().find_map(|s| rule.strip_suffix(*s)).unwrap_or(rule);
    if rule.is_empty() || rule == b"USB" || rule == b"LSB" || rule == b"CW" { return Some(true); }
    let wd = ((day + 3) % 7) as u8; // Monday = 0
    let names: [&[u8]; 7] = [b"Mo", b"Tu", b"We", b"Th", b"Fr", b"Sa", b"Su"];
    let weekday = |s: &[u8]| names.iter().position(|&n| n == s).map(|v| v as u8);
    if rule.len() == 4 && rule[1] == b'.' && (b'1'..=b'5').contains(&rule[0]) {
        return weekday(&rule[2..]).map(|w| w == wd && (dom - 1) / 7 + 1 == rule[0] - b'0');
    }
    if rule.len() == 5 && rule[2] == b'-' {
        let (a, b) = (weekday(&rule[..2])?, weekday(&rule[3..])?);
        return Some(if a <= b { (a..=b).contains(&wd) } else { wd >= a || wd <= b });
    }
    if rule.iter().all(|&b| (b'1'..=b'7').contains(&b)) { return Some(rule.contains(&(b'1' + wd))); }
    if rule.len() >= 4 && rule[0].is_ascii_digit() {
        const MONTHS: [&[u8]; 12] = [b"Jan", b"Feb", b"Mar", b"Apr", b"May", b"Jun", b"Jul", b"Aug", b"Sep", b"Oct", b"Nov", b"Dec"];
        let n = rule.len() - 3;
        if let Some(m) = MONTHS.iter().position(|&m| m == &rule[n..]) {
            let date = rule[..n].iter().try_fold(0u8, |v, b| {
                if !b.is_ascii_digit() { return None; }
                v.checked_mul(10)?.checked_add(b - b'0')
            })?;
            return Some(month == m as u8 + 1 && dom == date);
        }
    }
    let mut mask = 0u8; let mut i = 0;
    while i < rule.len() {
        if rule[i] == b',' { i += 1; continue; }
        let w = weekday(rule.get(i..i + 2)?)?; mask |= 1 << w; i += 2;
    }
    Some(mask & (1 << wd) != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transmitter_locations_are_optional_bounded_and_do_not_change_legacy_rows() {
        let cat = Catalogue::open().unwrap();
        let g = geo(&BODY[BODY.len() - 16..], BODY.len(), cat.count).unwrap();
        let mut old = BODY[..g.sites].to_vec(); old[55] = 0;
        assert!(validate_body(&old), "a catalogue without the optional trailer remains valid");
        assert_eq!(old[64..cat.offsets[7] as usize], BODY[64..cat.offsets[7] as usize]);
        assert!((0..cat.count).any(|i| cat.position(i).is_some()));
        assert!((0..cat.count).any(|i| cat.position(i).is_none()));
        assert!(cat.position(cat.count).is_none());
        for row in 0..cat.count {
            let id = site_id(&BODY[g.mapping..], row, g.bits).unwrap();
            assert_eq!(cat.position(row).is_some(), id != 0);
        }
        for cut in [1, 8, 16] { assert!(!validate_body(&BODY[..BODY.len() - cut])); }
        let mut bad = BODY.to_vec(); bad[g.sites..g.sites + 4].copy_from_slice(&i32::MAX.to_le_bytes());
        assert!(!validate_body(&bad));
        let mut bad = BODY.to_vec(); bad[g.mapping..g.mapping + 3].fill(255);
        assert!(!validate_body(&bad), "a mapping cannot point past its coordinate table");
        let mut bad = BODY.to_vec(); bad[BODY.len() - 12..BODY.len() - 8].fill(255);
        assert!(!validate_body(&bad), "bad coordinate offsets must be rejected before indexing");
    }

    #[test]
    fn legacy_ten_byte_catalogues_still_validate() {
        let mut b = std::vec![0u8; 89];
        b[..4].copy_from_slice(b"HFBC"); b[4] = 1; b[6] = 1;
        for i in 0..6 { b[8 + i * 2] = 1; }
        for (i, at) in [64u32, 74, 77, 79, 81, 83, 85, 89].iter().enumerate() { b[20+i*4..24+i*4].copy_from_slice(&at.to_le_bytes()); }
        b[52..55].copy_from_slice(b"B26");
        b[56..60].copy_from_slice(&1u32.to_le_bytes()); b[60..64].copy_from_slice(&u32::MAX.to_le_bytes());
        b[64..72].copy_from_slice(&(1440u64 << 22).to_le_bytes());
        b[74..77].copy_from_slice(&462_500u32.to_le_bytes()[..3]);
        b.extend_from_slice(b"Sample\0");
        assert!(validate_body(&b));
        b[4] = 3; assert!(!validate_body(&b));
    }

    #[test]
    fn utility_modes_preserve_weekdays_and_the_buzzer_is_usb() {
        let cat = Catalogue::open().unwrap();
        let row = (0..cat.count).find_map(|i| {
            let e = cat.entry(i)?; let mut name = [0; 48]; let n = cat.text(0, e.name, &mut name);
            (&name[..n] == b"UVB-76 / The Buzzer").then_some(e)
        }).unwrap();
        assert_eq!((row.freq, cat.mode(row)), (462_500, 3));
        assert_eq!(cat.scheduled(row, Some(cat.begin + 86400)), Some(true));
        let fri = 20_791; // 2026-12-04, days since Unix epoch
        assert_eq!(rule_matches(b"Mo,We|USB", fri, 12, 4), Some(false));
        assert_eq!(rule_matches(b"Mo,We|USB", fri + 3, 12, 7), Some(true));
        assert_eq!(rule_matches(b"|CW", fri, 12, 4), Some(true));
    }

    #[test]
    fn shipped_catalogue_is_sorted_and_bounded() {
        assert!(validate_body(BODY));
        assert!(!validate_body(&BODY[..BODY.len() - 1]));
        let cat = Catalogue::open().unwrap(); let mut prev = 0;
        for i in 0..cat.count {
            let e = cat.entry(i).unwrap(); assert!(e.freq >= prev); prev = e.freq;
            let mut text = [0; 64]; assert!(cat.text(0, e.name, &mut text) > 0);
        }
        assert!(cat.entry(cat.count).is_none());
        assert_eq!(cat.nearest(0), 0); assert_eq!(cat.nearest(u32::MAX), cat.count - 1);
    }
    #[test]
    fn utc_rules_and_overnight_use_start_day() {
        let fri = crate::gps::unix_time(41226, 233000).unwrap() / 86400;
        assert_eq!(civil(fri), (12, 4));
        assert_eq!(rule_matches(b"Mo-Fr", fri, 12, 4), Some(true));
        assert_eq!(rule_matches(b"SaSu", fri, 12, 4), Some(false));
        assert_eq!(rule_matches(b"Fr-Mo", fri + 1, 12, 5), Some(true));
        assert_eq!(rule_matches(b"1.Fr", fri, 12, 4), Some(true));
        assert_eq!(rule_matches(b"24Dec", fri, 12, 4), Some(false));
        assert_eq!(rule_matches(b"irr", fri, 12, 4), None);
        assert_eq!(rule_matches(b"999999999Dec", fri, 12, 4), None);
        assert!(date_matches(0, 430, 1204, 1025), "an April stop date is next spring in a winter season");
        assert!(date_matches(1201, 0, 105, 1025), "a December start remains valid in January");
        assert!(date_matches(1101, 228, 1204, 1025));
        assert!(!date_matches(1101, 1130, 1204, 1025));
        let cat = Catalogue::open().unwrap();
        let e = cat.entry(0).unwrap();
        assert_eq!(cat.scheduled(e, None), None);
        assert_eq!(cat.scheduled(e, Some(cat.end)), Some(false));
    }

    #[test]
    fn upcoming_starts_obey_weekdays_dates_and_expiry() {
        let cat = Catalogue::open().unwrap();
        let utc = crate::gps::unix_time(41226, 135400).unwrap(); // Friday
        let mut s = Schedule { start: 0, end: 0, rule: [0; 24], n: 0 };
        assert_eq!(s.next_start(20 * 60, utc, cat.begin, cat.end), Some(utc + 6 * 3600 + 6 * 60));
        s.rule[..5].copy_from_slice(b"Mo-Fr"); s.n = 5;
        let friday_late = crate::gps::unix_time(41226, 230000).unwrap();
        assert_eq!(s.next_start(20 * 60, friday_late, cat.begin, cat.end), crate::gps::unix_time(71226, 200000));
        s.rule.fill(0); s.rule[..4].copy_from_slice(b"1.Fr"); s.n = 4;
        assert_eq!(s.next_start(20 * 60, friday_late, cat.begin, cat.end), crate::gps::unix_time(10127, 200000));
        s.rule.fill(0); s.n = 0; s.start = 1225; s.end = 1225;
        assert_eq!(s.next_start(20 * 60, utc, cat.begin, cat.end), crate::gps::unix_time(251226, 200000));
        assert_eq!(s.next_start(20 * 60, cat.end, cat.begin, cat.end), None);
        s.rule[..3].copy_from_slice(b"irr"); s.n = 3; s.start = 0; s.end = 0;
        assert_eq!(s.next_start(20 * 60, utc, cat.begin, cat.end), None);
    }

    #[test]
    fn frequency_names_require_a_current_schedule_at_the_exact_frequency() {
        let cat = Catalogue::open().unwrap();
        let utc = crate::gps::unix_time(41226, 190600).unwrap();
        let e = cat.entry(cat.nearest(162_000)).unwrap(); // public, daily Radio Rebelde entry
        assert!(cat.active(e.freq, Some(utc)).is_some());
        assert!(cat.active(e.freq + 1, Some(utc)).is_none());
        assert!(cat.active(e.freq, None).is_none());
        assert!(cat.active(e.freq, Some(cat.end)).is_none());
    }
}
