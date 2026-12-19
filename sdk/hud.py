"""Create, statically check and replay Screen HUD plugins."""
import argparse
import ast
import asyncio
import itertools
import math
import os
import json
import hashlib
import re
from pathlib import Path
import subprocess
import sys
import time

TEMPLATE = '''from screenhud import result, text


def process(frame):
    return result(text(f"Tick {frame.sequence}"))
'''


HTML = """<!doctype html>
<meta charset="utf-8">
<style>
  #label {position:fixed;left:var(--hud-x);top:var(--hud-y);transform:translate(-50%,-50%);
          font:600 20px system-ui;color:#69e5bc;text-shadow:0 1px 4px black}
</style>
<div id="label"></div>
<script>
ScreenHUD.onUpdate(({settings,data}) => {
  const label=document.getElementById("label");
  label.style.color=settings.color;
  label.textContent=data?.label ?? settings.caption;
});
</script>
"""
BRIDGE = """from screenhud import page


def setup(settings):
    global caption
    caption = settings["caption"]


def process(frame):
    return page({"label": f"{caption} {frame.sequence}"})
"""


def create(path, runtime, plugin_id):
    path.mkdir(parents=True, exist_ok=False)
    spec = dict(api=1, version="1.0.0", description=path.name, input="none",
                trigger="timer", interval=1000, output="layer", network=[],
                files=[], dependencies=[], options={})
    if plugin_id:
        spec.update(id=plugin_id, title=path.name)
    if runtime != "python":
        spec.update(runtime=runtime, settings={
            "color": dict(title="Color", type="string", format="color", default="#69e5bc"),
            "caption": dict(title="Caption", type="string", maxLength=48, default="Hello HUD"),
        })
        (path / "screen_hud.html").write_text(HTML, encoding="utf-8")
        if runtime == "html":
            spec.update(trigger="page", interval=0)
    (path / "plugin.json").write_text(json.dumps(spec, indent=2) + "\n", encoding="utf-8")
    if runtime != "html":
        (path / "screen_hud.py").write_text(BRIDGE if runtime == "python-html" else TEMPLATE, encoding="utf-8")


def check(path):
    source = path / "screen_hud.py"
    manifest = path / "plugin.json"
    spec = None
    if manifest.exists():
        try:
            spec = read_manifest(manifest)
        except ValueError as exc:
            raise ValueError(f"{manifest}: {exc}") from None
        if spec.get("runtime") in ("html", "python-html"):
            if not (path / "screen_hud.html").read_text(encoding="utf-8-sig").strip():
                raise ValueError("Empty screen_hud.html")
            if spec["runtime"] == "html":
                return spec
    tree = ast.parse(source.read_text(encoding="utf-8-sig"), filename=str(source))
    functions = {node.name: node for node in tree.body
                 if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef))}
    legacy = spec is None
    required = "plugin_process" if legacy else "process"
    if required not in functions:
        raise ValueError(f"{source}: missing def {required}(frame)")
    hooks = {required: 1} if legacy else {"process": 1, "setup": 1, "cleanup": 0}
    for key, argc in hooks.items():
        if key not in functions:
            continue
        node = functions[key]
        args = node.args
        total = len(args.posonlyargs) + len(args.args)
        if (not isinstance(node, ast.FunctionDef) or total - len(args.defaults) > argc
                or (args.vararg is None and total < argc) or None in args.kw_defaults):
            raise ValueError(f"{source}:{node.lineno}: {key} must be synchronous "
                             f"and accept {argc} positional argument(s)")
    if legacy:
        if not (path / "screen_hud.html").is_file():
            raise ValueError("Missing legacy HTML")
        return dict(api=0, interval=16, input="screen", options={})
    return spec


