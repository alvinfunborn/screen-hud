import json
import os
import sys
import time
import subprocess
import shutil

_READY = False
_VENV_DIR = None
_VENV_SITE = None
_FACE_CASCADE = None


def _plugin_dir():
    return os.path.dirname(os.path.abspath(__file__))


def _venv_paths():
    global _VENV_DIR, _VENV_SITE
    if _VENV_DIR and _VENV_SITE:
        return _VENV_DIR, _VENV_SITE
    base = _plugin_dir()
    venv_dir = os.path.join(base, ".venv")
    # Windows venv site-packages
    site = os.path.join(venv_dir, "Lib", "site-packages") if os.name == "nt" else os.path.join(venv_dir, "lib", f"python{sys.version_info.major}.{sys.version_info.minor}", "site-packages")
    _VENV_DIR, _VENV_SITE = venv_dir, site
    return _VENV_DIR, _VENV_SITE


def _ensure_venv():
    venv_dir, site = _venv_paths()
    if not os.path.isdir(venv_dir) or not os.path.isdir(site):
        # Create venv
        try:
            subprocess.run([sys.executable, "-m", "venv", venv_dir], check=True)
        except Exception:
            # Retry with ensurepip if needed
            subprocess.run([sys.executable, "-m", "venv", venv_dir, "--without-pip"], check=True)
            subprocess.run([os.path.join(venv_dir, "Scripts", "python.exe" if os.name == "nt" else "bin/python"), "-m", "ensurepip", "--upgrade"], check=True)
    # Put site-packages to sys.path in front
    if os.path.isdir(site) and site not in sys.path:
        sys.path.insert(0, site)
    return venv_dir, site


def _pip_exe(venv_dir):
    if os.name == "nt":
        return os.path.join(venv_dir, "Scripts", "pip.exe")
    return os.path.join(venv_dir, "bin", "pip")


def _python_exe(venv_dir):
    if os.name == "nt":
        return os.path.join(venv_dir, "Scripts", "python.exe")
    return os.path.join(venv_dir, "bin", "python")


def _install_deps(venv_dir):
    pip = _pip_exe(venv_dir)
    py = _python_exe(venv_dir)
    # Ensure pip itself is up-to-date
    try:
        subprocess.run([py, "-m", "pip", "install", "--upgrade", "pip", "setuptools", "wheel"], check=True)
    except Exception:
        pass
    # Prefer headless OpenCV to reduce GUI deps
    pkgs = [
        "numpy>=1.24",
        "opencv-python-headless>=4.8",
        "Pillow>=10.0",
    ]
    subprocess.run([pip, "install", "--disable-pip-version-check", "--no-input", "--upgrade", *pkgs], check=True)


def _ensure_imports_and_models():
    global _FACE_CASCADE
    import importlib
    cv2 = importlib.import_module("cv2")
    # Lazy load cascade once
    if _FACE_CASCADE is None:
        cascade = cv2.CascadeClassifier(cv2.data.haarcascades + "haarcascade_frontalface_alt2.xml")
        if cascade.empty():
            cascade = cv2.CascadeClassifier(cv2.data.haarcascades + "haarcascade_frontalface_default.xml")
        _FACE_CASCADE = cascade
    return True


def _detect_faces(image_dict, scale=1.0, use_gray=True, min_face=48, max_face=1024, scale_factor=1.1, min_neighbors=4):
    import numpy as np
    import cv2
    width = int(image_dict.get("width", 0))
    height = int(image_dict.get("height", 0))
    data = image_dict.get("data")
    
    if not isinstance(data, (bytes, bytearray)) or width <= 0 or height <= 0:
        return []
    
    arr = np.frombuffer(data, dtype=np.uint8)
    
    try:
        img = arr.reshape(height, width, 4)
    except Exception:
        return []
    if use_gray:
        working = cv2.cvtColor(img, cv2.COLOR_BGRA2GRAY)
    else:
        working = cv2.cvtColor(img, cv2.COLOR_BGRA2BGR)

    s = float(scale) if scale and scale > 0 else 1.0
    if abs(s - 1.0) > 1e-6:
        new_w = max(1, int(round(width * s)))
        new_h = max(1, int(round(height * s)))
        working = cv2.resize(working, (new_w, new_h), interpolation=cv2.INTER_LINEAR)
        inv = 1.0 / s
    else:
        new_w, new_h = width, height
        inv = 1.0

    if use_gray:
        gray = working
    else:
        gray = cv2.cvtColor(working, cv2.COLOR_BGR2GRAY)
    gray = cv2.equalizeHist(gray)

        # 不强制设置 minSize 和 maxSize，让 OpenCV 使用默认值
    # 这样可以检测出更自然的人脸框比例
    faces = _FACE_CASCADE.detectMultiScale(
        gray,
        scaleFactor=float(scale_factor),
        minNeighbors=int(min_neighbors),
        # minSize 和 maxSize 使用默认值，不强制正方形
    )

    boxes = []
    for (x, y, w, h) in faces:
        # 直接返回检测到的原始框（仅做缩放与边界裁剪），不引入任何比率或随机变化
        ox = int(round(x * inv))
        oy = int(round(y * inv))
        ow = int(round(w * inv))
        oh = int(round(h * inv))

        # 边界裁剪，确保在屏幕范围内
        ox = max(0, min(ox, width - 1))
        oy = max(0, min(oy, height - 1))
        ow = max(1, min(ow, width - ox))
        oh = max(1, min(oh, height - oy))

        boxes.append([ox, oy, ow, oh, 0.0])  # [x, y, w, h, angle]
    return boxes


def oninit():
    global _READY
    try:
        venv_dir, _ = _ensure_venv()
        _install_deps(venv_dir)
        # Ensure venv site-packages is importable in current interpreter
        _, site = _venv_paths()
        if os.path.isdir(site) and site not in sys.path:
            sys.path.insert(0, site)
        _ensure_imports_and_models()
        _READY = True
        return True
    except Exception as e:
        # Best-effort: try without venv but with system packages
        try:
            _ensure_imports_and_models()
            _READY = True
            return True
        except Exception:
            _READY = False
            print(f"FaceBlur oninit error: {e}")
            return False


def is_ready():
    return _READY


def on_screenshot(image):
    # image: { width, height, data(bytes) }
    try:
        if not _READY:
            return json.dumps([])
        
        _ensure_imports_and_models()
        
        boxes = _detect_faces(
            image,
            scale=1.0,
            use_gray=True,
            min_face=48,
            max_face=2048,
            scale_factor=1.1,
            min_neighbors=4,
        )
        
        return json.dumps(boxes)
        
    except Exception as e:
        print(f"FaceBlur: on_screenshot 错误: {e}")
        return json.dumps([])


def ondestroy():
    return True


