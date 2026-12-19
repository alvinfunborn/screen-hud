"""Offline CLI regression tests, including a blocked plugin and its child process."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]


def cli(*args, ok=True):
    result = subprocess.run([sys.executable, "sdk/hud.py", *args], cwd=ROOT,
                            capture_output=True, text=True, timeout=10)
    assert (result.returncode == 0) == ok, result.stderr
    return result.stdout if ok else result.stderr


def test():
    assert json.loads(cli("replay", "plugins/Clock", "--frames", "1", "--set", "format=12h"))[
        "items"][0]["text"].endswith(("AM", "PM"))
    assert "Invalid --set" in cli("replay", "plugins/Clock", "--set", "format=13h", ok=False)
    for name in ("Clock", "ColorAlert", "InspectPoint", "RegionProbe", "HelloWorld"):
        plugin = ROOT / "plugins" / name
        cli("check", plugin)
        replies = [json.loads(line) for line in cli("replay", plugin).splitlines()]
        assert len(replies) == 3
        if name == "ColorAlert":
            assert replies[0]["events"] and replies[1:] == [None, None]
        if name == "InspectPoint":
            assert replies[0]["items"][0]["text"] == "#507D01"
    with tempfile.TemporaryDirectory() as tmp:
        page = Path(tmp) / "Page"
        cli("new", page, "--runtime", "html", "--id", "studio.test.page")
        (page / "private.txt").write_text("NOT_FOR_DISTRIBUTION")
        cli("pack", page, "--out", tmp)
        raw = (Path(tmp) / "studio.test.page-1.0.0.hudplugin").read_text(encoding="utf8")
        assert set(json.loads(json.loads(raw)["payload"])) == {"manifest", "html"}
        assert "NOT_FOR_DISTRIBUTION" not in raw
        cli("release", page, "--repository", "studio/plugins", "--out", tmp)
        entry = json.loads((Path(tmp)/"studio.test.page-1.0.0.entry.json").read_text(encoding="utf8"))
        assert entry["sha256"] == json.loads(raw)["sha256"] and entry["repository"] == "studio/plugins"
        cli("release", page, "--repository", "invalid", "--out", tmp, ok=False)
        report = subprocess.run([sys.executable, "sdk/hud.py", "replay", "plugins/Clock", "--profile"],
                                cwd=ROOT, capture_output=True, text=True, check=True, timeout=10)
        assert len(report.stdout.splitlines()) == 3
        assert json.loads(report.stderr.splitlines()[-1])["worker_roundtrip_ms"]["p95"] > 0
        cli("env", page, ok=False)
        cli("replay", page, ok=False)
        hybrid = Path(tmp) / "Hybrid"
        cli("new", hybrid, "--runtime", "python-html", "--id", "studio.test.hybrid")
        assert json.loads(cli("replay", hybrid, "--set", "caption=Test", "--frames", "1"))["data"]["label"] == "Test 1"
        manifest = hybrid / "plugin.json"
        spec = json.loads(manifest.read_text())
        spec["settings"].update({
            "size": dict(title="Size", type="number", minimum=0, maximum=1, step=0.25, default=0.5, format="slider"),
            "visible": dict(title="Visible", type="boolean", default=False),
            "mode": {"title": "Mode", "type": "string", "enum": ["a", "b"], "default": "a"},
        })
        manifest.write_text(json.dumps(spec))
        cli("replay", hybrid, "--set", "size=0.75", "--set", "visible=true", "--set", "mode=b")
        for pair in ("visible=1", "mode=c", "size=0.2", "color=red"):
            assert "Invalid --set" in cli("replay", hybrid, "--set", pair, ok=False)
        spec["settings"]["size"]["default"] = 3
        manifest.write_text(json.dumps(spec))
        assert "size" in cli("check", hybrid, ok=False)
        plugin = Path(tmp) / "Demo"
        cli("new", plugin)
        assert json.loads(cli("replay", plugin, "--frames", "1"))["items"][0]["text"] == "Tick 1"
        cli("new", plugin, ok=False)
        missing = cli("release", plugin, "--repository", "studio/plugins", "--out", tmp, ok=False)
        assert '"id" in plugin.json' in missing and "Registry title" not in missing
        manifest = plugin / "plugin.json"
        spec = json.loads(manifest.read_text())
        for field, bad in (("interval", 0), ("trigger", "timre"), ("api", True)):
            manifest.write_text(json.dumps({**spec, field: bad}), encoding="utf-8-sig")
            detail = cli("check", plugin, ok=False)
            assert "plugin.json" in detail and field in detail and "Traceback" not in detail
        manifest.write_text(json.dumps(spec), encoding="utf-8-sig")
        source = plugin / "screen_hud.py"
        source.write_text("def process(): pass", encoding="utf-8")
        assert "screen_hud.py:1" in cli("check", plugin, ok=False)
        source.write_text("def process(frame):\n    raise ValueError('example')", encoding="utf-8")
        assert "ValueError at screen_hud.py:2" in cli("replay", plugin, ok=False)
        if sys.platform == "win32":
            marker = plugin / "orphan"
            code = f"import time, pathlib; time.sleep(2); pathlib.Path({str(marker)!r}).touch()"
            (plugin / "screen_hud.py").write_text(
                f"import sys, subprocess, time\n"
                f"def setup(settings):\n"
                f"    subprocess.Popen([sys.executable, '-c', {code!r}])\n"
                f"    time.sleep(25)\n"
                f"def process(frame): return None\n", encoding="utf-8")
            cli("check", plugin)
            assert "timed out" in cli("replay", plugin, "--timeout", "1", ok=False)
            time.sleep(2)
            assert not marker.exists()
    print("SDK smoke passed")


if __name__ == "__main__":
    test()
