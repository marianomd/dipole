//! Bounded ACARS application interpretation. Unknown fields always remain in the original message.
//!
//! Formats: Airframes' ACARS Message Documentation and ARINC 702 reference decoder;
//! media advisory layout: libacars. See docs/acars-content.md for coverage and references.

use crate::acars::{CUT, GAP, Msg};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value<'a> {
    Text(&'a [u8]),
    Name(&'static str),
    Number(i32, &'static str),
    Time(u32),
    Position(i32, i32), // millionths of a degree
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field<'a> {
    pub name: &'static str,
    pub value: Value<'a>,
}

const EMPTY: Field<'static> = Field {
    name: "",
    value: Value::Text(b""),
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Parsed,
    Unknown,
    Corrupt,
    Incomplete,
    Checksum,
}

pub struct Report<'a> {
    pub title: &'static str,
    pub status: Status,
    fields: [Field<'a>; 20],
    len: usize,
}

impl<'a> Report<'a> {
    fn new(title: &'static str) -> Self {
        Self {
            title,
            status: Status::Unknown,
            fields: [EMPTY; 20],
            len: 0,
        }
    }

    pub fn fields(&self) -> &[Field<'a>] {
        &self.fields[..if self.status == Status::Parsed { self.len } else { 0 }]
    }

    fn add(&mut self, name: &'static str, value: Value<'a>) {
        if self.len < self.fields.len() && !self.fields().iter().any(|f| f.name == name) {
            self.fields[self.len] = Field { name, value };
            self.len += 1;
            self.status = Status::Parsed;
        }
    }

    fn text(&mut self, name: &'static str, text: &'a [u8]) {
        let t = text.trim_ascii();
        if !t.is_empty() {
            self.add(name, Value::Text(t));
        }
    }

    fn time(&mut self, name: &'static str, text: &[u8]) {
        if let Some(t) = time(text) {
            self.add(name, Value::Time(t));
        }
    }

    fn number(&mut self, name: &'static str, text: &[u8], scale: i32, unit: &'static str) {
        if let Some(n) = signed(text).and_then(|n| n.checked_mul(scale)) {
            self.add(name, Value::Number(n, unit));
        }
    }

    fn airport(&mut self, name: &'static str, text: &'a [u8]) {
        if airport(text) {
            self.text(name, text);
        }
    }
}

fn unsigned(t: &[u8]) -> Option<u32> {
    if t.is_empty() {
        return None;
    }
    t.iter().try_fold(0u32, |n, &c| {
        c.is_ascii_digit().then_some(())?;
        n.checked_mul(10)?.checked_add((c - b'0') as u32)
    })
}

fn signed(t: &[u8]) -> Option<i32> {
    let t = t.trim_ascii();
    let (sign, t) = match t.first()? {
        b'-' | b'M' => (-1, &t[1..]),
        b'+' | b'P' => (1, &t[1..]),
        _ => (1, t),
    };
    i32::try_from(unsigned(t)?).ok()?.checked_mul(sign)
}

fn airport(t: &[u8]) -> bool {
    (t.len() == 3 || t.len() == 4) && t.iter().all(u8::is_ascii_uppercase)
}

fn time(t: &[u8]) -> Option<u32> {
    let t = t.trim_ascii();
    if !matches!(t.len(), 4 | 6) {
        return None;
    }
    let h = unsigned(&t[..2])?;
    let m = unsigned(&t[2..4])?;
    let s = if t.len() == 6 { unsigned(&t[4..])? } else { 0 };
    (h < 24 && m < 60 && s < 60).then_some(h * 3600 + m * 60 + s)
}

fn find<'a>(text: &'a [u8], word: &[u8]) -> Option<&'a [u8]> {
    let k = text.windows(word.len()).position(|w| w == word)?;
    Some(&text[k + word.len()..])
}

fn angle(t: &[u8], degrees: usize, max: u32) -> Option<i32> {
    let deg = unsigned(t.get(..degrees)?)?;
    let mins = t.get(degrees..)?;
    let mut n = 0u32;
    let mut scale = 1u32;
    let mut dot = false;
    let mut whole = 0;
    for &c in mins {
        if c == b'.' && !dot {
            dot = true;
            continue;
        }
        if !c.is_ascii_digit() {
            return None;
        }
        n = n.checked_mul(10)?.checked_add((c - b'0') as u32)?;
        if dot || whole >= 2 {
            scale = scale.checked_mul(10)?
        } else {
            whole += 1
        }
    }
    if whole != 2 || n as u64 >= 60 * scale as u64 || deg > max || (deg == max && n != 0) {
        return None;
    }
    Some((deg * 1_000_000 + ((n as u64 * 1_000_000) / (60 * scale as u64)) as u32) as i32)
}