def read_manifest(manifest):
    spec = json.loads(manifest.read_text(encoding="utf-8-sig"))
    if not isinstance(spec, dict):
        raise ValueError("Expected an object")
    required = {"api", "version", "description", "input", "output", "trigger", "interval",
                "network", "files", "dependencies"}
    missing = required - set(spec)
    unknown = set(spec) - required - {"options", "runtime", "id", "title", "settings", "resources"}
    if missing:
        raise ValueError("Missing: " + ", ".join(sorted(missing)))
    if unknown:
        raise ValueError("Unknown fields: " + ", ".join(sorted(unknown)))
    if type(spec["api"]) is not int or spec["api"] not in (1, 2):
        raise ValueError("Expected api 1 or 2")
    resources = spec.get("resources", {})
    if not isinstance(resources, dict) or len(resources) > 4 or (resources and spec["api"] == 1):
        raise ValueError("Expected up to four API 2 resources")
    if spec["api"] == 2 and (spec.get("runtime") == "html" or spec["files"] not in ([], ["reference-images"])):
        raise ValueError("Invalid API 2 resources")
    for key, item in resources.items():
        if (not re.fullmatch("[a-z][a-z0-9_]{0,31}", key) or not isinstance(item, dict)
                or set(item) != {"path", "sha256", "source", "bytes"}
                or item["source"] not in ("github","github-lfs")
                or type(item["bytes"]) is not int or not 1 <= item["bytes"] <= 24 * 1024 * 1024
                or not isinstance(item["path"], str) or not isinstance(item["sha256"], str)
                or len(item["path"]) > 300
                or not re.fullmatch(r"[A-Za-z0-9_-]{1,80}/[A-Za-z0-9_-]{1,80}/[a-f0-9]{40}/(?:[A-Za-z0-9_-]+/)*[A-Za-z0-9_.-]+\.[A-Za-z0-9]{1,12}", item["path"])
                or not re.fullmatch("[0-9a-f]{64}", item["sha256"])):
            raise ValueError("Invalid pinned resource")
    runtime = spec.get("runtime", "python")
    if runtime not in ("python", "html", "python-html"):
        raise ValueError("Unknown runtime")
    if "id" in spec:
        check_id(spec["id"])
    if "title" in spec and (not isinstance(spec["title"], str) or not spec["title"].strip()
                            or len(spec["title"]) > 60):
        raise ValueError("Invalid title")
    if runtime == "html" and (spec["input"] != "none" or spec["interval"] != 0
                              or spec["files"] or spec["network"] or spec["dependencies"]):
        raise ValueError("HTML pages use input none, interval 0 and empty access lists")
    if runtime != "python" and spec["output"] != "layer":
        raise ValueError("Pages require layer output")
    triggers = ["page"] if runtime == "html" else ["live", "timer", "manual"]
    for key, allowed in (("trigger", triggers),
                         ("input", ["screen", "geometry", "none", "region"]),
                         ("output", ["layer", "events", "none"])):
        if spec[key] not in allowed:
            raise ValueError(f"{key} must be one of {', '.join(allowed)}")
    if type(spec["interval"]) is not int or not 0 <= spec["interval"] <= 86400000:
        raise ValueError("Invalid interval")
    if spec["trigger"] == "timer" and spec["interval"] < 8:
        raise ValueError("timer interval must be at least 8 ms")
    for key in ("network", "files", "dependencies"):
        if not isinstance(spec[key], list) or any(not isinstance(v, str) for v in spec[key]):
            raise ValueError("Expected string list for " + key)
    for key in ("version", "description"):
        if not isinstance(spec[key], str):
            raise ValueError("Expected text for " + key)
    spec.setdefault("options", {})
    if not isinstance(spec["options"], dict):
        raise ValueError("Options must be an object")
    for values in spec["options"].values():
        if not isinstance(values, list) or not values or any(not isinstance(v, str) for v in values):
            raise ValueError("Options must be nonempty lists of strings")
    fields = spec.get("settings", {})
    if not isinstance(fields, dict) or len(fields) + len(spec["options"]) > 64:
        raise ValueError("Expected at most 64 settings")
    for key, field in fields.items():
        if (key in spec["options"] or not re.fullmatch(r"[a-zA-Z0-9_-]{1,64}", key)
                or not valid_field(field)):
            raise ValueError(f"Invalid setting or default for {key}")
    return spec


