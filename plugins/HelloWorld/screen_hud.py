import json
import time

_READY = False

def oninit():
    global _READY
    _READY = True
    return True

def is_ready():
    return _READY

def interval():
    """返回插件的轮询间隔（毫秒）
    
    这个接口供Rust后端读取，用于设置monitoring线程的轮询间隔。
    如果没有这个接口或读取失败，后端将不会sleep。
    
    Returns:
        int: 轮询间隔，单位毫秒
    """
    return 3000  # HelloWorld插件使用3000ms的轮询间隔

def on_screenshot(image):
    # image is a dict-like from Rust: { width, height, data(bytes) }
    # We ignore pixels here and just return a timestamp payload.
    payload = {
        "ts": int(time.time() * 1000)
    }
    return json.dumps(payload)

def ondestroy():
    return True