/// NDDMM[.fraction] EDDDMM[.fraction], or packed decimal minutes, with optional separators.
pub fn position(t: &[u8]) -> Option<(i32, i32)> {
    let sign_lat = match *t.first()? {
        b'N' => 1,
        b'S' => -1,
        _ => return None,
    };
    let split = t.iter().position(|c| matches!(c, b'E' | b'W'))?;
    let lat = t
        .get(1..split)?
        .trim_ascii()
        .strip_suffix(b"/")
        .unwrap_or(&t[1..split])
        .trim_ascii();
    let lon = t
        .get(split + 1..)?
        .trim_ascii_start()
        .split(|c| !c.is_ascii_digit() && *c != b'.')
        .next()?;
    let lon_degrees = if lon.split(|&c| c == b'.').next()?.len() == 4 { 2 } else { 3 };
    Some((
        angle(lat, 2, 90)? * sign_lat,
        angle(lon, lon_degrees, 180)? * if t[split] == b'W' { -1 } else { 1 },
    ))
}

fn app_body(t: &[u8]) -> &[u8] {
    let t = t.trim_ascii();
    let t = t.strip_prefix(b"- ").unwrap_or(t);
    if t.starts_with(b"#")
        && t.get(1..4)
            .is_some_and(|s| s.iter().all(u8::is_ascii_alphanumeric))
    {
        &t[4..]
    } else {
        t
    }
}

/// ARINC 702 uses reflected IBM-SDLC with its hexadecimal nibbles in reverse order.
pub fn checksum(t: &[u8]) -> u16 {
    let mut crc = 0xffffu16;
    for &c in t {
        crc ^= c as u16;
        for _ in 0..8 {
            crc = (crc >> 1) ^ if crc & 1 != 0 { 0x8408 } else { 0 }
        }
    }
    let c = crc ^ 0xffff;
    ((c & 15) << 12) | ((c & 240) << 4) | ((c & 3840) >> 4) | ((c & 61440) >> 12)
}

fn hex(t: &[u8]) -> Option<u32> {
    if t.is_empty() || t.len() > 8 {
        return None;
    }
    t.iter()
        .try_fold(0u32, |n, c| Some(n * 16 + (*c as char).to_digit(16)?))
}

struct Bits<'a> {
    hex: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn read(&mut self, n: usize) -> Option<u32> {
        if n > 32 || self.at.checked_add(n)? > self.hex.len() * 4 {
            return None;
        }
        let mut out = 0;
        for _ in 0..n {
            let nibble = hex(&self.hex[self.at / 4..self.at / 4 + 1])?;
            out = (out << 1) | ((nibble >> (3 - self.at % 4)) & 1);
            self.at += 1;
        }
        Some(out)
    }
}

fn extend(value: u32, width: u32) -> i32 {
    ((value << (32 - width)) as i32) >> (32 - width)
}

fn crc_byte(mut crc: u16, value: u8) -> u16 {
    crc ^= (value as u16) << 8;
    for _ in 0..8 {
        crc = (crc << 1) ^ if crc & 0x8000 != 0 { 0x1021 } else { 0 }
    }
    crc
}

fn adsc_groups(r: &mut Report<'_>, t: &[u8]) -> Option<()> {
    let mut at = 0;
    while at < t.len() {
        let tag = hex(t.get(at..at + 2)?)?;
        let bytes = match tag {
            3 => 1,
            6 => 0,
            7 | 9 | 10 | 18 | 19 | 20 => 10,
            12 => 6,
            13 => 17,
            14 | 15 => 5,
            16 => 4,
            17 => 3,
            22 => 8,
            23 => 9,
            _ => break,
        };
        at += 2;
        let end = at + bytes * 2;
        let mut b = Bits {
            hex: t.get(at..end)?,
            at: 0,
        };
        match tag {
            7 | 9 | 10 | 18 | 19 | 20 => {
                let lat = extend(b.read(21)?, 21) as i64 * 90_000_000 / 524288;
                let lon = extend(b.read(21)?, 21) as i64 * 90_000_000 / 524288;
                let alt = extend(b.read(16)?, 16) * 4;
                let seconds = b.read(15)? / 8;
                if lat.unsigned_abs() > 90_000_000 {
                    return None;
                }
                r.add("Position", Value::Position(lat as i32, lon as i32));
                r.add("Altitude", Value::Number(alt, "ft"));
                r.add("Past hour", Value::Number(seconds as i32, "s"));
                if tag == 9 {
                    r.add("Priority", Value::Name("Emergency"))
                }
            }
            14 | 15 => {
                let invalid = b.read(1)? != 0;
                let heading = (extend(b.read(12)?, 12) * 90 / 1024).rem_euclid(360);
                let speed = b.read(13)? / 2;
                let vertical = extend(b.read(12)?, 12) * 16;
                if !invalid {
                    r.add(
                        if tag == 14 { "Track" } else { "Heading" },
                        Value::Number(heading, "deg"),
                    )
                }
                r.add(
                    if tag == 14 {
                        "Ground speed"
                    } else {
                        "True airspeed"
                    },
                    Value::Number(speed as i32, "kt"),
                );
                r.add("Vertical speed", Value::Number(vertical, "ft/min"));
            }
            16 => {
                let speed = b.read(9)? / 2;
                let invalid = b.read(1)? != 0;
                let direction = (extend(b.read(9)?, 9) * 90 / 128).rem_euclid(360);
                let temperature = extend(b.read(12)?, 12) / 4;
                r.add("Wind speed", Value::Number(speed as i32, "kt"));
                if !invalid {
                    r.add("Wind from", Value::Number(direction, "deg"))
                }
                r.add("Temperature", Value::Number(temperature, "C"));
            }
            _ => {}
        }
        at = end;
    }
    Some(())
}