def accepts(field, value):
    kind = field["type"]
    if kind == "boolean":
        return type(value) is bool
    if kind == "string":
        return (isinstance(value, str) and len(value) <= field.get("maxLength", 256)
                and ("enum" not in field or value in field["enum"])
                and (field.get("format") != "color" or bool(re.fullmatch("#[0-9a-fA-F]{6}", value))))
    if (type(value) not in (int, float) or kind == "integer" and type(value) is not int
            or not field.get("minimum", -1e9) <= value <= field.get("maximum", 1e9)):
        return False
    if "step" in field:
        n = (value - field.get("minimum", 0)) / field["step"]
        return math.isfinite(n) and abs(n - round(n)) < 1e-6
    return True


def valid_field(f):
    allowed = {"title", "type", "default", "group", "description", "order", "format",
               "minimum", "maximum", "step", "enum", "maxLength"}
    if not isinstance(f, dict) or set(f) - allowed or "default" not in f:
        return False
    kind = f.get("type")
    numeric = kind in ("number", "integer")
    if not numeric and kind not in ("boolean", "string"):
        return False
    if any(not isinstance(f.get(k, ""), str) for k in ("title", "description", "group")):
        return False
    if not f.get("title", "").strip() or len(f["title"]) > 80:
        return False
    if "order" in f and (type(f["order"]) is not int or not 0 <= f["order"] <= 65535):
        return False
    if "maxLength" in f and (kind != "string" or type(f["maxLength"]) is not int
                            or not 1 <= f["maxLength"] <= 2048):
        return False
    if "enum" in f and (kind != "string" or "format" in f or not isinstance(f["enum"], list)
                        or not 1 <= len(f["enum"]) <= 128 or not all(accepts(f, v) for v in f["enum"])):
        return False
    bounds = {"minimum", "maximum", "step"}
    if "format" in f and not (kind == "string" and f["format"] == "color"
                              or numeric and f["format"] == "slider" and bounds <= set(f)):
        return False
    for key in bounds.intersection(f):
        n = f[key]
        if (not numeric or type(n) not in (int, float) or not abs(n) <= 1e9
                or kind == "integer" and n % 1):
            return False
    return (f.get("step", 1) > 0 and f.get("minimum", -1e9) < f.get("maximum", 1e9)
            and accepts(f, f["default"]))


def check_id(value):
    if (not isinstance(value, str) or len(value) > 96
            or not re.fullmatch(r"[a-z][a-z0-9-]*(?:\.[a-z][a-z0-9-]*)+", value)):
        raise ValueError("Use a reverse domain id, e.g. studio.example.timer")


def pack(path, spec, output):
    if not spec["api"] or "id" not in spec:
        raise ValueError("Packaging requires an SDK manifest and a stable id in plugin.json")
    if not re.fullmatch(r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}", spec["version"]):
        raise ValueError("Use a release version such as 1.0.0")
    deps = spec["dependencies"]
    pin = r"[a-zA-Z0-9][a-zA-Z0-9_.-]*==[0-9][a-zA-Z0-9.+_!-]* --hash=sha256:[0-9a-f]{64}"
    if len(deps) > 128 or any(len(d) >= 320 or not re.fullmatch(pin, d) for d in deps):
        raise ValueError("Packages require pinned wheel versions and SHA-256 hashes")
    runtime = spec.get("runtime", "python")
    body = {"manifest": spec}
    for key, file, needed in (("html", "screen_hud.html", runtime != "python"),
                              ("python", "screen_hud.py", runtime != "html")):
        if needed:
            if (path / file).is_symlink():
                raise ValueError("Do not package symlinks")
            body[key] = (path / file).read_text(encoding="utf-8-sig")
            if not body[key].strip():
                raise ValueError("Empty " + file)
    payload = json.dumps(body, sort_keys=True, ensure_ascii=False, separators=(",", ":"))
    digest = hashlib.sha256(payload.encode()).hexdigest()
    data = json.dumps(dict(format=1, payload=payload, sha256=digest), ensure_ascii=False).encode()
    if len(data) > 1048576:
        raise ValueError("Package exceeds 1 MiB")
    output.mkdir(parents=True, exist_ok=True)
    dest = output / f"{spec['id']}-{spec['version']}.hudplugin"
    if dest.exists() and dest.read_bytes() != data:
        raise ValueError("Package already exists. Bump version or use a different output folder.")
    if not dest.exists():
        with dest.open("xb") as f:
            f.write(data)
    print(f"{dest} · SHA-256 {digest}")
    return dest, digest


