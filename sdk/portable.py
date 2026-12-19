"""Make a Windows desktop ZIP from an explicit allowlist."""
import json
import sys
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "src-tauri/target/release"


def main():
    sys.path.insert(0, str(ROOT / "distribution"))
    from audit import audit
    from prepare import snapshot

    audit()
    snapshot()
    version = json.loads((ROOT / "src-tauri/tauri.conf.json").read_bytes())["version"]
    prefix = f"ScreenHUD-{version}"
    output = BUILD / f"{prefix}-windows-x64.zip"
    files = {f"{prefix}/screen-hud.exe": BUILD / "screen-hud.exe",
             f"{prefix}/LICENSE": ROOT / "LICENSE",
             f"{prefix}/README.md": ROOT / "docs/windows.md"}
    for name in ("sdk/hud.py", "sdk/worker.py", "sdk/screenhud.py", "docs/sdk.md"):
        files[f"{prefix}/{name}"] = ROOT / name
    tmp = output.with_suffix(".partial")
    with ZipFile(tmp, "w", ZIP_DEFLATED) as z:
        for name, path in files.items():
            if path.is_symlink() or not path.is_file():
                raise ValueError("Expected a regular build file")
            z.write(path, name)
    with ZipFile(tmp) as z:
        if z.namelist() != list(files) or z.testzip() is not None:
            raise ValueError("Invalid desktop archive")
    tmp.replace(output)
    print(output)


if __name__ == "__main__":
    main()
