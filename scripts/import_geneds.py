#!/usr/bin/env python3
"""Refresh public GenEd mappings from published Stellic academic definitions.

The default imports published college and degree-specific Stellic definitions.
The optional SCS adapter refreshes the explicit official catalog course lists.
"""

import argparse
import datetime
import hashlib
import json
import pathlib
import re
from html.parser import HTMLParser
import subprocess

SOURCE = "https://coursecatalog.web.cmu.edu/schools-colleges/schoolofcomputerscience/general-education/"
OUTPUT = pathlib.Path("crates/courses-index/catalog/geneds.json")
CATEGORIES = {
    "writing": "First Year Writing",
    "laboratory": "Science and Engineering Laboratory",
    "1": "Cognition, Choice and Behavior",
    "1A": "Cognitive Studies (Artificial Intelligence majors)",
    "2": "Economic, Political and Social Institutions",
    "3": "Cultural Analysis",
}


class Lists(HTMLParser):
    def __init__(self):
        super().__init__()
        self.heading = ""
        self.in_heading = False
        self.table = None
        self.tables = []

    def handle_starttag(self, tag, attrs):
        if tag in ("h3", "h5"):
            self.heading = ""
            self.in_heading = True
        if tag == "table" and "sc_courselist" in dict(attrs).get("class", "").split():
            self.table = [self.heading, ""]

    def handle_data(self, data):
        if self.in_heading:
            self.heading += data
        if self.table is not None:
            self.table[1] += data + " "

    def handle_endtag(self, tag):
        if tag in ("h3", "h5"):
            self.in_heading = False
        if tag == "table" and self.table is not None:
            self.tables.append(self.table)
            self.table = None


def extract(html):
    page = Lists()
    page.feed(html)
    groups = {}
    for heading, text in page.tables:
        match = re.match(r"\s*Category (1A|1|2|3)\b", text)
        key = match[1] if match else None
        if "First Year Writing Requirement" in heading:
            key = "writing"
        if heading.strip() == "Laboratory Requirement":
            key = "laboratory"
        if key is None:
            continue
        if key in groups:
            raise ValueError("Duplicate category: " + key)
        codes = sorted(set(re.findall(r"\b\d{2}-\d{3}\b", text)))
        if not codes:
            raise ValueError("Empty category: " + key)
        groups[key] = codes
    if groups.keys() != CATEGORIES.keys():
        raise ValueError("Official category layout changed; review the parser")
    return [
        {"id": "scs:" + key, "college": "SCS", "category": name, "courses": groups[key]}
        for key, name in CATEGORIES.items()
    ]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", choices=["stellic", "scs"], default="stellic")
    parser.add_argument("--exported-root", type=pathlib.Path, default=pathlib.Path("exported"))
    parser.add_argument("--as-of", help="Eligibility term, e.g. S27 (required for Stellic)")
    parser.add_argument("--html", type=pathlib.Path, help="Previously downloaded official source")
    parser.add_argument("--output", type=pathlib.Path, default=OUTPUT)
    args = parser.parse_args()
    if args.source == "scs" and args.output == OUTPUT:
        parser.error("Use --output with a separate file for the narrower SCS-only source")
    if args.source == "stellic":
        if not args.as_of or not re.fullmatch(r"[SFM][0-9]{2}", args.as_of):
            parser.error("--as-of requires a term such as S27")
        from stellic_geneds import build
        data = build(args.exported_root, args.as_of)
        args.output.write_text(json.dumps(data, indent=2) + "\n")
        print(f"Imported {len(data['categories'])} categories across {data['programs']} curricula")
        return
    if args.html:
        raw = args.html.read_bytes()
    else:
        raw = subprocess.check_output([
            "curl", "--fail", "--silent", "--show-error", "--location",
            "--max-time", "45", SOURCE,
        ])
    data = {
        "source_url": SOURCE,
        "retrieved_at": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "source_sha256": hashlib.sha256(raw).hexdigest(),
        "coverage": "Explicit SCS writing, laboratory, and humanities breadth course lists only",
        "categories": extract(raw.decode("utf-8")),
    }
    args.output.write_text(json.dumps(data, indent=2) + "\n")
    print(f"Imported {len(data['categories'])} SCS categories into {args.output}")


if __name__ == "__main__":
    main()
