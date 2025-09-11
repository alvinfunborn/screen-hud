# FaceMask Plugin

> Real-time face detection and mosaic masking desktop privacy protection tool
> Based on OpenCV + Canvas, supports multi-display and high-frame low-latency rendering

---

## 📖 Use Cases

- Automatically mask "all faces" when watching any video or image
- Cover all scenarios including local players, browsers, image viewers, etc.
- Protect privacy and avoid accidental exposure of face information

---

## 🚀 Core Features

- **Real-time face detection**:
  - High-precision detection using OpenCV Haar cascade classifier
  - Supports multi-scale face detection and angle recognition
  - Lightweight design, low resource consumption
- **Automated environment**:
  - First startup automatically creates venv and silently installs dependencies
  - Automatically downloads OpenCV models and dependency libraries
- **Security**:
  - Open source and auditable, no network connection, no backdoors
  - Local processing, no data upload

---

## 🎯 Installation and Running

### Method 1: Direct Use (Recommended)

1. Ensure Screen HUD is installed and running
2. No additional configuration required, ready to use out of the box
3. Start Screen HUD, select FaceMask plugin to begin monitoring

**Directory structure**:
```
plugins/FaceMask/
├── screen_hud.py
├── screen_hud.html
└── README.md
```

### Environment Requirements

- **Windows 10/11** - Currently supported platform

**First startup will automatically**:
- Detect system Python; create venv and install dependencies if unavailable
- Download OpenCV models and dependency libraries
- Initialize face detector

---

## 🔧 Configuration

### Polling Interval
```python
def plugin_interval() -> int:
    return 100  # Update every 100ms, can be adjusted to 50-500ms
```

### Detection Parameters
- **Detection scale ratio**: 0.5 (improve detection speed)
- **Minimum face size**: 48x48 pixels
- **Maximum face size**: 1024x1024 pixels
- **Scale factor**: 1.1 (detection window scaling step)
- **Minimum neighbors**: 3 (detection confidence)
- **Mosaic expansion**: 1.2 (ensure complete masking)

### Mosaic Image
- **Format**: PNG format, transparent background
- **Style**: Checkerboard mosaic effect
- **Size**: Adaptive to face size
- **Rotation**: Supports arbitrary angle rotation

---

## 🔍 Common Issues and Solutions

### Low Detection Accuracy

**Solution**:
1. Adjust detection parameters (scale ratio, minimum neighbors, etc.)
2. Improve lighting conditions
3. Ensure faces are clear and unobstructed
4. Adjust minimum/maximum face size parameters

### Performance Issues

**Solution**:
1. Reduce detection resolution (decrease scale parameter value)
2. Increase polling interval (increase plugin_interval() return value)
3. Limit face size (adjust min_face and max_face parameters)

---

## 📄 Related Resources

- [Screen HUD Main Project Documentation](../README.md)
- [OpenCV Official Documentation](https://docs.opencv.org/)

---

**FaceMask Plugin** - Intelligent, efficient, privacy-protecting face mosaic solution 🎭
