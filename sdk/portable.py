"""Package a local Windows build without copying private plugin state or user configuration."""
import json
import sys
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "src-tauri/target/release"
FILES = [
    "README.md", "README_zh.md", "docs/sdk.md", "docs/control-panel.png",
    "docs/customize.png", "docs/library.png", "docs/validation.md", "docs/host-design.md", "docs/host-review.md", "docs/plugin-scenarios.md",
    "sdk/container_worker.py", "sdk/hud.py", "sdk/worker.py", "sdk/screenhud.py", "mcp-server/server.py",
    ".agents/skills/screen-hud/SKILL.md", ".agents/skills/screen-hud/agents/openai.yaml",
]
CATALOG = {"org.screenhud.crosshair": "Crosshair", "org.screenhud.focusring": "FocusRing",
           "org.screenhud.alignment": "Alignment"}
for name in ("Clock", "ColorAlert", "InspectPoint", "RegionProbe"):
    FILES.extend(f"plugins/{name}/{filename}" for filename in ("plugin.json", "screen_hud.py"))
for name in ("FaceMask", "HelloWorld", "FaceRecognition"):
    FILES.extend(f"plugins/{name}/{filename}" for filename in (
        "screen_hud.html", "screen_hud.py", "README.md", "README_zh.md"))


def main():
    sys.path.insert(0, str(ROOT / "distribution"))
    from prepare import snapshot
    pages = snapshot()
    output = BUILD / "ScreenHUD-windows.zip"
    tmp = output.with_suffix(".partial")
    with ZipFile(tmp, "w", compression=ZIP_DEFLATED) as archive:
        archive.write(BUILD / "screen-hud.exe", "ScreenHUD/screen-hud.exe")
        for page in pages:
            manifest = page["manifest"]
            prefix = "ScreenHUD/catalog/" + CATALOG[manifest["id"]] + "/"
            archive.writestr(prefix + "plugin.json", json.dumps(manifest, ensure_ascii=False, indent=2))
            archive.writestr(prefix + "screen_hud.html", page["html"])
        for filename in FILES:
            archive.write(ROOT / filename, "ScreenHUD/" + filename)
        archive.writestr("ScreenHUD/config.toml",
                         '[monitoring]\ninterval = 16\ncapture_scale = 1.0\n\n[system]\nlog_level = "info"\n')
    with ZipFile(tmp) as archive:
        if archive.testzip() or len(archive.namelist()) != len(FILES) + 2 + 2 * len(pages):
            raise RuntimeError("Invalid archive")
    tmp.replace(output)
    print(output)


if __name__ == "__main__":
    main()
