import json
import time

_READY = False

def oninit():
    global _READY
    _READY = True
    return True

def is_ready():
    return _READY

def on_screenshot(image):
    # image is a dict-like from Rust: { width, height, data(bytes) }
    # We ignore pixels here and just return a timestamp payload.
    payload = {
        "ts": int(time.time() * 1000)
    }
    return json.dumps(payload)

def ondestroy():
    return True

