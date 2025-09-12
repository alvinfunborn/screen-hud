# Screen HUD

> 实时屏幕监控与插件化扩展的桌面HUD工具
> 基于 Tauri + React + Rust，集成 Python 插件系统，支持多显示器与高性能渲染

---

## 👥 使用指南

### 需求场景

- **实时屏幕监控和分析**：实时监控屏幕内容，分析并显示HUD覆盖层
- **多显示器支持**：支持多显示器独立渲染
- **插件化扩展**：通过插件扩展功能

![app](./docs/app.png)

![app](./docs/plugin.png)

![demo](./docs/demo.gif)

### 核心特性

- **插件化架构**：
  - 支持自定义 Python 插件开发
- **多显示器支持**：
- **实时处理**：
  - 低延迟屏幕截图
  - 可配置轮询间隔
- **安全性**：
  - 开源可审计
  - 本地处理，无网络连接

### 插件列表

#### 🎭 [FaceRecognition](plugins/FaceRecognition/README_zh.md) - 人脸识别插件
- 基于 insightface 的高精度人脸检测和识别并打码
- 支持已知人脸库和实时识别
- GPU/CPU 自适应加速

#### 🖼️ [FaceMask](plugins/FaceMask/README_zh.md) - 人脸马赛克插件  
- 使用 OpenCV 进行实时人脸检测并打码

#### 🚀 [HelloWorld](plugins/HelloWorld/README_zh.md) - 示例插件
- 简单的文本显示示例
- 完整的标准化接口实现

### 安装与运行

#### 方式一：直接下载运行（推荐）

