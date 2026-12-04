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

ROOT = Path(__file__).resolve().parents[1]

def ascii_text(s):
    return unicodedata.normalize("NFKD", s).encode("ascii", "ignore").decode().strip()

def pack(raw, season):
    records = []
    for r in list(csv.reader(io.StringIO(raw.decode("latin1")), delimiter=";"))[1:]:
        if len(r) < 11 or not 1600 <= float(r[0]) < 30000 or not r[5] or r[5].startswith("-"):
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
        records.append((freq, start, end, ascii_text(r[4]), ascii_text(r[5]),
                        ascii_text(r[3]), ascii_text(r[2]), dates))
    records = sorted(set(records))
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
    for f, start, end, name, lang, country, rule, dates in records:
        word = (indexes[0][f] | start << 11 | end << 22 | indexes[1][name] << 33
                | indexes[2][lang] << 42 | indexes[3][country] << 50 | indexes[4][rule] << 57)
        rows.extend(struct.pack("<QH", word, indexes[5][dates]))
    chunks.append(rows)
    chunks.append(b"".join(f.to_bytes(3, "little") for f in tables[0]))
    for table in tables[1:5]:
        chunks.append(b"".join(struct.pack("<H", string(s)) for s in table))
    chunks.append(b"".join(struct.pack("<HH", *dates) for dates in tables[5]))
    chunks.append(pool)
    header = bytearray(64)
    header[:4] = b"HFBC"
    struct.pack_into("<HH", header, 4, 1, len(records))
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
    assert len(result) + 32 <= 0x18000, f"Catalogue exceeds 96 KiB slot: {len(result)}"
    return result, dict(rows=len(records), frequencies=len(tables[0]), stations=len(tables[1]), bytes=len(result))

def main():
    p = argparse.ArgumentParser(description=__doc__)
    g = p.add_mutually_exclusive_group(required=True)
    g.add_argument("--url")
    g.add_argument("--csv", type=Path)
    p.add_argument("--season", help="A26, B26, etc.; inferred from a sked-*.csv filename when omitted")
    a = p.parse_args()
    raw = urllib.request.urlopen(a.url, timeout=30).read() if a.url else a.csv.read_bytes()
    match = re.search(r"sked-([ab]\d{2})", a.url or a.csv.name, re.I)
    season = (a.season or (match[1] if match else "")).lower()
    if not re.fullmatch(r"[ab]\d{2}", season): p.error("Specify --season A26, B26, etc.")
    body, counts = pack(raw, season)
    (ROOT / "assets/hf-stations.bin").write_bytes(body)
    notice = dict(source="EiBi shortwave schedules by Eike Bierwirth", url=a.url or a.csv.name,
                  season=season.upper(), downloaded=dt.datetime.now(dt.timezone.utc).date().isoformat(),
                  source_sha256=hashlib.sha256(raw).hexdigest(), **counts,
                  terms="https://www.eibispace.de/dx/README.TXT",
                  permission="EiBi permits downloading, using, copying, distributing and use within third-party software.",
                  selection="1.6 to below 30 MHz; spoken-language entries active in the selected season; validity dates for persistence code 6. Schedules are not reception guarantees.")
    (ROOT / "assets/hf-stations-source.json").write_text(json.dumps(notice, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(counts))

if __name__ == "__main__":
    main()