fn arinc622<'a>(r: &mut Report<'a>, t: &'a [u8], up: bool) -> bool {
    let Some(at) = t
        .windows(4)
        .position(|w| matches!(w, b".ADS" | b".AT1" | b".CR1" | b".CC1" | b".DR1" | b".DIS"))
    else {
        return false;
    };
    let header = &t[at + 1..];
    r.title = if header.starts_with(b"ADS") {
        "ADS-C report"
    } else {
        "Controller data link"
    };
    let Some(prefix) = header.get(..10) else {
        return true;
    };
    let bytes = &header[10..];
    if bytes.len() < 4 || !bytes.len().is_multiple_of(2) || !bytes.iter().all(u8::is_ascii_hexdigit)
    {
        return true;
    }
    let mut crc = 0xffff;
    for &c in prefix {
        crc = crc_byte(crc, c)
    }
    for pair in bytes.as_chunks::<2>().0 {
        crc = crc_byte(crc, hex(pair).unwrap_or(0) as u8)
    }
    if crc != 0x1d0f {
        r.status = Status::Checksum;
        return true;
    }
    // Uplinks contain contract requests, not aircraft position groups.
    if header.starts_with(b"ADS") && !up && adsc_groups(r, &bytes[..bytes.len() - 4]).is_none() {
        r.status = Status::Incomplete;
    }
    true
}

fn arinc702<'a>(r: &mut Report<'a>, t: &'a [u8]) -> bool {
    // H1's transport wrapper is outside the ARINC application checksum.
    let t = t.strip_prefix(b"/.").unwrap_or(t);
    let response = t.starts_with(b"RESREQ/");
    if !response && !t.get(3).is_some_and(|c| matches!(c, b'/' | b'N' | b'S')) {
        return false;
    }
    let title = match t.get(..3) {
        Some(b"RES") if response => "Response to request",
        Some(b"PRG") => "Flight progress",
        Some(b"FPN") => "Flight plan",
        Some(b"POS") => "Position report",
        Some(b"INI") => "Initial report",
        Some(b"INR") => "In-range report",
        Some(b"PER") => "Performance report",
        Some(b"WXR") => "Weather report",
        Some(b"FTX") => "Crew message",
        _ => return false,
    };
    if !t.contains(&b'/') {
        return false;
    }
    r.title = title;
    let Some(n) = t.len().checked_sub(4) else {
        return true;
    };
    if hex(&t[n..]) != Some(checksum(&t[..n]) as u32) {
        r.status = Status::Checksum;
        return true;
    }
    let t = &t[..n];
    if let Some(body) = t.strip_prefix(b"POS") {
        position_fields(r, body)
    }
    for f in t.split(|&c| c == b'/').skip(1) {
        let Some(code) = f.get(..2) else { continue };
        let body = &f[2..];
        let mut parts = body.split(|&c| c == b',');
        let first = parts.next().unwrap_or_default();
        match code {
            b"FN" => r.text("Flight", body),
            b"DT" => {
                let count = body.split(|&c| c == b',').count();
                let destination = if count == 9 {
                    parts.next().unwrap_or_default()
                } else {
                    first
                };
                if matches!(count, 4 | 5 | 9) && airport(destination) {
                    r.airport("Destination", destination);
                    r.text("Runway", parts.next().unwrap_or_default());
                    // Fuel units and scale vary by aircraft; preserve the received code explicitly.
                    r.text("Fuel code", parts.next().unwrap_or_default());
                    r.time("ETA", parts.next().unwrap_or_default());
                }
            }
            b"DA" => r.airport("Origin", first),
            b"TS" => {
                r.time("Reported", first);
            }
            b"ET" => r.time("ETA", first),
            b"TD" => r.time("Departure", first),
            b"FX" => r.text("Text", body),
            b"FB" => r.text("Fuel code", body),
            b"PS" => {
                if parts.clone().count() + 1 == 14 {
                    position_fields(r, body);
                } else {
                    if let Some((lat, lon)) = position(first) {
                        r.add("Position", Value::Position(lat, lon))
                    }
                    if parts.clone().count() + 1 == 9 {
                        let last_time = parts.next().unwrap_or_default();
                        r.number("Altitude", parts.next().unwrap_or_default(), 100, "ft");
                        r.text("Last waypoint", parts.next().unwrap_or_default());
                        let next_time = parts.next().unwrap_or_default();
                        r.text("Next waypoint", parts.next().unwrap_or_default());
                        r.time("Reported", last_time);
                        r.time("Next fix ETA", next_time);
                        r.number("Temperature", parts.next().unwrap_or_default(), 1, "C");
                    }
                }
            }
            b"DQ" => r.number("Requested alt", first, 100, "ft"),
            b"RI" | b"RF" | b"RM" | b"RP" | b"RS" => r.text("Route", body),
            b"GA" => r.text("Ground", body),
            b"RN" => r.text("Route number", body),
            _ => {}
        }
    }
    true
}

