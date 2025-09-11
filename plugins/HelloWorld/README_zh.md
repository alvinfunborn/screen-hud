# HelloWorld 插件

> 简单的文本显示示例插件，用于演示 Screen HUD 插件系统的基本功能

---

## 📖 需求场景

- 学习插件开发的基本概念和接口
- 测试 Screen HUD 插件系统是否正常工作
- 作为插件开发的起点和参考模板

---

## 🚀 核心特性

- **简单易学**：最基础的插件示例，适合初学者
- **标准化接口**：完整实现所有标准化插件接口
- **可配置**：支持自定义文本内容和显示位置
- **轻量级**：无外部依赖，启动快速
- **教学友好**：代码结构清晰，注释详细

---

## 🎯 安装与运行

### 方式一：直接使用（推荐）

1. 确保 Screen HUD 已安装并运行
2. 无需额外配置，开箱即用
3. 启动 Screen HUD，选择 HelloWorld 插件开始监控

**目录结构**：
```
plugins/HelloWorld/
├── screen_hud.py
├── screen_hud.html
└── README.md
```

### 环境要求

- **Windows 10/11** - 当前支持平台

**首启会自动**：
- 检测系统 Python；若不可用则创建 venv
- 无需安装外部依赖，立即准备就绪

---

## 🔧 配置说明

### 轮询间隔
```python
def plugin_interval() -> int:
    return 1000  # 1000ms 更新一次，可调整为 500-5000ms
```

### 显示内容配置
```python
class PluginState:
    def __init__(self):
        self.position_x = 100      # 文本X坐标
        self.position_y = 100      # 文本Y坐标
        self.font_size = 24        # 字体大小
        self.color = "#FF0000"     # 文本颜色（红色）
        self.font_family = "Arial" # 字体族
```

### 自定义配置示例

**修改显示文本**：
```python
def plugin_process(image_data):
    state = _plugin_state
    state.message_count += 1
    
    return json.dumps({
        "type": "text",
        "content": f"自定义文本 ({state.message_count})",
        "position": {"x": 200, "y": 150},
        "style": {
            "fontSize": 32,
            "color": "#00FF00",
            "fontFamily": "Microsoft YaHei"
        }
    })
```

**调整更新频率**：
```python
def plugin_interval():
    return 500  # 改为500ms更新一次
```

---

## 📊 返回数据格式

### plugin_process() 返回格式
```json
{
  "type": "text",
  "content": "Hello World!",
  "position": {
    "x": 100,
    "y": 100
  },
  "style": {
    "fontSize": 24,
    "color": "#FF0000",
    "fontFamily": "Arial"
  }
}
```

---

## 📄 相关资源

- [Screen HUD 主项目文档](../README.md)
