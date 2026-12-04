#!/usr/bin/env python3
"""Build the offline Dipole guide from a pinned reference and separately owned topic adaptations."""
import argparse
import base64
import hashlib
import json
import re
import tomllib
from pathlib import Path

from bs4 import BeautifulSoup, Doctype
import markdown

REPO = Path(__file__).resolve().parents[1]
ROOT = REPO / "docs/manual"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def build():
    version = tomllib.loads((REPO / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
    provenance = json.loads((ROOT / "upstream/provenance.json").read_text(encoding="utf-8"))
    original = (ROOT / "upstream/guide.html").read_bytes()
    if digest(original) != provenance["sha256"]:
        raise ValueError("Reference changed: review upstream topic fingerprints before importing it")
    soup = BeautifulSoup(original, "html.parser")
    patches = json.loads((ROOT / "patches.json").read_text(encoding="utf-8"))
    if len({p["id"] for p in patches}) != len(patches):
        raise ValueError("Duplicate Dipole topic")
    for patch in patches:
        heading = soup.find(id=patch["id"])
        if heading is None:
            raise ValueError("Missing upstream topic: " + patch["id"])
        section = heading.find_parent("section")
        if digest(str(section).encode()) != patch["upstream_sha256"]:
            raise ValueError("Review changed upstream topic before merging: " + patch["id"])
        own = ROOT / patch["file"]
        if not own.resolve().is_relative_to((ROOT / "dipole").resolve()):
            raise ValueError("Topic source must be under dipole/")
        text = own.read_text(encoding="utf-8")
        fragment = BeautifulSoup(markdown.markdown(text, extensions=["tables", "fenced_code"]), "html.parser")
        for img in fragment.select("img[src]"):
            img["src"] = str((own.parent / img["src"]).resolve())
        body = section.select_one(".task-body")
        if patch["mode"] == "replace":
            heading.extract()
            body.clear()
            body.append(heading)
            for extra in section.select(".task-figs"):
                extra.decompose()
            section["class"] = [c for c in section.get("class", []) if c != "fig"]
        elif patch["mode"] != "append":
            raise ValueError("Unknown topic operation")
        own_content = soup.new_tag("div", attrs={"class": "dipole-content", "data-own": "true"})
        for item in list(fragment.contents):
            own_content.append(item)
        body.append(own_content)
        heading["data-own"] = "true"
        heading.find("a").string = patch["title"]
        section["data-dipole"] = "true"
        badge = soup.new_tag("span", attrs={"class": "dipole-badge"})
        badge.string = "Dipole"
        heading.insert_after(badge)
    # The reference remains untouched. Product names and destinations change only in the generated guide.
    for node in list(soup.find_all(string=True)):
        if not isinstance(node, Doctype) and node.parent.name not in {"script", "style"} and not node.find_parent(attrs={"data-own": "true"}):
            value = str(node).replace("Ferrite Console", "Dipole Console").replace("Ferrite", "Dipole")
            value = value.replace("Dipole 0.9.8", f"Dipole {version}").replace("for a few seconds while", "while")
            value = value.replace("Squelch (Chip or Software)", "Squelch (Method, gates, Timing and Learning)")
            node.replace_with(value)
    for script in soup.find_all("script"):
        script.decompose()
    for link in soup.head.find_all("link"):
        link.decompose()  # no remote fonts or styles are needed for offline reading
    soup.title.string = f"Dipole {version} user guide"
    soup.find("meta", attrs={"name": "description"})["content"] = "Complete Dipole user guide, with a dedicated view of changes from Ferrite."
    soup.select_one(".side .wordmark").clear()
    wordmark = soup.select_one(".side .wordmark")
    logo = soup.new_tag("img", src="data:image/svg+xml;base64," + base64.b64encode((REPO / "assets/logo/dipole-lockup-dark.svg").read_bytes()).decode(), alt="Dipole")
    logo["style"] = "width:180px;max-width:100%;height:auto;background:#10151d;padding:8px;border-radius:8px"
    wordmark.append(logo)
    soup.select_one(".side .sub").string = f"User guide · Dipole {version}"
    for tag in soup.select(".print-links, .quick-links, .side > .theme"):
        tag.decompose()
    toc = soup.select_one(".side .toc")
    disclosure = soup.new_tag("details", attrs={"class": "guide-chapters", "open": ""})
    summary = soup.new_tag("summary"); summary.string = "Chapters"
    disclosure.append(summary); toc.wrap(disclosure)
    hero = soup.select_one(".hero")
    hero.select_one("h1").string = "Dipole user guide"
    hero.select_one("p").string = f"Dipole {version} · Complete guide for the Radtel RT-950 Pro. Sections marked Dipole cover its own behaviour."
    intro = BeautifulSoup('''<nav class="guide-controls" aria-label="Guide views"><button type="button" data-view="all" aria-pressed="true">Complete guide</button><button type="button" data-view="dipole" aria-pressed="false">Changes from Ferrite</button><button type="button" id="guide-theme">Light / dark</button><button type="button" id="guide-print">Print / save PDF</button></nav><label class="guide-search">Find a topic <input id="guide-search" type="search" placeholder="Watch, squelch, shortcuts…"></label><p id="guide-results" role="status"></p><p><a href="https://github.com/marianomd/dipole/releases/latest">Firmware and Console downloads</a> · <a href="#dipole-changes">Start here if you know Ferrite</a></p>''', "html.parser")
    for node in list(intro.contents):
        hero.append(node)
    catalogue = soup.new_tag("section", id="dipole-changes", attrs={"class": "guide-changes"})
    catalogue.append(BeautifulSoup("<h2>Coming from Ferrite?</h2><p>The complete guide includes ordinary radio operation. These links take you straight to Dipole's additions and changed controls; the same topics carry a Dipole badge in their chapters.</p>", "html.parser"))
    cards = soup.new_tag("div", attrs={"class": "guide-cards"})
    for patch in patches:
        if not patch.get("listed", True):
            continue
        card = soup.new_tag("a", href="#" + patch["id"])
        title = soup.new_tag("strong"); title.string = patch["title"]
        desc = soup.new_tag("span"); desc.string = patch["summary"]
        card.append(title); card.append(desc); cards.append(card)
    catalogue.append(cards); hero.insert_after(catalogue)
    for chapter in soup.select("article.chapter"):
        chapter["data-has-dipole"] = "true" if chapter.select("[data-dipole]") else "false"
    for table in soup.find_all("table"):
        if "table-wrap" not in table.parent.get("class", []):
            table.wrap(soup.new_tag("div", attrs={"class": "table-wrap"}))
    # The quick card must describe Home itself, rather than the inherited generic BACK behaviour.
    keys = soup.find(id="keys-on-home").find_parent("section")
    for row in keys.select("tr"):
        cells = row.find_all("td", recursive=False)
        if len(cells) == 3 and cells[0].get_text(" ", strip=True) == "BACK":
            cells[1].string = "Watch hits"
            cells[2].string = "Stop Watch on Home; Home from other screens"
    for a in soup.select("a[href]"):
        href = a["href"]
        if href.startswith("https://console.ferritefw.dev"):
            a["href"] = "https://github.com/marianomd/dipole-console/releases/latest"
        elif href.startswith("https://ferritefw.dev") or href.startswith("https://manual.ferritefw.dev"):
            a["href"] = "https://github.com/marianomd/dipole"
        elif "github.com/FerriteFW/ferrite/issues" in href:
            a["href"] = "https://github.com/marianomd/dipole/issues"
        elif href.startswith("img/"):
            a["href"] = "https://ferritefw.dev/manual/" + href
        # Affiliate tracking is not part of Dipole's guide.
        if "radtels.com" in a["href"]:
            a["href"] = a["href"].split("?")[0]
    image_aliases = {"img/02-acars.png": REPO / "sim/golden/072-b26-acars.png", "img/02-acars-message.png": REPO / "sim/golden/acars-message.png"}
    for img in soup.select("img[src]"):
        src = img["src"]
        if src.startswith("data:"):
            continue
        path = image_aliases.get(src, Path(src))
        if not path.is_file() or not path.resolve().is_relative_to(REPO):
            raise ValueError("Unresolved guide image: " + src)
        mime = {".png": "image/png", ".svg": "image/svg+xml", ".webp": "image/webp", ".jpg": "image/jpeg"}[path.suffix]
        img["src"] = "data:" + mime + ";base64," + base64.b64encode(path.read_bytes()).decode()
        img["loading"] = "lazy"
    footer = BeautifulSoup(f'''<footer class="guide-attribution"><h2 id="guide-attribution">Attribution and maintenance</h2><p>Dipole is independently maintained and is not supported by FerriteFW. This guide adapts the Ferrite 0.9.8 user guide from <a href="{provenance['repository']}/blob/{provenance['revision']}/{provenance['source']}">FerriteFW/ferrite-website</a>. Dipole topics and navigation are maintained separately from the pinned reference.</p><p>Required Notice: Copyright 2026 Alex Harvey (https://ferritefw.dev)</p><p>Original website text, code and images: <a href="https://polyformproject.org/licenses/noncommercial/1.0.0/">PolyForm Noncommercial 1.0.0</a>. Its notice and licence are retained in the source's upstream/LICENSE.md. Dipole adaptations use the same terms. Fonts and other third-party assets keep their own licences. The scope photograph shows the radio's actual LCD. Other UI examples use synthetic simulator data.</p><p>Guide edition: Dipole {version}. For changes to storage and firmware provenance, see <a href="https://github.com/marianomd/dipole/blob/main/VERSIONING.md">VERSIONING</a>.</p></footer>''', "html.parser")
    soup.main.append(footer)
    style = soup.new_tag("style"); style.string = (ROOT / "guide.css").read_text(encoding="utf-8"); soup.head.append(style)
    script = soup.new_tag("script"); script.string = (ROOT / "guide.js").read_text(encoding="utf-8"); soup.body.append(script)
    ids = [n["id"] for n in soup.select("[id]")]
    if len(ids) != len(set(ids)):
        raise ValueError("Duplicate guide anchors")
    missing = [a["href"] for a in soup.select('a[href^="#"]') if a["href"][1:] not in ids]
    if missing:
        raise ValueError("Broken internal guide links: " + repr(missing))
    if len(soup.select("article.chapter")) != 13:
        raise ValueError("The complete 13-chapter reference must be retained")
    return "<!doctype html>\n" + str(soup).removeprefix("<!DOCTYPE html>\n") + "\n"


def main():
    parser = argparse.ArgumentParser(__doc__)
    parser.add_argument("--check", action="store_true", help="fail if the committed guide needs regeneration")
    args = parser.parse_args()
    result = build()
    target = ROOT / "index.html"
    if args.check:
        if not target.is_file() or target.read_text(encoding="utf-8") != result:
            raise SystemExit("Guide needs regeneration: python tools/build_user_guide.py")
    else:
        target.write_text(result, encoding="utf-8")
    print("Dipole guide: 13 chapters, verified upstream topic fingerprints, internal links and offline images")


if __name__ == "__main__":
    main()
