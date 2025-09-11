# FaceRecognition 插件

> 实时人脸识别与马赛克遮罩的桌面隐私保护工具
> 基于 InsightFace + ONNX Runtime，支持已知人脸库识别和高精度检测

---

## 📖 需求场景

- 观看任何视频或图片时，自动对"目标人物"打码
- 覆盖本地播放器、浏览器、图像查看器等全场景
- 保护隐私，避免意外暴露敏感人脸信息

---

## 🚀 核心特性

- **高精度识别**：
  - 基于 InsightFace buffalo_l 模型，99.5%+ 识别准确率
  - 支持已知人脸库和实时识别
  - GPU/CPU 自适应加速（CUDA → DirectML → CPU）
- **智能工作模式**：
  - 有目标库：仅对命中的"目标人物"返回识别框
  - 无目标库：检测"全部人脸"并标记为 Unknown
- **自动化环境**：
  - 首次启动自动创建 venv、静默安装依赖
  - 自动下载 InsightFace 模型和依赖库
- **安全性**：
  - 开源可审计，无网络连接，无后门
  - 本地处理，数据不上传

---

## 🎯 安装与运行

### 方式一：直接使用（推荐）

1. 确保 Screen HUD 已安装并运行
2. 在 `plugins/FaceRecognition/known_faces/` 目录下创建子文件夹
3. 为每个人创建文件夹（如 `张三`、`李四` 等）
4. 在子文件夹中放入该人的照片（支持 jpg、jpeg、png 格式）
5. 启动 Screen HUD，选择 FaceRecognition 插件开始监控

**目录结构示例**：
```
plugins/FaceRecognition/
├── known_faces/
│   ├── 张三/
│   │   ├── photo1.jpg
│   │   └── photo2.png
│   ├── 李四/
│   │   └── photo1.jpg
│   └── 小鹿/
│       ├── face1.png
│       └── face2.jpg
├── screen_hud.py
└── screen_hud.html
```

### 环境要求

- **Windows 10/11** - 当前支持平台

**首启会自动**：
- 检测系统 Python；若不可用则创建 venv 并安装依赖
- 下载 InsightFace 模型和 ONNX Runtime
- 提取已知人脸特征并保存到 `face_features.pkl`

---

## ⚡ GPU 加速配置（可选）

### CUDA 加速（推荐）

**前置要求**：
- NVIDIA GPU + CUDA 12.x（不支持 CUDA 13.x）
- NVIDIA cuDNN 9
- 最新 NVIDIA 驱动

**安装步骤**：
1. 安装 NVIDIA CUDA 12.x（从 NVIDIA 官网下载）
2. 安装 Windows x64 的 NVIDIA cuDNN 9
3. 确保 `cudnn64_9.dll` 在系统 PATH 中
4. 重启 Screen HUD

**验证**：启动后日志应显示 `Applied providers: ['CUDAExecutionProvider', 'CPUExecutionProvider']`

### DirectML 加速

- Windows 10+ + DirectX 12+
- 自动检测和配置，无需手动设置

### 性能对比

- **CUDA**：10-50x CPU 性能提升
- **DirectML**：3-10x CPU 性能提升  
- **CPU**：基准性能，兼容性最佳

---

## 🔧 配置说明

### 轮询间隔
```python
def plugin_interval() -> int:
    return 0  # 实时处理，可调整为 0-500ms
```

### 检测参数
- **检测缩放比例**：0.5（提高检测速度）
- **最小人脸尺寸**：48x48 像素
- **最大人脸尺寸**：2048x2048 像素
- **识别阈值**：0.5（余弦相似度）
- **特征匹配阈值**：0.3

### 已知人脸管理

**照片要求**：
- **张数**：推荐每人 5-10 张（≥3 可用，>20 通常收益递减）
- **质量**：边长 ≥ 160-200px，清晰、无遮挡
- **多样性**：轻微姿态/表情/光照变化；少量戴眼镜可保留
- **组织**：一人一文件夹，不要混入他人照片

**重要提示**：插件完全支持中文路径和文件名，可以安全使用中文命名！

---

## 📊 返回数据格式

### plugin_process() 返回格式
```json
[
  [x, y, w, h, angle, name, confidence],
  [100, 150, 80, 100, 15.5, "张三", 0.95],
  [300, 200, 90, 110, -5.2, "Unknown", 0.87]
]
```

---

## 🔍 常见问题与解决方案

### CUDA 版本兼容性问题

**问题**：使用 CUDA 13.x 时遇到错误

**根本原因**：当前的 onnxruntime-gpu 版本专门为 CUDA 12.x 构建

**解决方案**：
1. 安装 NVIDIA CUDA 12.x（不是 13.x）
2. 安装 Windows x64 的 NVIDIA cuDNN 9
3. 确保 NVIDIA 驱动是最新的

### 缺少 cuDNN 9 错误

**问题**：应用显示缺少 CUDA/cuDNN 的警告并回退到 DirectML

**解决方案**：
1. 下载 Windows x64 的 NVIDIA cuDNN 9
2. 将 `bin` 目录添加到系统 PATH，或
3. 将 `cudnn64_9.dll` 复制到应用的 ONNX Runtime 目录

### 识别准确率低

**解决方案**：
1. 增加已知人脸照片数量和多样性
2. 确保照片质量高（清晰、无遮挡）
3. 调整识别阈值参数
4. 改善光照条件

### 性能问题

**解决方案**：
1. 调整轮询间隔（0ms 实时处理，或 100-500ms 平衡性能）
2. 降低图像分辨率（调整检测缩放比例）
3. 使用 GPU 加速（安装 CUDA 或 DirectML）
4. 限制人脸尺寸范围

---

## 📄 相关资源

- [Screen HUD 主项目文档](../README.md)
- [InsightFace 官方文档](https://github.com/deepinsight/insightface)
- [ONNX Runtime 文档](https://onnxruntime.ai/)