def release_kit(path, spec, output, repository):
    """Prepare a package and registry entry without contacting GitHub."""
    part = r"[a-zA-Z0-9_-][a-zA-Z0-9_.-]{0,99}"
    if not repository or not re.fullmatch(part + "/" + part, repository):
        raise ValueError("Pass --repository owner/name")
    if not spec.get("api") or not spec.get("id"):
        raise ValueError('Release requires an SDK manifest and a stable "id" in plugin.json, e.g. studio.example.timer')
    title = spec.get("title", spec["id"])
    if not title.strip() or len(title) > 60:
        raise ValueError("Registry title must be 1–60 characters")
    asset, digest = pack(path, spec, output)
    entry = dict(id=spec["id"], title=title, version=spec["version"], api=spec["api"],
                 runtime=spec.get("runtime", "python"), repository=repository, sha256=digest)
    dest = asset.with_suffix(".entry.json")
    data = (json.dumps(entry, ensure_ascii=False, indent=2) + "\n").encode()
    if dest.exists() and dest.read_bytes() != data:
        raise ValueError("Entry already exists with different metadata. Choose a different output folder.")
    if not dest.exists():
        with dest.open("xb") as f:
            f.write(data)
    print(f"Upload {asset.name} to https://github.com/{repository}/releases/tag/v{spec['version']}")
    print(f"Registry entry: {dest}")


def environment(path):
    if path.is_file():
        if path.stat().st_size > 1048576:
            raise ValueError("Package exceeds 1 MiB")
        pkg = json.loads(path.read_text(encoding="utf-8-sig"))
        digest = hashlib.sha256(pkg["payload"].encode()).hexdigest()
        if pkg.get("format") != 1 or pkg.get("sha256") != digest:
            raise ValueError("Package checksum mismatch")
        spec = json.loads(pkg["payload"])["manifest"]
        home = Path(os.environ.get("SCREENHUD_HOME") or Path(os.environ["LOCALAPPDATA"]) / "ScreenHUD")
        target = home / "packages" / "envs" / digest
    else:
        spec = check(path)
        target = path / ".venv"
    if spec.get("runtime") == "html" or not spec["api"]:
        raise ValueError("This command is for Python SDK plugins only")
    if path.is_file():
        raise ValueError("For packaged plugins, use Screen HUD > Settings > Managed Python > Prepare")
    exe = target / "Scripts" / "python.exe"
    if not target.exists():
        subprocess.run([sys.executable, "-m", "venv", target], check=True)
    if not exe.is_file():
        raise ValueError(f"Incomplete virtual environment at {target}")
    print(exe.resolve())


