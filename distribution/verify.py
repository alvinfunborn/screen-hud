"""Validate a Screen HUD registry without running any plugin code."""
import argparse
import hashlib
import json
import re
import subprocess
import tempfile
from pathlib import Path
from urllib.request import urlopen

LIMIT = 1048576


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def read_index(path):
    require(path.stat().st_size <= LIMIT, "Index exceeds 1 MiB")
    doc = json.loads(path.read_text(encoding="utf-8-sig"))
    require(set(doc) == {"format", "entries", "sequence", "revoked"} and doc["format"] == 1, "Unsupported index")
    require(type(doc["sequence"]) is int and doc["sequence"]>0, "Invalid sequence")
    require(isinstance(doc["revoked"],list) and all(re.fullmatch("[0-9a-f]{64}",h) for h in doc["revoked"]), "Bad revocation list")
    rows = doc["entries"]
    require(isinstance(rows, list) and len(rows) <= 1000, "Too many entries")
    by_id = {}
    for row in rows:
        require(set(row) == {"id", "title", "repository", "api", "version", "runtime", "sha256", "publisher"},
                "Unexpected registry fields")
        key = row["id"]
        require(len(key) <= 96 and re.fullmatch(r"[a-z][a-z0-9-]*(\.[a-z][a-z0-9-]*)+", key),
                "Invalid plugin ID")
        require(key not in by_id, "Duplicate " + key)
        require(re.fullmatch(r"[\w-][\w.-]{0,99}/[\w-][\w.-]{0,99}", row["repository"], re.ASCII),
                "Invalid repository")
        require(row["title"].strip() and len(row["title"]) <= 60, "Invalid title")
        require(type(row["api"]) is int and row["api"] == 1 and
                row["runtime"] in ("python", "python-html", "html"), "Unsupported API or runtime")
        require(re.fullmatch(r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}", row["version"]) and
                all(int(part) < 2**64 for part in row["version"].split(".")), "Invalid version")
        require(re.fullmatch("[0-9a-f]{64}", row["sha256"]), "Invalid SHA-256")
        require(re.fullmatch("[0-9a-f]{64}",row["publisher"]) and row["sha256"] not in doc["revoked"], "Invalid publisher or revoked release")
        by_id[key] = row
    return by_id


def verify_package(row, raw):
    require(len(raw) <= LIMIT, "Package exceeds 1 MiB")
    package = json.loads(raw)
    require(set(package) == {"format", "payload", "sha256", "proof"} and package["format"] == 1, "Bad envelope")
    digest = hashlib.sha256(package["payload"].encode()).hexdigest()
    require(row["sha256"] == digest == package["sha256"], "Checksum mismatch")
    with tempfile.TemporaryDirectory() as tmp:
        file = Path(tmp)/"release.hudplugin"
        file.write_bytes(raw)
        subprocess.run(["node",Path(__file__).with_name("check.cjs"),"package",file,row["publisher"]],check=True)
    body = json.loads(package["payload"])
    manifest = body["manifest"]
    runtime = manifest.get("runtime", "python")
    require(runtime == row["runtime"] and manifest.get("title", manifest["id"]) == row["title"]
            and all(row[k] == manifest[k] for k in ("id", "api", "version")), "Metadata mismatch")
    roles = {"html": {"html"}, "python": {"python"}, "python-html": {"html", "python"}}[runtime]
    require(set(body) == roles | {"manifest"} and all(body[k].strip() for k in roles), "Invalid roles")


def validate(index, previous=None, packages=None, download=False):
    pin = Path(__file__).with_name("publisher.pub").read_text().strip()
    subprocess.run(["node",Path(__file__).with_name("check.cjs"),"index",index,pin],check=True)
    old = read_index(previous) if previous else {}
    if previous:
        before = json.loads(previous.read_bytes())
        after = json.loads(index.read_bytes())
        require(after["sequence"] > before["sequence"] and set(before["revoked"])<=set(after["revoked"]), "Invalid sequence or removed revocation")
    current = read_index(index)
    for key, row in current.items():
        if key in old and row != old[key]:
            prior = old[key]
            require(row["publisher"] == prior["publisher"] and row["repository"] == prior["repository"] and row["runtime"] == prior["runtime"],
                    "Review source or runtime change for " + key)
            require(tuple(map(int, row["version"].split("."))) > tuple(map(int, prior["version"].split("."))),
                    "Update requires a newer version for " + key)
        v = row["version"]
        filename = f"{key}-{v}.hudplugin"
        if packages:
            verify_package(row, (packages / filename).read_bytes())
        elif download and row != old.get(key):
            url = f"https://github.com/{row['repository']}/releases/download/v{v}/{filename}"
            with urlopen(url, timeout=25) as response:
                verify_package(row, response.read(LIMIT + 1))
    print(f"Validated {len(current)} index entries")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("index", type=Path, nargs="?", default=Path("index.json"))
    parser.add_argument("--previous", type=Path)
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--packages", type=Path)
    source.add_argument("--download", action="store_true")
    validate(**vars(parser.parse_args()))