fn position_fields<'a>(r: &mut Report<'a>, t: &'a [u8]) {
    let Some((lat, lon)) = position(t) else {
        return;
    };
    r.add("Position", Value::Position(lat, lon));
    let mut parts = t.split(|&c| c == b',');
    if parts.clone().count() >= 10 {
        parts.next();
        r.text("Last waypoint", parts.next().unwrap_or_default());
        r.time("Reported", parts.next().unwrap_or_default());
        r.number("Altitude", parts.next().unwrap_or_default(), 100, "ft");
        r.text("Next waypoint", parts.next().unwrap_or_default());
        r.time("Next fix ETA", parts.next().unwrap_or_default());
    }
}

fn event<'a>(r: &mut Report<'a>, label: [u8; 2], t: &'a [u8]) -> bool {
    let (title, name) = match &label {
        b"QP" => ("Gate departure", "Off-block"),
        b"QQ" => ("Takeoff report", "Takeoff"),
        b"QR" => ("Landing report", "Landing"),
        b"QS" => ("Gate arrival", "On-block"),
        _ => return false,
    };
    r.title = title;
    if let (Some(from), Some(to), Some(at)) = (t.get(..4), t.get(4..8), t.get(8..12)) {
        if airport(from) && airport(to) && time(at).is_some() {
            r.airport("Origin", from);
            r.airport("Destination", to);
            r.time(name, at);
        }
    }
    true
}

fn media<'a>(r: &mut Report<'a>, t: &'a [u8]) {
    r.title = "Data-link status";
    if t.len() < 10 || t[0] != b'0' || !matches!(t[1], b'E' | b'L') {
        return;
    }
    let name = match t[2] {
        b'V' => "VHF ACARS",
        b'2' => "VDL2",
        b'H' => "HF",
        b'S' => "SATCOM",
        b'G' => "Globalstar",
        b'C' => "ICO Satcom",
        b'X' => "Inmarsat",
        b'I' => "Iridium",
        _ => return,
    };
    let Some(at) = time(&t[3..9]) else { return };
    let mut parts = t[9..].splitn(2, |&c| c == b'/');
    let available = parts.next().unwrap_or_default();
    if !available.iter().all(|c| b"VSHGC2XI".contains(c)) {
        return;
    }
    r.add("Link", Value::Name(name));
    r.add(
        "Status",
        Value::Name(if t[1] == b'E' { "Established" } else { "Lost" }),
    );
    r.add("Reported", Value::Time(at));
    for (code, name) in [
        (b'V', "VHF available"),
        (b'2', "VDL2 available"),
        (b'H', "HF available"),
        (b'S', "Satcom available"),
        (b'I', "Iridium available"),
    ] {
        if available.contains(&code) {
            r.add(name, Value::Name("Yes"))
        }
    }
    if let Some(more) = parts.next() {
        r.text("Text", more)
    }
}

fn tagged<'a>(r: &mut Report<'a>, t: &'a [u8]) {
    for f in t.split(|c| matches!(c, b'/' | b'\n' | b'\r')) {
        let f = f.trim_ascii();
        if let Some(fid) = f.strip_prefix(b"FID") {
            let mut fields = fid.trim_ascii().split(|&c| c == b',');
            let flight = fields.next().unwrap_or_default();
            if (4..=8).contains(&flight.len()) && flight.iter().all(u8::is_ascii_alphanumeric)
                && flight[..2].iter().all(u8::is_ascii_uppercase) {
                r.text("Flight", flight);
                for field in fields {
                    if let Some((lat, lon)) = position(field.trim_ascii()) {
                        r.add("Position", Value::Position(lat, lon));
                    }
                }
            }
        }
        let k = f.iter().position(|c| matches!(c, b' ' | b':' | b'='));
        let Some(k) = k else { continue };
        let value = f[k + 1..].trim_ascii();
        match &f[..k] {
            b"POS" | b"POSITION" => {
                if let Some((lat, lon)) = position(value) {
                    r.add("Position", Value::Position(lat, lon))
                }
            }
            b"ALT" => r.number("Altitude", value, 1, "ft"),
            b"FL" => r.number("Altitude", value, 100, "ft"),
            b"SPD" | b"GS" => r.number("Ground speed", value, 1, "kt"),
            b"TAS" => r.number("True airspeed", value, 1, "kt"),
            b"HDG" => r.number("Heading", value, 1, "deg"),
            b"SAT" | b"TEMP" => r.number("Temperature", value, 1, "C"),
            b"UTC" => r.time("Reported", value),
            b"ETA" => r.time("ETA", value),
            b"FOB" | b"FB" => r.text("Fuel code", value),
            b"ORIG" => r.airport("Origin", value),
            b"DEST" | b"AD" => r.airport("Destination", value),
            _ => {}
        }
    }
}