async def exchange(proc, spec, args):
    async def request(meta, pixels=b""):
        proc.stdin.write(json.dumps(meta).encode() + b"\n")
        proc.stdin.write(pixels)
        await proc.stdin.drain()
        line = await proc.stdout.readline()
        if not line:
            raise RuntimeError("Missing worker reply")
        reply = json.loads(line)
        if "error" in reply:
            await proc.wait()  # Finish writing the plugin traceback before cleanup.
            raise RuntimeError("Plugin failed: " + str(reply["error"]))
        return reply

    settings = {key: choices[0] for key, choices in spec["options"].items()}
    fields = spec.get("settings", {})
    settings.update({k: f["default"] for k, f in fields.items()})
    for option in args.set:
        name, sep, value = option.partition("=")
        field = fields.get(name)
        if field and field["type"] != "string":
            try:
                value = json.loads(value)
            except ValueError:
                raise ValueError(f"Invalid --set {option}") from None
        if not sep or not (accepts(field, value) if field else value in spec["options"].get(name, [])):
            raise ValueError(f"Invalid --set {option}. Available settings: {', '.join(settings)}")
        settings[name] = value
    header = dict(legacy=not spec["api"], interval=spec["interval"], settings=settings)
    if spec["api"] == 2:
        header["resources"] = {}
        for key, resource in spec.get("resources", {}).items():
            dest = args.path.resolve() / "resources" / (resource["sha256"] + Path(resource["path"]).suffix)
            if not dest.is_file() or dest.stat().st_size != resource["bytes"] or hashlib.sha256(dest.read_bytes()).hexdigest() != resource["sha256"]:
                raise ValueError(f"Missing or changed resource: {dest}")
            header["resources"][key] = str(dest)
    if "ready" not in await request(header):
        raise ValueError("Missing worker handshake")
    durations = []
    w, h = args.width, args.height
    for seq, raw in enumerate(args.bgra or itertools.repeat(None, args.frames), start=1):
        pixels = b""
        if spec["input"] in ("screen", "region"):
            pixels = raw.read_bytes() if raw else bytes([seq % 256, 125, 80, 255]) * w * h
            if len(pixels) != w * h * 4:
                raise ValueError("Expected packed BGRA matching width and height")
        elif raw:
            raise ValueError("This plugin does not take pixels")
        meta = dict(sequence=seq, timestamp_ms=seq * max(8, spec["interval"]), size=len(pixels),
                    source=None if spec["input"] == "none" else "replay", session=1, geometry=1,
                    width=w if spec["input"] != "none" else 0, height=h if spec["input"] != "none" else 0,
                    region=dict(x=0, y=0, width=w, height=h) if pixels else None)
        start = time.perf_counter_ns()
        result = (await request(meta, pixels))["result"]
        if args.profile:
            durations.append((time.perf_counter_ns() - start) / 1e6)
        if result is not None and not isinstance(result, dict):
            raise ValueError("process must return a result or None")
        print(json.dumps(result, ensure_ascii=False))
    if durations:
        durations.sort()
        print(json.dumps({"frames": len(durations), "worker_roundtrip_ms": {
            f"p{q}": round(durations[math.ceil(len(durations)*q/100) - 1], 3)
            for q in (50, 95, 99)}}), file=sys.stderr)
    proc.stdin.close()
    if await proc.wait():
        raise RuntimeError("Worker exited with an error")


