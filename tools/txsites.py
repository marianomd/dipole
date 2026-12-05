"""EiBi transmitter-site references. Ambiguous or unknown locations remain unknown."""
import re

COORD = re.compile(r"\b(\d{1,2})([NS])(\d{2}(?:\.\d+)?)(?:'(\d{1,2}(?:\.\d+)?)\")?\s*-\s*(\d{1,3})([EW])(\d{2}(?:\.\d+)?)(?:'(\d{1,2}(?:\.\d+)?)\")?")

def parse_sites(raw):
    sites = {}
    country = current = None
    text = raw.decode("latin1")
    text = re.split(r"IV\)\s+Transmitter site codes\.", text)[-1]
    for line in text.splitlines():
        header = re.match(r"^   ([A-Z0-9]{1,3}):\s*(.*)", line)
        if header: country, body = header.groups()
        elif country and line.startswith("        "): body = line.strip()
        else: continue
        site = re.match(r"^([A-Za-z0-9]{1,4})-(.*)", body)
        if header or site: current = country + "/" + (site[1] if site else "")
        found = COORD.findall(body)
        if not found: continue
        def angle(deg, hemisphere, minute, second):
            if float(minute) >= 60 or float(second or 0) >= 60: return None
            value = round((int(deg) + float(minute) / 60 + float(second or 0) / 3600)
                          * (-1 if hemisphere in "SW" else 1) * 10_000_000)
            return value if abs(value) <= (900_000_000 if hemisphere in "NS" else 1_800_000_000) else None
        pairs = set()
        for p in found:
            lat, lon = angle(*p[:4]), angle(*p[4:])
            pairs.add((lat, lon) if lat is not None and lon is not None else None)
        pair = next(iter(pairs)) if len(pairs) == 1 else None
        if current in sites and sites[current] != pair: pair = None
        sites[current] = pair
    return dict(sorted((k, list(v)) for k, v in sites.items() if v is not None))

def position(sites, country, code):
    code = code.strip()
    if code.startswith("/"):
        fields = code[1:].split("-", 1)
        key = fields[0] + "/" + (fields[1] if len(fields) > 1 else "")
    else: key = country + "/" + code
    value = sites.get(key)
    return tuple(value) if value is not None else None
