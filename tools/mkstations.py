#!/usr/bin/env python3
"""Pack an EiBi season CSV into the radio's compact HF station catalogue.

Usage: python tools/mkstations.py --url http://www.eibispace.de/dx/sked-b26.csv
Or --csv FILE for a downloaded season; regenerates assets/hf-stations.bin and its source notice.
The source explicitly permits use and redistribution within third-party software.
"""
import argparse
import csv
import datetime as dt
import hashlib
import io
import json
from pathlib import Path
import re
import struct
import unicodedata
import urllib.request
from collections import Counter
from txsites import parse_sites, position

ROOT = Path(__file__).resolve().parents[1]
SERVICES = json.loads((ROOT / "assets/hf-station-services.json").read_text(encoding="utf-8"))["services"]

def ascii_text(s):
    return unicodedata.normalize("NFKD", s).encode("ascii", "ignore").decode().strip()

def pack(raw, season, sites=None):
    records = []
    locations = {}
    for r in list(csv.reader(io.StringIO(raw.decode("latin1")), delimiter=";"))[1:]:
        if len(r) < 11 or not 1600 <= float(r[0]) < 30000:
            continue
        persistence = int(r[8] or "0") % 90
        if persistence == 8 or persistence == 4 and season[0].lower() != "b" or persistence == 5 and season[0].lower() != "a":
            continue
        freq = round(float(r[0]) * 100)
        times = r[1].split("-")
        if len(times) != 2 or not all(re.fullmatch(r"\d{4}", t) for t in times):
            continue
        start, end = [int(t[:2]) * 60 + int(t[2:]) for t in times]
        if not 0 <= start < 1440 or not 0 <= end <= 1440 or any(int(t[2:]) >= 60 for t in times):
            continue
        # EiBi's persistence 6 has validity dates; permanent services' dates are informational only.
        dates = tuple(int(re.match(r"\d*", r[i])[0] or "0") for i in (9, 10)) if persistence == 6 else (0, 0)
        hint = SERVICES.get(r[4], {})
        mode = (r[2] if r[2] in ("USB", "LSB") else hint.get("mode")
                or ("CW" if r[5] == "-CW" else "USB" if r[5] in ("-TY", "-HF") or "Fax" in r[4] else None))
        # Keep modulation separate from weekdays in the shared rule table.
        rule = r[2] if not mode or r[2] == mode else r[2] + "|" + mode
        record = (freq, start, end, ascii_text(hint.get("name", r[4])), ascii_text(hint.get("language", r[5])), ascii_text(r[3]), ascii_text(rule), dates)
        records.append(record)
        locations.setdefault(record, set()).add(position(sites or {}, r[3], r[7]))
    # Coalesce overlapping/adjacent windows only for the same service, calendar and transmitter.
    # Overnight windows stay anchored to their start day, as the receiver's weekday rules require.
    groups = {}
    for r in sorted(set(records)):
        site = next(iter(locations[r])) if len(locations[r]) == 1 else None
        groups.setdefault((r[0], r[3:], site), []).append(r)
    merged, merged_locations = [], {}
    for rows in groups.values():
        first = rows[0]
        start, end = first[1], first[2] + (1440 if first[2] <= first[1] else 0)
        sites = set(locations[first])
        def keep():
            record = (first[0], start, end if end <= 1440 else end % 1440, *first[3:])
            merged.append(record)
            merged_locations.setdefault(record, set()).update(sites)
        for r in rows[1:]:
            finish = r[2] + (1440 if r[2] <= r[1] else 0)
            if r[1] <= end and max(end, finish) - start <= 1440:
                end = max(end, finish); sites.update(locations[r])
            else:
                keep(); first = r; start, end = r[1], finish; sites = set(locations[r])
        keep()
    records, locations = sorted(set(merged)), merged_locations
    tables = [sorted({r[i] for r in records}) for i in (0, 3, 4, 5, 6, 7)]
    assert all(len(t) <= n for t, n in zip(tables, (2048, 512, 256, 128, 128, 256))), [len(t) for t in tables]
    indexes = [{v: i for i, v in enumerate(t)} for t in tables]
    pool = bytearray()
    strings = {}
    def string(s):
        if s not in strings:
            strings[s] = len(pool)
            pool.extend(s.encode("ascii") + b"\0")
        return strings[s]
    chunks = []
    rows = bytearray()
    date_bits = (len(tables[5]) - 1).bit_length()
    date_ids = bytearray((len(records) * date_bits + 7) // 8)
    for i, (f, start, end, name, lang, country, rule, dates) in enumerate(records):
        word = (indexes[0][f] | start << 11 | end << 22 | indexes[1][name] << 33
                | indexes[2][lang] << 42 | indexes[3][country] << 50 | indexes[4][rule] << 57)
        rows.extend(struct.pack("<Q", word))
        for bit in range(date_bits):
            if indexes[5][dates] & (1 << bit): date_ids[(i * date_bits + bit) // 8] |= 1 << ((i * date_bits + bit) % 8)
    chunks.append(rows + date_ids)
    chunks.append(b"".join(f.to_bytes(3, "little") for f in tables[0]))
    for table in tables[1:5]:
        chunks.append(b"".join(struct.pack("<H", string(s)) for s in table))
    chunks.append(b"".join(struct.pack("<HH", *dates) for dates in tables[5]))
    chunks.append(pool)
    header = bytearray(64)
    header[:4] = b"HFBC"
    struct.pack_into("<HH", header, 4, 2, len(records))
    struct.pack_into("<6H", header, 8, *map(len, tables))
    at = 64
    for i, chunk in enumerate(chunks):
        struct.pack_into("<I", header, 20 + i * 4, at)
        at += len(chunk)
    header[52:56] = season.upper().encode("ascii").ljust(4, b"\0")
    year = 2000 + int(season[1:])
    # The schedule is seasonal. Refuse an apparent 'scheduled now' claim after this season.
    def last_sunday(y, month):
        d = dt.date(y, month + 1, 1) - dt.timedelta(days=1)
        return d - dt.timedelta(days=(d.weekday() + 1) % 7)
    begin, finish = ((last_sunday(year, 3), last_sunday(year, 10)) if season[0].lower() == "a"
                     else (last_sunday(year, 10), last_sunday(year + 1, 3)))
    struct.pack_into("<II", header, 56, *(int(dt.datetime.combine(d, dt.time(), dt.timezone.utc).timestamp()) for d in (begin, finish)))
    result = bytes(header) + b"".join(chunks)
    known = [next(iter(locations[r])) if len(locations[r]) == 1 else None for r in records]
    frequency = Counter(p for p in known if p is not None)
    ranked = sorted(frequency, key=lambda p: (-frequency[p], p))
    kept = len(ranked)
    while kept and len(result) + kept * 8 + (len(records) * kept.bit_length() + 7) // 8 + 16 + 32 > 0x18000:
        kept -= 1
    coordinates = sorted(ranked[:kept])
    if coordinates:
        # Optional trailer: old catalogue readers keep using the unchanged rows and strings.
        # Shared positions and bit-packed row IDs fit in the same 96 KiB SPI region.
        ids = {p: i + 1 for i, p in enumerate(coordinates)}
        bits = len(coordinates).bit_length()
        mapping = bytearray((len(records) * bits + 7) // 8)
        for row, p in enumerate(known):
            value = ids.get(p, 0)
            for bit in range(bits):
                if value & (1 << bit): mapping[(row * bits + bit) // 8] |= 1 << ((row * bits + bit) % 8)
        footer = struct.pack("<4sIHBBHH", b"HFGL", len(result), len(coordinates), 1, bits, len(mapping), 0)
        result = result[:55] + b"\1" + result[56:] # optional-location flag in the season's reserved byte
        result += b"".join(struct.pack("<ii", *p) for p in coordinates) + mapping + footer
    assert len(result) + 32 <= 0x18000, f"Catalogue exceeds 96 KiB slot: {len(result)}"
    return result, dict(rows=len(records), frequencies=len(tables[0]), stations=len(tables[1]), bytes=len(result),
                        located_rows=sum(frequency[p] for p in coordinates), transmitter_locations=len(coordinates))

def main():
    p = argparse.ArgumentParser(description=__doc__)
    g = p.add_mutually_exclusive_group(required=True)
    g.add_argument("--url")
    g.add_argument("--csv", type=Path)
    p.add_argument("--season", help="A26, B26, etc.; inferred from a sked-*.csv filename when omitted")
    p.add_argument("--sites-readme", type=Path, help="Refresh transmitter coordinates from EiBi README.TXT")
    a = p.parse_args()
    raw = urllib.request.urlopen(a.url, timeout=30).read() if a.url else a.csv.read_bytes()
    match = re.search(r"sked-([ab]\d{2})", a.url or a.csv.name, re.I)
    season = (a.season or (match[1] if match else "")).lower()
    if not re.fullmatch(r"[ab]\d{2}", season): p.error("Specify --season A26, B26, etc.")
    site_path = ROOT / "assets/hf-transmitter-sites.json"
    if a.sites_readme:
        reference = a.sites_readme.read_bytes()
        sites = parse_sites(reference)
        assert sites, "No EiBi transmitter locations found"
        site_path.write_text(json.dumps(sites, indent=2) + "\n", encoding="utf-8")
        (ROOT / "assets/hf-transmitter-sites-source.json").write_text(json.dumps(dict(
            source="EiBi transmitter-site reference by Eike Bierwirth", url="https://www.eibispace.de/dx/README.TXT",
            downloaded=dt.datetime.now(dt.timezone.utc).date().isoformat(), sha256=hashlib.sha256(reference).hexdigest(),
            sites=len(sites), coordinates="Geographic degrees x 1e7; unknown or ambiguous references omitted",
            permission="EiBi permits use and redistribution within third-party software."), indent=2) + "\n", encoding="utf-8")
    sites = json.loads(site_path.read_text(encoding="utf-8")) if site_path.exists() else {}
    body, counts = pack(raw, season, sites)
    (ROOT / "assets/hf-stations.bin").write_bytes(body)
    notice = dict(source="EiBi shortwave schedules by Eike Bierwirth", url=a.url or a.csv.name,
                  season=season.upper(), downloaded=dt.datetime.now(dt.timezone.utc).date().isoformat(),
                  source_sha256=hashlib.sha256(raw).hexdigest(), **counts,
                  terms="https://www.eibispace.de/dx/README.TXT",
                  permission="EiBi permits downloading, using, copying, distributing and use within third-party software.",
                  selection="1.6 to below 30 MHz; all service categories active in the selected season, including entries without a language; validity dates for persistence code 6. Schedules are not reception guarantees.",
                  locations="EiBi transmitter-site references; unknown or ambiguous sites have no distance.",
                  format=2, consolidation="Overlapping or adjacent windows of the same service, frequency, language, calendar and transmitter are combined; disjoint windows remain separate.")
    (ROOT / "assets/hf-stations-source.json").write_text(json.dumps(notice, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(counts))

if __name__ == "__main__":
    main()