1. 前往[Releases页面](https://github.com/alvinfunborn/screen-hud/releases)下载发布包，解压到任意目录
2. 确保目录结构如下：
   ```
   your-directory/
   ├── screen-hud.exe
   ├── config.toml
   └── plugins/
       ├── HelloWorld/
       │   ├── screen_hud.html
       │   ├── screen_hud.py
       │   └── README.md
       ├── FaceMask/
       │   ├── screen_hud.html
       │   ├── screen_hud.py
       │   └── README.md
       └── FaceRecognition/
           ├── screen_hud.html
           ├── screen_hud.py
           ├── README.md
           └── known_faces/
               ├── 张三/
               │   ├── photo1.jpg
               │   └── photo2.jpg
               └── 李四/
                   ├── photo1.jpg
                   └── photo2.jpg
   ```
3. 双击 `screen-hud.exe` 运行

**环境要求**：
- **Windows 10/11** - 当前支持平台
- **Python 3.8+** - 插件运行环境（首次启动会自动检测）
- **WebView2** - 运行时（Windows 10/11 通常已预装）

**环境管理架构**：
- **Rust端负责**：应用启动时自动检测并安装系统Python和pip
- **插件端负责**：只需要初始化自己的包依赖（如OpenCV、numpy等）
- **智能降级**：优先使用系统包，系统包不可用时才创建虚拟环境

首启会自动：
- 检测系统 Python；若不可用则创建 venv 并安装依赖
- 后续启动会先验证 venv 依赖是否齐全，齐全则跳过安装

#### 方式二：源码编译运行

```bash
# 克隆仓库
git clone https://github.com/your-username/screen-hud.git
cd screen-hud

# 安装前端依赖
npm install

# 开发模式启动
npm run tauri dev
```

**前置要求**：
- **Node.js 18+** - 前端开发环境
- **Rust 1.70+** - Tauri 后端编译
- **Python 3.8+** - 插件运行环境
- **Windows 10/11** - 当前支持平台

**构建发布版本**：
```bash
# 构建前端
npm run build

# 构建 Tauri 应用
npm run tauri build
```

### 使用说明

#### 基本使用流程
1. **启动应用**：双击 `screen-hud.exe` 启动应用
2. **等待初始化**：应用会自动初始化所有插件
3. **选择插件**：在主界面选择要使用的插件
4. **选择显示器**：选择要监控的显示器
5. **启动监控**：点击启动按钮开始监控
6. **查看效果**：在选定的显示器上查看插件效果

#### 插件配置
- **FaceRecognition**：在 `plugins/FaceRecognition/known_faces/` 目录下添加已知人脸照片
- **FaceMask**：无需额外配置，开箱即用
- **HelloWorld**：无需额外配置，适合测试和学习

#### 配置选项
在 `config.toml` 中可以调整以下参数：
```toml
[monitoring]
interval = 8               # 检测间隔(ms)
capture_scale = 1.0        # 截图下采样倍率

[system]
log_level = "info"        # 日志级别
```

## 👨‍💻 开发指南

### 插件架构

#### 插件架构概述
Screen HUD 采用插件化架构，每个插件包含以下组件：
- **Python 后端**：处理截图数据，实现核心逻辑
- **HTML 前端**：渲染插件输出，显示在屏幕上

#### 环境管理架构
- **Rust端职责**：
  - 应用启动时自动检测系统Python和pip可用性
  - 如果系统Python/pip不可用，自动安装ensurepip
  - 为插件提供稳定的Python运行环境
- **插件端职责**：
  - 只需要在`plugin_init()`中初始化自己的包依赖
  - 优先使用系统包，系统包不可用时才创建虚拟环境
  - 专注于业务逻辑实现，无需关心Python环境管理

#### 插件工作流程
1. **应用启动**：预创建 overlay 窗口池
2. **用户选择**：选择插件和显示器启动监控
3. **独占监控**：自动停止同一显示器上的其他监控
4. **加载插件**：从池中获取窗口并加载插件
5. **数据处理**：插件处理截图数据并返回渲染信息
6. **实时渲染**：前端实时渲染插件输出

#### 插件结构
```
plugins/
├── YourPlugin/
│   ├── screen_hud.html    # HUD 显示页面
│   ├── screen_hud.py      # Python 插件逻辑
│   └── README.md          # 插件文档
```

### 标准化接口规范

#### 必需接口
- `plugin_init()`: 插件初始化，专注于包依赖安装和模型加载（Python环境由Rust端保证）
- `plugin_ready()`: 检查插件是否就绪
- `plugin_interval()`: 返回轮询间隔（毫秒）
- `plugin_process(image_data)`: 处理截图数据
- `plugin_cleanup()`: 插件清理和资源释放

#### 可选接口
- `plugin_info()`: 返回插件详细信息（JSON字符串）

#### 前端通信机制

##### Python到HTML的数据传递
Python插件的 `plugin_process()` 返回值会**直接传递给HTML前端**，无需额外的序列化步骤：

```python
def plugin_process(image_data) -> str:
    """处理截图数据，返回JSON字符串给前端"""
    return json.dumps({
        "type": "text",
        "content": "Hello World!",
        "position": {"x": 100, "y": 100},
        "style": {"fontSize": 24, "color": "#FF0000"}
    })
```

##### HTML前端消息接收
HTML前端使用 `window.addEventListener` 监听来自Rust后端的消息：

```html
<!DOCTYPE html>
<html>
<head>
    <title>Plugin HUD</title>
</head>
<body>
    <canvas id="canvas"></canvas>
    
    <script>
        // 监听来自Rust后端的消息
        window.addEventListener('message', function(event) {
            const data = JSON.parse(event.data);
            
            // 处理插件返回的数据
            if (data.type === 'text') {
                renderText(data.content, data.position, data.style);
            } else if (data.type === 'image') {
                renderImage(data.src, data.position, data.angle);
            }
        });
        
        function renderText(content, position, style) {
            const canvas = document.getElementById('canvas');
            const ctx = canvas.getContext('2d');
            
            ctx.font = `${style.fontSize}px ${style.fontFamily || 'Arial'}`;
            ctx.fillStyle = style.color;
            ctx.fillText(content, position.x, position.y);
        }
    </script>
</body>
</html>
```

##### 为什么使用window.addEventListener而不是Tauri API？

1. **Overlay窗口隔离**：Overlay窗口运行在独立的WebView2进程中，与主Tauri应用进程隔离
2. **解耦设计**：插件前端与主应用解耦，独立运行，安全稳定，不影响主窗口

#### 完整开发示例

##### Python后端 (screen_hud.py)
```python
import json

class PluginState:
    def __init__(self):
        self.ready = False
        self.message_count = 0

_plugin_state = PluginState()

def plugin_init() -> bool:
    """插件初始化"""
    _plugin_state.ready = True
    return True

def plugin_ready() -> bool:
    """检查插件是否就绪"""
    return _plugin_state.ready

def plugin_interval() -> int:
    """返回轮询间隔（毫秒）"""
    return 1000

def plugin_process(image_data) -> str:
    """处理截图数据"""
    _plugin_state.message_count += 1
    return json.dumps({
        "type": "text",
        "content": f"Hello World! ({_plugin_state.message_count})",
        "position": {"x": 100, "y": 100},
        "style": {"fontSize": 24, "color": "#FF0000"}
    })

def plugin_cleanup() -> bool:
    """插件清理"""
    return True

def plugin_info() -> str:
    """返回插件信息"""
    info = {
        "name": "YourPlugin",
        "version": "1.0.0",
        "description": "插件描述",
        "features": ["功能1", "功能2"],
        "status": {"ready": _plugin_state.ready}
    }
    return json.dumps(info, ensure_ascii=False, indent=2)
```

##### HTML前端 (screen_hud.html)
```html
<!DOCTYPE html>
<html>
<head>
    <title>Plugin HUD</title>
    <style>
        body {
            margin: 0;
            padding: 0;
            background: transparent;
            overflow: hidden;
        }
        #canvas {
            position: absolute;
            top: 0;
            left: 0;
        }
    </style>
</head>
<body>
    <canvas id="canvas"></canvas>
    
    <script>
        const canvas = document.getElementById('canvas');
        const ctx = canvas.getContext('2d');
        
        // 设置画布大小
        function resizeCanvas() {
            canvas.width = window.innerWidth;
            canvas.height = window.innerHeight;
        }
        
        // 监听窗口大小变化
        window.addEventListener('resize', resizeCanvas);
        resizeCanvas();
        
        // 监听来自Rust后端的消息
        window.addEventListener('message', function(event) {
            const data = JSON.parse(event.data);
            
            // 清空画布
            ctx.clearRect(0, 0, canvas.width, canvas.height);
            
            // 处理插件返回的数据
            if (data.type === 'text') {
                renderText(data.content, data.position, data.style);
            } else if (data.type === 'image') {
                renderImage(data.src, data.position, data.angle);
            }
        });
        
        function renderText(content, position, style) {
            ctx.font = `${style.fontSize}px ${style.fontFamily || 'Arial'}`;
            ctx.fillStyle = style.color;
            ctx.fillText(content, position.x, position.y);
        }
        
        function renderImage(src, position, angle) {
            const img = new Image();
            img.onload = function() {
                ctx.save();
                ctx.translate(position.x, position.y);
                ctx.rotate(angle * Math.PI / 180);
                ctx.drawImage(img, -img.width/2, -img.height/2);
                ctx.restore();
            };
            img.src = src;
        }
    </script>
</body>
</html>
```

### 开发步骤

#### 1. 创建插件目录
在 `plugins/` 目录下创建新文件夹，例如 `MyPlugin/`

#### 2. 实现 Python 后端
创建 `screen_hud.py` 文件，实现所有必需接口：
- 使用 `PluginState` 类管理插件状态
- 实现所有必需接口函数
- 返回 JSON 格式的数据给前端

#### 3. 创建 HTML 前端
创建 `screen_hud.html` 文件：
- 使用 `window.addEventListener('message')` 接收数据
- 实现数据渲染逻辑
- 处理不同类型的渲染需求

### 调试与测试

#### 日志配置
在 `config.toml` 中配置 `log_level = "debug"` 可以启用详细日志：

```toml
[system]
log_level = "debug"  # 可选: trace, debug, info, warn, error
```

**日志输出位置**：
- **Rust后端日志**：输出到 `logs/` 目录下的日志文件
- **前端控制台**：当 `log_level = "debug"` 时，会自动打开 `screen_hud.html` 的浏览器开发者工具控制台
  - **原因**：HUD HTML是透明窗口且事件穿透，正常情况下无法手动打开控制台

#### 调试方法
1. **Python插件调试**：
   ```python
   def plugin_process(image_data) -> str:
       print(f"[Plugin] Processing image: {len(image_data.get('data', []))} bytes")
       # 处理逻辑...
       result = {"type": "text", "content": "Debug info"}
       print(f"[Plugin] Returning: {result}")
       return json.dumps(result)
   ```

2. **HTML前端调试**：
   ```javascript
   window.addEventListener('message', function(event) {
       console.log('Received data:', event.data);
       const data = JSON.parse(event.data);
       console.log('Parsed data:', data);
       // 处理数据...
   });
   ```
   **注意**：`console.log()` 输出只有在 `log_level = "debug"` 时才能在自动打开的控制台中看到

#### 性能优化建议
- 合理设置轮询间隔
- 优化图像处理算法
- 使用 GPU 加速（如果可用）
- 避免不必要的资源占用

---

**Screen HUD** - 强大的屏幕监控与插件化扩展平台 🚀