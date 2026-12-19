"""Refuse known personal or generated files in the proposed Git tree."""
import subprocess
from pathlib import Path, PurePosixPath

ROOT = Path(__file__).resolve().parents[1]


def audit(ref=None):
    args = ["ls-tree", "-rz", "--name-only", ref] if ref else ["ls-files", "-z"]
    files = subprocess.check_output(["git", *args], cwd=ROOT).decode().split("\0")
    failures = 0
    for name in files:
        path = PurePosixPath(name.lower())
        if ("known_faces" in path.parts and path.name != "readme.md"
                or path.suffix in {".pkl", ".pickle", ".pem", ".key", ".pfx", ".p12"}
                or path.name in {".env", "scenes.json", "registry-policy.json"}
                or path.name.startswith(".env.") and path.name != ".env.example"
                or {".venv", ".local-repos", "__pycache__"} & set(path.parts)):
            failures += 1
    if failures:
        raise SystemExit(f"Review required: {failures} potentially private files. Paths omitted.")
    print("Git file-name audit passed")


if __name__ == "__main__":
    import sys
    audit(*sys.argv[1:])
