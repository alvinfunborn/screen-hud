"""Private worker transport. stdin = JSON line + exact BGRA bytes, stdout = JSON lines."""
import importlib.util
import json
import os
import sys
import time

# Native dependencies can print directly to fd 1. Keep the protocol separate.
output = os.fdopen(os.dup(1), "wb")
os.dup2(2, 1)
sys.stdout = sys.stderr


def send(value):
    data = json.dumps(value, ensure_ascii=False, allow_nan=False).encode()
    if len(data) > 1048576:
        raise ValueError("Reply too large")
    output.write(data + b"\n")
    output.flush()


def run():
    path = os.path.abspath(sys.argv[1])
    hello = json.loads(sys.stdin.buffer.readline())
    if "resources" in hello:
        import base64
        import screenhud
        import hashlib
        from pathlib import Path
        screenhud.resources = hello.pop("resources")
        for asset in map(Path, screenhud.resources.values()):
            if asset.stat().st_size > 24 * 1024 * 1024 or hashlib.sha256(asset.read_bytes()).hexdigest() != asset.stem:
                raise ValueError("Plugin resource changed. Prepare components again.")
        screenhud.reference_images = [base64.b64decode(image, validate=True)
                                      for image in hello.pop("references", [])]
    spec = importlib.util.spec_from_file_location("screenhud_plugin", path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    if "source" in hello:
        exec(compile(hello.pop("source"), path, "exec"), module.__dict__)
    else:
        sys.path.insert(0, os.path.dirname(path))
        spec.loader.exec_module(module)
    legacy = hello["legacy"]
    try:
        if legacy:
            if getattr(module, "plugin_init", lambda: True)() is False:
                raise RuntimeError("plugin_init failed")
            while not getattr(module, "plugin_ready", lambda: True)():
                time.sleep(0.1)
            interval = getattr(module, "plugin_interval", lambda: hello["interval"])()
        else:
            if hasattr(module, "setup"):
                module.setup(hello["settings"])
            interval = hello["interval"]
        send({"ready": int(interval)})
        stream = sys.stdin.buffer
        while True:
            line = stream.readline()
            if not line:
                return
            meta = json.loads(line)
            size = meta.pop("size")
            data = stream.read(size)
            if len(data) != size:
                return
            if legacy:
                value = module.plugin_process(dict(width=meta["width"], height=meta["height"], data=data))
                result = {"legacy": json.loads(value) if isinstance(value, str) else value}
            else:
                from screenhud import Frame
                result = module.process(Frame(data=data, **meta))
            send({"result": result})
    finally:
        cleanup = getattr(module, "plugin_cleanup" if legacy else "cleanup", None)
        if cleanup:
            cleanup()


try:
    run()
except Exception as exc:
    # Report the plugin location without leaking exception text, pixels or source lines.
    error = type(exc).__name__
    line = getattr(exc, "lineno", None) if isinstance(exc, SyntaxError) else None
    tb = exc.__traceback__
    while tb:
        if os.path.abspath(tb.tb_frame.f_code.co_filename) == os.path.abspath(sys.argv[1]):
            line = tb.tb_lineno
        tb = tb.tb_next
    if line:
        error += f" at screen_hud.py:{line}"
    send({"error": error})
    raise
