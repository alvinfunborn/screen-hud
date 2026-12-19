"""Regression checks for the public index CI and offline validator."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "distribution"))
from verify import validate

base = ROOT / "distribution/index.example.json"
validate(base, previous=base)
with TemporaryDirectory() as directory:
    candidate = Path(directory) / "index.json"
    for field, invalid in (("format", True), ("sequence", 1.0), ("sequence", 2**64),
                           ("api", True), ("api", 1.0), ("title", "Changed")):
        doc = json.loads(base.read_bytes())
        target = doc if field in doc else doc["entries"][0]
        target[field] = invalid
        candidate.write_text(json.dumps(doc), encoding="utf-8")
        try:
            validate(candidate, previous=base)
        except ValueError:
            continue
        raise AssertionError(f"Invalid {field} accepted")
print("Registry regression checks passed")
