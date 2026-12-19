"""Check the signed offline snapshot and open separate, non-overwriting Git workspaces."""
import argparse
import json
import subprocess
import tempfile
from pathlib import Path

from verify import validate

HERE = Path(__file__).resolve().parent


def snapshot():
    with tempfile.TemporaryDirectory() as tmp:
        packages = Path(tmp)
        payloads = json.loads((HERE / "offline.json").read_bytes())
        index = HERE / "index.example.json"
        entries = json.loads(index.read_bytes())["entries"]
        if len(payloads) != len(entries):
            raise ValueError("Incomplete offline catalog")
        for item, row in zip(payloads, entries):
            # Never derive output paths from unvalidated manifests.
            if not all(token.isascii() and token.replace(".", "").replace("-", "").isalnum()
                       for token in (row["id"], row["version"])):
                raise ValueError("Invalid package name")
            dest = packages / f"{row['id']}-{row['version']}.hudplugin"
            dest.write_text(json.dumps(item, ensure_ascii=False, separators=(",", ":")), encoding="utf8")
        validate(index, packages=packages)
        return [json.loads(item["payload"]) for item in payloads]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=HERE.parent / ".local-repos")
    parser.add_argument("--fetch", action="store_true", help="Fetch refs without switching branches")
    parser.add_argument("--check-only", action="store_true", help="Only verify the offline catalog")
    args = parser.parse_args()
    snapshot()
    if args.check_only:
        return
    args.out.mkdir(exist_ok=True, parents=True)
    for name in ("screen-hud-plugins", "screen-hud-registry"):
        url = f"https://github.com/alvinfunborn/{name}.git"
        path = args.out / name
        if not path.exists():
            subprocess.run(["git", "clone", "--", url, path], check=True)
        elif not (path / ".git").is_dir() or subprocess.check_output(
                ["git", "-C", path, "remote", "get-url", "origin"], text=True).strip() != url:
            raise ValueError(f"Refusing to overwrite unrelated directory {path}")
        elif args.fetch:
            subprocess.run(["git", "-C", path, "fetch", "origin"], check=True)
        subprocess.run(["git", "-C", path, "status", "--short", "--branch"], check=True)


if __name__ == "__main__":
    main()
