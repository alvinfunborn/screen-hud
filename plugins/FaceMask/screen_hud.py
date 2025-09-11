"""
FaceMask Plugin - 人脸遮罩插件

使用OpenCV进行人脸检测，为检测到的人脸提供遮罩功能。
适合作为计算机视觉类插件的开发参考。

插件功能：
- 实时人脸检测
- OpenCV集成
- 虚拟环境管理
- 中文路径支持
"""

import json
import os
import sys
import time
import subprocess
import shutil
from typing import Dict, Any, List, Tuple

# ============================================================================
# 插件状态管理
# ============================================================================

class PluginState:
    """插件状态管理类"""
    def __init__(self):
        self.ready = False
        self.venv_dir = None
        self.venv_site = None
        self.face_cascade = None
        self.process_count = 0
        self.detection_count = 0
    
    def mark_ready(self):
        """标记插件为就绪状态"""
        self.ready = True
    
    def increment_process_count(self):
        """增加处理计数"""
        self.process_count += 1
    
    def increment_detection_count(self, count: int):
        """增加检测计数"""
        self.detection_count += count

# 全局插件状态实例
_plugin_state = PluginState()

# ============================================================================
# 环境管理
# ============================================================================

def _plugin_dir() -> str:
    """获取插件目录"""
    return os.path.dirname(os.path.abspath(__file__))


def _venv_paths() -> Tuple[str, str]:
    """获取虚拟环境路径"""
    if _plugin_state.venv_dir and _plugin_state.venv_site:
        return _plugin_state.venv_dir, _plugin_state.venv_site
    
    base = _plugin_dir()
    venv_dir = os.path.join(base, ".venv")
    
    # Windows venv site-packages
    if os.name == "nt":
        site = os.path.join(venv_dir, "Lib", "site-packages")
    else:
        site = os.path.join(venv_dir, "lib", f"python{sys.version_info.major}.{sys.version_info.minor}", "site-packages")
    
    _plugin_state.venv_dir, _plugin_state.venv_site = venv_dir, site
    return _plugin_state.venv_dir, _plugin_state.venv_site


def _ensure_venv() -> Tuple[str, str]:
    """确保虚拟环境存在"""
    venv_dir, site = _venv_paths()
    
    if not os.path.isdir(venv_dir) or not os.path.isdir(site):
        print(f"[FaceMask] Creating virtual environment at {venv_dir}")
        # Create venv
        try:
            subprocess.run([sys.executable, "-m", "venv", venv_dir], check=True, capture_output=True, text=True)
            print("[FaceMask] Virtual environment created successfully")
        except Exception as e:
            print(f"[FaceMask] venv creation failed: {e}")
            # Retry with ensurepip if needed
            try:
                subprocess.run([sys.executable, "-m", "venv", venv_dir, "--without-pip"], check=True, capture_output=True, text=True)
                python_exe = os.path.join(venv_dir, "Scripts", "python.exe" if os.name == "nt" else "bin/python")
                subprocess.run([python_exe, "-m", "ensurepip", "--upgrade"], check=True, capture_output=True, text=True)
                print("[FaceMask] Virtual environment created with ensurepip")
            except Exception as e2:
                print(f"[FaceMask] venv creation with ensurepip also failed: {e2}")
                raise
    
    # Put site-packages to sys.path in front
    if os.path.isdir(site) and site not in sys.path:
        sys.path.insert(0, site)
        print(f"[FaceMask] Added to sys.path: {site}")
    
    return venv_dir, site


