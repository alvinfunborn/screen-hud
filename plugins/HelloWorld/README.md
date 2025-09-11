# HelloWorld Plugin

> Simple text display example plugin for demonstrating Screen HUD plugin system basic functionality

---

## 📖 Use Cases

- Learn basic concepts and interfaces of plugin development
- Test if Screen HUD plugin system is working properly
- Serve as a starting point and reference template for plugin development

---

## 🚀 Core Features

- **Simple and easy to learn**: Most basic plugin example, suitable for beginners
- **Standardized interface**: Complete implementation of all standardized plugin interfaces
- **Configurable**: Supports custom text content and display position
- **Lightweight**: No external dependencies, fast startup
- **Teaching-friendly**: Clear code structure, detailed comments

---

## 🎯 Installation and Running

### Method 1: Direct Use (Recommended)

1. Ensure Screen HUD is installed and running
2. No additional configuration required, ready to use out of the box
3. Start Screen HUD, select HelloWorld plugin to begin monitoring

**Directory structure**:
```
plugins/HelloWorld/
├── screen_hud.py
├── screen_hud.html
└── README.md
```

### Environment Requirements

- **Windows 10/11** - Currently supported platform

**First startup will automatically**:
- Detect system Python; create venv if unavailable
- No external dependencies to install, ready immediately

---

## 🔧 Configuration

### Polling Interval
```python
def plugin_interval() -> int:
    return 1000  # Update every 1000ms, can be adjusted to 500-5000ms
```

### Display Content Configuration
```python
class PluginState:
    def __init__(self):
        self.position_x = 100      # Text X coordinate
        self.position_y = 100      # Text Y coordinate
        self.font_size = 24        # Font size
        self.color = "#FF0000"     # Text color (red)
        self.font_family = "Arial" # Font family
```

### Custom Configuration Examples

**Modify display text**:
```python
def plugin_process(image_data):
    state = _plugin_state
    state.message_count += 1
    
    return json.dumps({
        "type": "text",
        "content": f"Custom text ({state.message_count})",
        "position": {"x": 200, "y": 150},
        "style": {
            "fontSize": 32,
            "color": "#00FF00",
            "fontFamily": "Microsoft YaHei"
        }
    })
```

**Adjust update frequency**:
```python
def plugin_interval():
    return 500  # Change to update every 500ms
```

---

## 📊 Return Data Format

### plugin_process() Return Format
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

## 📄 Related Resources

- [Screen HUD Main Project Documentation](../README.md)

---

**HelloWorld Plugin** - Simple, easy to learn, functionally complete plugin development starting point 🚀