fn weather_request<'a>(r: &mut Report<'a>, t: &'a [u8]) -> bool {
    if find(t, b"WXRQ").is_none() { return false; }
    r.title = "Weather request";
    let head = t.split(|&c| c == b'\n').next().unwrap_or(t);
    if let Some(route) = head.windows(9).find(|w| w[4] == b'/' && airport(&w[..4]) && airport(&w[5..])) {
        r.airport("Origin", &route[..4]);
        r.airport("Destination", &route[5..]);
    }
    let mut station = 0;
    static STATIONS: [&str; 8] = ["Weather station 1", "Weather station 2", "Weather station 3", "Weather station 4",
        "Weather station 5", "Weather station 6", "Weather station 7", "Weather station 8"];
    for f in t.split(|&c| c == b'/') {
        let f = f.trim_ascii();
        if let Some(code) = f.strip_prefix(b"TYP ") {
            r.text("Request type code", code);
        }
        if let Some(code) = f.strip_prefix(b"STA ") {
            let code = code.trim_ascii();
            if station < STATIONS.len() && airport(code) {
                r.text(STATIONS[station], code);
                station += 1;
            }
        }
    }
    true
}

fn weather<'a>(r: &mut Report<'a>, t: &'a [u8]) -> bool {
    let (title, data) = if let Some(t) = find(t, b"METAR ") {
        ("Airport weather", t)
    } else if let Some(t) = find(t, b"SPECI ") {
        ("Special weather", t)
    } else if let Some(t) = find(t, b"TAF ") {
        ("Weather forecast", t)
    } else {
        return false;
    };
    let mut words = data
        .split(u8::is_ascii_whitespace)
        .filter(|s| !s.is_empty());
    let first = words.next().unwrap_or_default();
    r.title = title;
    r.airport("Airport", first);
    for word in words {
        if word.len() == 7
            && word[6] == b'Z'
            && unsigned(&word[..2]).is_some_and(|n| (1..=31).contains(&n))
        {
            r.text("Day", &word[..2]);
            r.time("Reported", &word[2..6]);
        } else if word.ends_with(b"KT") || word.ends_with(b"MPS") {
            r.text("Wind", word);
        } else if word == b"CAVOK" {
            r.add("Visibility", Value::Name("10+ km; no low cloud"));
        } else if word.len() == 4 && unsigned(word).is_some() {
            r.number("Visibility", word, 1, "m");
        } else if word.len() == 5 && word[0] == b'Q' {
            r.number("Pressure", &word[1..], 1, "hPa");
        } else if word.len() <= 7
            && word.contains(&b'/')
            && word
                .iter()
                .all(|c| c.is_ascii_digit() || matches!(c, b'M' | b'/'))
        {
            let mut pair = word.split(|&c| c == b'/');
            r.number("Temperature", pair.next().unwrap_or_default(), 1, "C");
            r.number("Dew point", pair.next().unwrap_or_default(), 1, "C");
        } else if [b"FEW".as_slice(), b"SCT", b"BKN", b"OVC", b"SKC", b"NSC"]
            .iter()
            .any(|s| word.starts_with(s))
        {
            r.text("Cloud", word);
        }
    }
    true
}