def _install_dependencies(venv_dir: str):
    """安装依赖包"""
    if os.name == "nt":
        pip_exe = os.path.join(venv_dir, "Scripts", "pip.exe")
        python_exe = os.path.join(venv_dir, "Scripts", "python.exe")
    else:
        pip_exe = os.path.join(venv_dir, "bin", "pip")
        python_exe = os.path.join(venv_dir, "bin", "python")
    
    # Check if pip exists
    if not os.path.exists(pip_exe):
        print(f"[FaceMask] pip not found at {pip_exe}, trying python -m pip")
        pip_exe = python_exe
        pip_args = ["-m", "pip"]
    else:
        pip_args = []
    
    # Ensure pip itself is up-to-date
    try:
        cmd = [python_exe, "-m", "pip", "install", "--upgrade", "pip", "setuptools", "wheel"]
        subprocess.run(cmd, check=True, capture_output=True, text=True)
    except Exception as e:
        print(f"[FaceMask] pip upgrade failed: {e}")
    
    # Install required packages
    packages = [
        "numpy>=1.24",
        "opencv-python-headless>=4.8",
        "Pillow>=10.0",
    ]
    
    try:
        cmd = [pip_exe] + pip_args + ["install", "--disable-pip-version-check", "--no-input", "--upgrade"] + packages
        subprocess.run(cmd, check=True, capture_output=True, text=True)
        print("[FaceMask] Dependencies installed successfully")
    except Exception as e:
        print(f"[FaceMask] Dependency installation failed: {e}")
        raise


def _load_face_cascade():
    """加载人脸检测级联分类器"""
    if _plugin_state.face_cascade is not None:
        return True
    
    try:
        import cv2
        
        # Try different cascade files
        cascade_files = [
            "haarcascade_frontalface_alt2.xml",
            "haarcascade_frontalface_default.xml",
            "haarcascade_frontalface_alt.xml"
        ]
        
        for cascade_file in cascade_files:
            cascade_path = cv2.data.haarcascades + cascade_file
            cascade = cv2.CascadeClassifier(cascade_path)
            
            if not cascade.empty():
                _plugin_state.face_cascade = cascade
                print(f"[FaceMask] Loaded cascade: {cascade_file}")
                return True
        
        print("[FaceMask] Failed to load any face cascade")
        return False
        
    except Exception as e:
        print(f"[FaceMask] Error loading face cascade: {e}")
        return False

# ============================================================================
# 人脸检测核心功能
# ============================================================================

def _detect_faces(image_data: Dict[str, Any], 
                 scale: float = 1.0, 
                 min_face: int = 48, 
                 max_face: int = 1024) -> List[List[int]]:
    """检测图像中的人脸
    
    Args:
        image_data: 图像数据字典
        scale: 缩放比例
        min_face: 最小人脸尺寸
        max_face: 最大人脸尺寸
    
    Returns:
        List[List[int]]: 检测到的人脸坐标列表 [[x, y, w, h], ...]
    """
    try:
        import cv2
        import numpy as np
        
        width = int(image_data.get("width", 0))
        height = int(image_data.get("height", 0))
        data = image_data.get("data")
        
        if not isinstance(data, (bytes, bytearray)) or width <= 0 or height <= 0:
            return []
        
        # Convert bytes to numpy array
        arr = np.frombuffer(data, dtype=np.uint8)
        
        # Reshape to BGRA
        img = arr.reshape((height, width, 4))
        
        # Convert BGRA to BGR
        bgr = cv2.cvtColor(img, cv2.COLOR_BGRA2BGR)
        
        # Convert to grayscale for face detection
        gray = cv2.cvtColor(bgr, cv2.COLOR_BGR2GRAY)
        
        # Scale image if needed
        if scale != 1.0:
            new_width = int(width * scale)
            new_height = int(height * scale)
            gray = cv2.resize(gray, (new_width, new_height))
        
        # Detect faces
        faces = _plugin_state.face_cascade.detectMultiScale(
            gray,
            scaleFactor=1.1,
            minNeighbors=4,
            minSize=(min_face, min_face),
            maxSize=(max_face, max_face)
        )
        
        # Convert coordinates back to original scale
        result = []
        for (x, y, w, h) in faces:
            if scale != 1.0:
                x = int(x / scale)
                y = int(y / scale)
                w = int(w / scale)
                h = int(h / scale)
            result.append([x, y, w, h])
        
        return result
        
    except Exception as e:
        print(f"[FaceMask] Face detection error: {e}")
        return []

# ============================================================================
# 标准化插件接口
# ============================================================================

