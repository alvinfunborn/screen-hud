# FaceRecognition Plugin

> Real-time face recognition and mosaic masking desktop privacy protection tool
> Based on InsightFace + ONNX Runtime, supports known face database recognition and high-precision detection

---

## 📖 Use Cases

- Automatically mask "target persons" when watching any video or image
- Cover all scenarios including local players, browsers, image viewers, etc.
- Protect privacy and avoid accidental exposure of sensitive face information

---

## 🚀 Core Features

- **High-precision recognition**:
  - Based on InsightFace buffalo_l model, 99.5%+ recognition accuracy
  - Supports known face database and real-time recognition
  - GPU/CPU adaptive acceleration (CUDA → DirectML → CPU)
- **Intelligent working modes**:
  - With target database: Only return recognition boxes for matched "target persons"
  - Without target database: Detect "all faces" and mark as Unknown
- **Automated environment**:
  - First startup automatically creates venv and silently installs dependencies
  - Automatically downloads InsightFace models and dependency libraries
- **Security**:
  - Open source and auditable, no network connection, no backdoors
  - Local processing, no data upload

---

## 🎯 Installation and Running

### Method 1: Direct Use (Recommended)

1. Ensure Screen HUD is installed and running
2. Create subfolders in the `plugins/FaceRecognition/known_faces/` directory
3. Create folders for each person (such as `张三`, `李四`, etc.)
4. Place photos of that person in the subfolder (supports jpg, jpeg, png formats)
5. Start Screen HUD, select FaceRecognition plugin to begin monitoring

**Directory structure example**:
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

### Environment Requirements

- **Windows 10/11** - Currently supported platform

**First startup will automatically**:
- Detect system Python; create venv and install dependencies if unavailable
- Download InsightFace models and ONNX Runtime
- Extract known face features and save to `face_features.pkl`

---

## ⚡ GPU Acceleration Configuration (Optional)

### CUDA Acceleration (Recommended)

**Prerequisites**:
- NVIDIA GPU + CUDA 12.x (CUDA 13.x not supported)
- NVIDIA cuDNN 9
- Latest NVIDIA drivers

**Installation steps**:
1. Install NVIDIA CUDA 12.x (download from NVIDIA official website)
2. Install Windows x64 NVIDIA cuDNN 9
3. Ensure `cudnn64_9.dll` is in system PATH
4. Restart Screen HUD

**Verification**: After startup, logs should show `Applied providers: ['CUDAExecutionProvider', 'CPUExecutionProvider']`

### DirectML Acceleration

- Windows 10+ + DirectX 12+
- Automatic detection and configuration, no manual setup required

### Performance Comparison

- **CUDA**: 10-50x CPU performance improvement
- **DirectML**: 3-10x CPU performance improvement  
- **CPU**: Baseline performance, best compatibility

---

## 🔧 Configuration

### Polling Interval
```python
def plugin_interval() -> int:
    return 0  # Real-time processing, can be adjusted to 0-500ms
```

### Detection Parameters
- **Detection scale ratio**: 0.5 (improve detection speed)
- **Minimum face size**: 48x48 pixels
- **Maximum face size**: 2048x2048 pixels
- **Recognition threshold**: 0.5 (cosine similarity)
- **Feature matching threshold**: 0.3

### Known Face Management

**Photo requirements**:
- **Quantity**: Recommend 5-10 photos per person (≥3 usable, >20 usually diminishing returns)
- **Quality**: Side length ≥ 160-200px, clear, unobstructed
- **Diversity**: Slight pose/expression/lighting variations; some glasses wearing is acceptable
- **Organization**: One folder per person, don't mix photos of different people

**Important note**: The plugin fully supports Chinese paths and filenames, you can safely use Chinese naming!

---

## 📊 Return Data Format

### plugin_process() Return Format
```json
[
  [x, y, w, h, angle, name, confidence],
  [100, 150, 80, 100, 15.5, "张三", 0.95],
  [300, 200, 90, 110, -5.2, "Unknown", 0.87]
]
```

---

## 🔍 Common Issues and Solutions

### CUDA Version Compatibility Issues

**Problem**: Errors encountered when using CUDA 13.x

**Root cause**: Current onnxruntime-gpu version is specifically built for CUDA 12.x

**Solution**:
1. Install NVIDIA CUDA 12.x (not 13.x)
2. Install Windows x64 NVIDIA cuDNN 9
3. Ensure NVIDIA drivers are up to date

### Missing cuDNN 9 Error

**Problem**: Application shows CUDA/cuDNN missing warning and falls back to DirectML

**Solution**:
1. Download Windows x64 NVIDIA cuDNN 9
2. Add `bin` directory to system PATH, or
3. Copy `cudnn64_9.dll` to application's ONNX Runtime directory

### Low Recognition Accuracy

**Solution**:
1. Increase quantity and diversity of known face photos
2. Ensure high photo quality (clear, unobstructed)
3. Adjust recognition threshold parameters
4. Improve lighting conditions

### Performance Issues

**Solution**:
1. Adjust polling interval (0ms real-time processing, or 100-500ms balance performance)
2. Reduce image resolution (adjust detection scale ratio)
3. Use GPU acceleration (install CUDA or DirectML)
4. Limit face size range

---

## 📄 Related Resources

- [Screen HUD Main Project Documentation](../README.md)
- [InsightFace Official Documentation](https://github.com/deepinsight/insightface)
- [ONNX Runtime Documentation](https://onnxruntime.ai/)

---

**FaceRecognition Plugin** - High-precision, high-performance face recognition and privacy protection solution 🎭