/// Interpret only intact received messages. A recognised family alone is not counted as decoded content.
pub fn decode<'a>(m: &Msg, text: &'a [u8]) -> Report<'a> {
    let mut r = Report::new("Message content");
    if !m.crc_ok() {
        r.status = Status::Corrupt;
        return r;
    }
    if m.flags & (CUT | GAP) != 0 {
        r.status = Status::Incomplete;
        return r;
    }
    let raw = text.trim_ascii();
    let t = app_body(raw);
    if raw.is_empty() {
        r.title = if m.label == [b'_', crate::acars::DEL] { "Acknowledgement" } else { "Message without text" };
        r.add("Message type", Value::Name(crate::acars::label(m.label).meaning));
        r.add("Content", Value::Name("No application text"));
        return r;
    }
    if &m.label == b"SQ" {
        r.title = "Ground station";
        if let Some(q) = crate::acars::squitter(raw) {
            r.text("Airport", &raw[4..11]);
            r.text("Provider", &raw[2..4]);
            if let Some((lat, lon)) = q.pos {
                r.add(
                    "Position",
                    Value::Position(
                        (lat as i64 * 1_000_000 / 60) as i32,
                        (lon as i64 * 1_000_000 / 60) as i32,
                    ),
                )
            }
            if let Some(f) = q.vhf {
                r.add("Also on", Value::Number(f as i32, "kHz"))
            }
        }
        return r;
    }
    if &m.label == b"SA" {
        media(&mut r, raw);
        return r;
    }
    if event(&mut r, m.label, raw) {
        return r;
    }
    if &m.label == b"QF" && raw.len() >= 10 {
        r.title = "Takeoff report";
        if airport(&raw[..3]) && airport(&raw[7..10]) && time(&raw[3..7]).is_some() {
            r.airport("Origin", &raw[..3]);
            r.airport("Destination", &raw[7..10]);
            r.time("Takeoff", &raw[3..7]);
        }
        return r;
    }
    if &m.label == b"Q2" {
        r.title = "Arrival estimate";
        if let Some(ds) = find(raw, b"/DS ") {
            r.airport("Destination", ds.trim_ascii())
        }
        let at = raw
            .split(u8::is_ascii_whitespace)
            .find(|s| !s.is_empty())
            .unwrap_or_default();
        r.time("ETA", at);
        return r;
    }
    if matches!(&m.label, b"H1" | b"B6" | b"AA" | b"BA" | b"A6") && arinc622(&mut r, t, m.up()) {
        return r;
    }
    if arinc702(&mut r, t) {
        return r;
    }
    if weather(&mut r, t) {
        return r;
    }
    if &m.label == b"5U" && weather_request(&mut r, raw) { return r; }
    if let Some(body) = t.strip_prefix(b"POS").or_else(|| t.strip_prefix(b"RCL")) {
        position_fields(&mut r, body);
        if r.status == Status::Parsed {
            r.title = "Position report"
        }
    }
    if raw.starts_with(b"#DFB") {
        r.title = "Aircraft data report"
    } else if raw.starts_with(b"#CFB") {
        r.title = "Maintenance report"
    }
    tagged(&mut r, t);
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{format, vec::Vec};

    fn msg(label: &[u8; 2]) -> Msg {
        let mut m = Msg::default();
        m.label = *label;
        m
    }
    fn has(r: &Report<'_>, name: &str, value: Value<'_>) -> bool {
        r.fields()
            .iter()
            .any(|f| f.name == name && f.value == value)
    }
    fn checked(t: &[u8]) -> Vec<u8> {
        let mut out = t.to_vec();
        out.extend_from_slice(format!("{:04X}", checksum(t)).as_bytes());
        out
    }

    #[test]
    fn progress_and_flight_plan_extract_checked_fields_without_inventing_fuel_units() {
        for kind in ["PRG", "FPN", "INI", "INR", "PER", "WXR", "FTX"] {
            let t = checked(format!("{kind}/FNZZ123/DTTEST,08R,78,235959,29").as_bytes());
            let r = decode(&msg(b"H1"), &t);
            assert_eq!(r.status, Status::Parsed, "{kind}");
            assert!(has(&r, "Destination", Value::Text(b"TEST")));
            assert!(has(&r, "ETA", Value::Time(86399)));
            assert!(has(&r, "Fuel code", Value::Text(b"78")));
            assert!(
                !r.fields()
                    .iter()
                    .any(|f| matches!(f.value, Value::Number(_, "kg" | "lb")))
            );
        }
    }

    #[test]
    fn arinc_checksum_changes_and_incomplete_or_corrupt_frames_do_not_become_facts() {
        let mut t = checked(b"PRG/FNZZ123/DTTEST,08R,78,235959");
        t[7] = b'X';
        let r = decode(&msg(b"H1"), &t);
        assert_eq!(r.status, Status::Checksum);
        assert!(r.fields().is_empty());
        for flags in [crate::acars::CRC_BAD, GAP, CUT] {
            let mut m = msg(b"H1");
            m.flags = flags;
            let r = decode(&m, b"METAR TEST 111200Z 18010KT 9999 20/10 Q1013");
            assert!(matches!(r.status, Status::Corrupt | Status::Incomplete));
            assert!(r.fields().is_empty());
        }
    }

    #[test]
    fn h1_wrappers_and_response_reports_keep_the_application_checksum_boundary() {
        for kind in ["POS", "RESREQ"] {
            let data = checked(format!("{kind}/FNZZ123/PSN49123W123158,FIXAA,123000,350,FIXBB,124500,0,0,0,0,0,0,0,0").as_bytes());
            let mut wrapped = b"#M2B/.".to_vec();
            wrapped.extend_from_slice(&data);
            let r = decode(&msg(b"H1"), &wrapped);
            assert_eq!(r.status, Status::Parsed);
            assert_eq!(r.title, if kind == "POS" { "Position report" } else { "Response to request" });
            for (name, value) in [
                ("Flight", Value::Text(b"ZZ123")),
                ("Position", Value::Position(49_205_000, -123_263_333)),
                ("Altitude", Value::Number(35000, "ft")),
                ("Reported", Value::Time(45000)),
                ("Last waypoint", Value::Text(b"FIXAA")),
                ("Next waypoint", Value::Text(b"FIXBB")),
                ("Next fix ETA", Value::Time(45900)),
            ] { assert!(has(&r, name, value), "{kind}: {name}"); }
            let end = wrapped.len() - 1;
            wrapped[end] = if wrapped[end] == b'0' { b'1' } else { b'0' };
            let r = decode(&msg(b"H1"), &wrapped);
            assert_eq!(r.status, Status::Checksum);
            assert!(r.fields().is_empty());
        }
    }

    #[test]
    fn nine_field_position_variant_uses_its_own_order() {
        let data = checked(b"PRG/PSN49123W123158,123000,350,FIXAA,124500,FIXBB,M55,0,0");
        let r = decode(&msg(b"H1"), &data);
        for (name, value) in [
            ("Altitude", Value::Number(35000, "ft")),
            ("Reported", Value::Time(45000)),
            ("Next fix ETA", Value::Time(45900)),
            ("Last waypoint", Value::Text(b"FIXAA")),
            ("Next waypoint", Value::Text(b"FIXBB")),
            ("Temperature", Value::Number(-55, "C")),
        ] { assert!(has(&r, name, value), "{name}"); }
    }

    #[test]
    fn tagged_flight_reports_allow_spaces_and_unpadded_longitude() {
        assert_eq!(position(b"N 4912.30 W 2323.40"), Some((49_205_000, -23_390_000)));
        let r = decode(&msg(b"16"), b"/UTC 123000/FID ZZ123,999,N 4912.30 W 2323.40,000");
        assert!(has(&r, "Flight", Value::Text(b"ZZ123")));
        assert!(has(&r, "Reported", Value::Time(45000)));
        assert!(has(&r, "Position", Value::Position(49_205_000, -23_390_000)));
        assert_eq!(r.fields().len(), 3, "unidentified numeric columns stay in Original");
    }

    #[test]
    fn weather_requests_name_routes_and_requested_stations_without_guessing_type_codes() {
        let r = decode(&msg(b"5U"), b"WXRQ TEST/MOCK\n/TYP 2/STA TEST/STA MOCK/STA XXXX");
        assert_eq!(r.title, "Weather request");
        assert!(has(&r, "Origin", Value::Text(b"TEST")));
        assert!(has(&r, "Destination", Value::Text(b"MOCK")));
        assert!(has(&r, "Request type code", Value::Text(b"2")));
        assert!(has(&r, "Weather station 3", Value::Text(b"XXXX")));
        assert_eq!(decode(&msg(b"5U"), b"UNKNOWN TEST/MOCK").status, Status::Unknown);
    }

    #[test]
    fn empty_messages_explain_the_absence_of_application_text() {
        for label in [[b'_', crate::acars::DEL], *b"Q0"] {
            let r = decode(&msg(&label), b"");
            assert_eq!(r.status, Status::Parsed);
            assert_eq!(r.title, if label[0] == b'_' { "Acknowledgement" } else { "Message without text" });
            assert!(has(&r, "Content", Value::Name("No application text")));
            let mut bad = msg(&label); bad.flags = crate::acars::CRC_BAD;
            assert_eq!(decode(&bad, b"").status, Status::Corrupt);
        }
    }

    #[test]
    fn coordinates_use_decimal_minutes_and_validate_ranges() {
        assert_eq!(position(b"N49123W123158"), Some((49_205_000, -123_263_333)));
        assert_eq!(
            position(b"S3456.7/W05823.4"),
            Some((-34_945_000, -58_390_000))
        );
        assert_eq!(position(b"N9000E18000"), Some((90_000_000, 180_000_000)));
        for t in [
            b"N9060E18000".as_slice(),
            b"N9001E18000",
            b"N4960W12300",
            b"N4900E18100",
            b"N4900W123",
            b"N49W12300",
            b"N491111111111111111111111111111W12300",
        ] {
            assert_eq!(position(t), None, "{t:?}")
        }
    }

    #[test]
    fn position_reports_work_packed_and_in_tagged_airline_reports() {
        let r = decode(&msg(b"H1"), b"#M1BPOSN49123W123158,123000,350");
        assert!(has(
            &r,
            "Position",
            Value::Position(49_205_000, -123_263_333)
        ));
        let r = decode(
            &msg(b"80"),
            b"POS N49123W123158/FL 350/SPD 420/SAT M55/ETA 120000/DEST TEST",
        );
        for (name, value) in [
            ("Altitude", Value::Number(35000, "ft")),
            ("Ground speed", Value::Number(420, "kt")),
            ("Temperature", Value::Number(-55, "C")),
            ("ETA", Value::Time(43200)),
        ] {
            assert!(has(&r, name, value))
        }
    }

    #[test]
    fn standard_events_and_destination_reports_validate_times_and_airports() {
        for label in [b"QP", b"QQ", b"QR", b"QS"] {
            let r = decode(&msg(label), b"TESTMOCK1234");
            assert_eq!(r.status, Status::Parsed);
            assert!(has(&r, "Origin", Value::Text(b"TEST")));
            assert!(has(&r, "Destination", Value::Text(b"MOCK")));
            assert_eq!(decode(&msg(label), b"TESTMOCK2560").status, Status::Unknown);
        }
        let r = decode(&msg(b"QF"), b"AAA2210BBB");
        assert!(has(&r, "Takeoff", Value::Time(79800)));
        let r = decode(&msg(b"Q2"), b"   2034  94/DS TEST");
        assert!(has(&r, "Destination", Value::Text(b"TEST")));
        assert!(has(&r, "ETA", Value::Time(74040)));
    }

    #[test]
    fn media_advisories_name_the_current_link_and_established_or_lost_state() {
        let r = decode(&msg(b"SA"), b"0EV192001VS");
        assert!(has(&r, "Link", Value::Name("VHF ACARS")));
        assert!(has(&r, "Status", Value::Name("Established")));
        assert!(has(&r, "Reported", Value::Time(69601)));
        assert!(has(&r, "Satcom available", Value::Name("Yes")));
        let r = decode(&msg(b"SA"), b"0L2235959V/");
        assert!(has(&r, "Status", Value::Name("Lost")));
        for t in [
            b"6EV192001VS".as_slice(),
            b"0EV996001VS",
            b"0EV192001Q",
            b"0EQ192001VS",
        ] {
            assert_eq!(decode(&msg(b"SA"), t).status, Status::Unknown)
        }
    }

    #[test]
    fn metar_extracts_weather_and_preserves_cloud_codes() {
        let r = decode(
            &msg(b"H1"),
            b"METAR TEST 111230Z 18012KT 9999 BKN020 M05/M10 Q1009",
        );
        for (name, value) in [
            ("Airport", Value::Text(b"TEST")),
            ("Temperature", Value::Number(-5, "C")),
            ("Dew point", Value::Number(-10, "C")),
            ("Pressure", Value::Number(1009, "hPa")),
            ("Wind", Value::Text(b"18012KT")),
            ("Cloud", Value::Text(b"BKN020")),
        ] {
            assert!(has(&r, name, value), "{name}")
        }
        assert!(has(
            &decode(&msg(b"H1"), b"METAR TEST 111230Z 18012KT CAVOK 20/10 Q1013"),
            "Visibility",
            Value::Name("10+ km; no low cloud")
        ));
    }

    fn binary_message(bytes: &[u8]) -> Vec<u8> {
        let head = b"ADS.TEST01";
        let mut crc = 0xffff;
        for &c in head.iter().chain(bytes) {
            crc = crc_byte(crc, c)
        }
        let mut out = b"/MOCKAYA.".to_vec();
        out.extend_from_slice(head);
        for &c in bytes.iter().chain(&(crc ^ 0xffff).to_be_bytes()) {
            out.extend_from_slice(format!("{c:02X}").as_bytes())
        }
        out
    }

    #[test]
    fn adsc_basic_report_and_earth_reference_decode_after_application_crc() {
        let mut bits = Vec::new();
        for (v, n) in [
            (7, 8),
            (0, 21),
            (0, 21),
            (8750, 16),
            (24000, 15),
            (0, 7),
            (14, 8),
            (0, 1),
            (0, 12),
            (840, 13),
            (0, 12),
            (0, 2),
        ] {
            for bit in (0..n).rev() {
                bits.push(((v >> bit) & 1) as u8)
            }
        }
        let bytes: Vec<_> = bits
            .as_chunks::<8>()
            .0
            .iter()
            .map(|b| b.iter().fold(0, |n, c| (n << 1) | c))
            .collect();
        let mut t = binary_message(&bytes);
        let r = decode(&msg(b"B6"), &t);
        assert_eq!(r.status, Status::Parsed);
        assert!(has(&r, "Altitude", Value::Number(35000, "ft")));
        assert!(has(&r, "Ground speed", Value::Number(420, "kt")));
        assert!(has(&r, "Position", Value::Position(0, 0)));
        assert!(has(&r, "Past hour", Value::Number(3000, "s")));
        let last = t.len() - 1;
        t[last] = if t[last] == b'0' { b'1' } else { b'0' };
        assert_eq!(decode(&msg(b"B6"), &t).status, Status::Checksum);
        let short = binary_message(&[7, 0, 0]);
        assert_eq!(decode(&msg(b"B6"), &short).status, Status::Incomplete);
    }

    #[test]
    fn unknown_machine_numbers_are_not_guessed() {
        let r = decode(&msg(b"H1"), b"#DFB123 456 789 60000");
        assert_eq!(r.status, Status::Unknown);
        assert!(r.fields().is_empty());
    }

    #[test]
    fn adsc_reference_packet_matches_published_position_altitude_and_speed() {
        // Public libacars programming-guide example, not captured user traffic.
        let t=b"#M1B/B6 LHWE1YA.ADS.N572UP07263B5872A048C9F21C1F0E5B88D700000239";
        let r=decode(&msg(b"H1"),t);
        assert_eq!(r.status,Status::Parsed);
        assert!(has(&r,"Altitude",Value::Number(35996,"ft")));
        assert!(has(&r,"Ground speed",Value::Number(430,"kt")));
        assert!(r.fields().iter().any(|f| matches!(f.value,Value::Position(lat,lon) if (lat-53_763_485).abs()<2 && (lon-20_149_097).abs()<2)));
    }

    #[test]
    fn arbitrary_and_cut_inputs_remain_bounded() {
        let mut seed = 0x12345678u32;
        let mut text = [0u8; crate::acars::JOIN_MAX];
        for len in 0..=text.len() {
            for c in &mut text[..len] {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                *c = (seed >> 24) as u8
            }
            for label in [b"H1", b"80", b"Q2", b"SA", b"SQ", b"B6"] {
                let r = decode(&msg(label), &text[..len]);
                assert!(r.fields().len() <= 20)
            }
        }
    }
}