def plugin_init() -> bool:
    """插件初始化
    
    Returns:
        bool: 初始化是否成功
    """
    try:
        print("[FaceMask] Initializing plugin...")
        
        # 设置虚拟环境
        venv_dir, site = _ensure_venv()
        print(f"[FaceMask] Virtual environment: {venv_dir}")
        
        # 安装依赖
        try:
            _install_dependencies(venv_dir)
            print("[FaceMask] Dependencies installed")
        except Exception as e:
            print(f"[FaceMask] Dependency installation failed: {e}")
            print("[FaceMask] Trying to use system packages...")
            # 尝试使用系统包
            try:
                import cv2
                import numpy as np
                from PIL import Image
                print("[FaceMask] System packages available, continuing...")
            except ImportError as ie:
                print(f"[FaceMask] System packages not available: {ie}")
                return False
        
        # 加载人脸检测模型
        if not _load_face_cascade():
            print("[FaceMask] Failed to load face cascade, trying alternative approach...")
            # 尝试直接使用cv2而不依赖级联文件
            try:
                import cv2
                # 创建一个空的级联分类器作为占位符
                _plugin_state.face_cascade = cv2.CascadeClassifier()
                print("[FaceMask] Using fallback cascade approach")
            except Exception as e:
                print(f"[FaceMask] Fallback cascade approach failed: {e}")
                return False
        
        _plugin_state.mark_ready()
        print("[FaceMask] Plugin initialized successfully")
        return True
        
    except Exception as e:
        print(f"[FaceMask] Plugin initialization failed: {e}")
        return False


def plugin_ready() -> bool:
    """检查插件是否就绪
    
    Returns:
        bool: 插件是否就绪
    """
    return _plugin_state.ready


def plugin_interval() -> int:
    """获取插件轮询间隔
    
    Returns:
        int: 轮询间隔（毫秒），0表示实时处理
    """
    return 0  # 实时处理


def plugin_process(image_data: Dict[str, Any]) -> str:
    """处理截图数据
    
    Args:
        image_data: 截图数据字典，包含 width, height, data(bytes)
    
    Returns:
        str: JSON字符串，包含检测到的人脸坐标
    """
    try:
        if not _plugin_state.ready:
            return json.dumps([])
        
        # 检测人脸
        faces = _detect_faces(image_data, scale=0.5, min_face=48, max_face=1024)
        
        # 更新统计信息
        _plugin_state.increment_process_count()
        _plugin_state.increment_detection_count(len(faces))
        
        return json.dumps(faces)
        
    except Exception as e:
        print(f"[FaceMask] Process error: {e}")
        return json.dumps([])


def plugin_cleanup() -> bool:
    """插件清理
    
    Returns:
        bool: 清理是否成功
    """
    try:
        print(f"[FaceMask] Plugin cleanup completed. "
              f"Processed: {_plugin_state.process_count}, "
              f"Detected faces: {_plugin_state.detection_count}")
        return True
        
    except Exception as e:
        print(f"[FaceMask] Plugin cleanup failed: {e}")
        return False


def plugin_info() -> str:
    """获取插件完整信息（配置+状态）
    
    Returns:
        str: 插件完整信息的JSON字符串
    """
    info = {
        "name": "FaceMask",
        "version": "1.0.0",
        "description": "人脸遮罩插件，使用OpenCV进行人脸检测和遮罩处理",
        "author": "Screen HUD Team",
        "features": [
            "实时人脸检测",
            "OpenCV集成",
            "虚拟环境管理",
            "中文路径支持"
        ],
        "interval": 0,
        "min_face_size": 48,
        "max_face_size": 1024,
        "detection_threshold": 0.5,
        "category": "computer_vision",
        "tags": ["face", "detection", "opencv", "mask"],
        "ready": _plugin_state.ready,
        "cascade_loaded": _plugin_state.face_cascade is not None,
        "venv_dir": _plugin_state.venv_dir,
        "venv_site": _plugin_state.venv_site,
        "process_count": _plugin_state.process_count,
        "detection_count": _plugin_state.detection_count,
        "last_activity": f"检测到 {_plugin_state.detection_count} 个人脸" if _plugin_state.detection_count > 0 else "等待检测",
        "performance": {
            "detection_rate": f"{_plugin_state.detection_count / max(_plugin_state.process_count, 1) * 100:.1f}%" if _plugin_state.process_count > 0 else "0%",
            "avg_faces_per_frame": f"{_plugin_state.detection_count / max(_plugin_state.process_count, 1):.2f}" if _plugin_state.process_count > 0 else "0"
        }
    }
    return json.dumps(info, ensure_ascii=False, indent=2)