async def replay(path, spec, args):
    if (args.width <= 0 or args.height <= 0 or args.width * args.height > 16777216
            or args.frames < 1 or args.timeout < 1):
        raise ValueError("Invalid replay size or timeout")
    local = path / ".venv" / "Scripts" / "python.exe"
    proc = await asyncio.create_subprocess_exec(
        str(local) if spec["api"] and local.is_file() else sys.executable, "-B", "-u", "-X", "utf8", str(Path(__file__).with_name("worker.py")),
        str(path / "screen_hud.py"), stdin=subprocess.PIPE, stdout=subprocess.PIPE, limit=1048576)
    try:
        await asyncio.wait_for(exchange(proc, spec, args), timeout=args.timeout)
    except asyncio.TimeoutError:
        raise SystemExit(f"Replay timed out after {args.timeout} seconds") from None
    finally:
        if proc.returncode is None:
            # A Windows venv launcher can have a separate Python child holding both pipes.
            if os.name == "nt":
                taskkill = Path(os.environ["SystemRoot"]) / "System32" / "taskkill.exe"
                subprocess.run([taskkill, "/T", "/F", "/PID", str(proc.pid)],
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            try:
                proc.kill()
            except ProcessLookupError:
                pass
            await proc.wait()
        proc.stdin.close()


def fetch_resources(path, spec):
    """Explicit developer command. Checking or packaging never accesses the network."""
    from urllib.request import HTTPRedirectHandler, build_opener
    import tempfile

    class Direct(HTTPRedirectHandler):
        def redirect_request(self, *args):
            return None

    for key, item in spec.get("resources", {}).items():
        dest = path / "resources" / (item["sha256"] + Path(item["path"]).suffix)
        if dest.is_file() and dest.stat().st_size == item["bytes"] and hashlib.sha256(dest.read_bytes()).hexdigest() == item["sha256"]:
            continue
        base = "https://media.githubusercontent.com/media/" if item["source"] == "github-lfs" else "https://raw.githubusercontent.com/"
        print(f"{key} · {item['bytes']} bytes · {base}{item['path']}")
        with build_opener(Direct).open(base + item["path"], timeout=90) as response:
            data = response.read(item["bytes"] + 1)
        if len(data) != item["bytes"] or hashlib.sha256(data).hexdigest() != item["sha256"]:
            raise ValueError(f"Resource checksum or size mismatch: {key}")
        dest.parent.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=dest.parent) as temp:
            staged = Path(temp) / "download"
            staged.write_bytes(data)
            staged.replace(dest)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=["new", "check", "replay", "pack", "env", "release", "resources"])
    parser.add_argument("--repository", help="Release repository as owner/name")
    parser.add_argument("--profile", action="store_true", help="Write worker latency percentiles to stderr")
    parser.add_argument("path", type=Path)
    parser.add_argument("--runtime", choices=["html", "python-html", "python"])
    parser.add_argument("--id", help="Stable package id for new plugins")
    parser.add_argument("--out", type=Path, default=Path("packages"))
    parser.add_argument("--width", type=int, default=64)
    parser.add_argument("--height", type=int, default=48)
    parser.add_argument("--frames", type=int, default=3)
    parser.add_argument("--bgra", type=Path, nargs="+")
    parser.add_argument("--set", action="append", default=[], metavar="KEY=VALUE",
                        help="Replay with a declared plugin option (repeatable)")
    parser.add_argument("--timeout", type=int, default=30)
    args = parser.parse_args()
    if args.profile and args.command != "replay":
        parser.error("--profile is only available for replay")
    if args.repository and args.command != "release":
        parser.error("--repository is only available for release")
    if args.set and args.command != "replay":
        parser.error("--set is only available for replay")
    if (args.runtime or args.id) and args.command != "new":
        parser.error("--runtime and --id are only for new")
    if args.command == "env":
        return environment(args.path)
    if args.command == "new":
        if args.id is not None:
            check_id(args.id)
        create(args.path, args.runtime or "python", args.id)
    spec = check(args.path)
    if args.command == "resources":
        return fetch_resources(args.path, spec)
    if args.command == "release":
        return release_kit(args.path, spec, args.out, args.repository)
    if args.command == "pack":
        return pack(args.path, spec, args.out)
    if args.command == "replay":
        if spec.get("runtime") == "html":
            raise ValueError("HTML pages have no frame input. Use Run HTML preview in the editor.")
        asyncio.run(replay(args.path, spec, args))
    else:
        print(f"{args.path.name} · API {spec['api']} · OK")


if __name__ == "__main__":
    try:
        main()
    except (SyntaxError, ValueError, RuntimeError, OSError, KeyError, TypeError, subprocess.CalledProcessError) as exc:
        raise SystemExit(str(exc)) from None
