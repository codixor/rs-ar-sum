"""Convert operator-supplied research data locally. No network or redistribution."""
import argparse
import csv
import json
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("kind", choices=["easc", "billsum"])
parser.add_argument("input", type=Path)
parser.add_argument("output", type=Path)
args = parser.parse_args()
if args.input.stat().st_size > 16 * 1024 * 1024:
    parser.error("expected a small evaluation split")
args.output.mkdir(parents=True, exist_ok=False)
with args.input.open(encoding="utf-8-sig", newline="") as source:
    if args.kind == "easc":
        pairs = ((r["article_text"], [r["summary_" + c] for c in "ABCDE"])
                 for r in csv.DictReader(source))
    else:
        rows = json.load(source)["rows"]
        pairs = ((r["row"]["text"], [r["row"]["summary"]]) for r in rows)
    for i, (text, refs) in enumerate(pairs):
        directory = args.output / str(i)
        directory.mkdir()
        (directory / "source.txt").write_bytes(text.encode())
        for j, ref in enumerate(refs):
            (directory / f"ref-{j}.txt").write_bytes(ref.encode())
