"""
HelloWorld Plugin - Demo Plugin

This is a demo plugin that demonstrates the basic usage of the Screen HUD plugin system.
It is suitable as a reference template for third-party developers to develop plugins.

Plugin features:
- Output current timestamp
- Demonstrate basic plugin interface implementation
- Show data return format
"""

"""
HelloWorld Plugin - 示例插件

这是一个简单的示例插件，展示了Screen HUD插件系统的基本用法。
适合作为第三方开发者开发插件的参考模板。

插件功能：
- 输出当前时间戳
- 演示基本的插件接口实现
- 展示数据返回格式
"""

import json
import time
from typing import Dict, Any

# ============================================================================
# 插件状态管理
# ============================================================================

class PluginState:
    """Plugin state management class"""
    """插件状态管理类"""
    def __init__(self):
        self.ready = False
        self.last_timestamp = 0
        self.process_count = 0
    
    def mark_ready(self):
        """Mark plugin as ready"""
        """标记插件为就绪状态"""
        self.ready = True
    
    def update_timestamp(self):
        """Update last timestamp"""
        """更新最后时间戳"""
        self.last_timestamp = int(time.time() * 1000)
    
    def increment_process_count(self):
        """Increment process count"""
        """增加处理计数"""
        self.process_count += 1

# 全局插件状态实例
_plugin_state = PluginState()

# ============================================================================
# 标准化插件接口
# ============================================================================

def plugin_init() -> bool:
    """Plugin initialization
    
    After the plugin is loaded, it is used to initialize the resources required by the plugin.
    
    Returns:
        bool: Whether the initialization is successful
    """
    """插件初始化
    
    在插件加载时调用，用于初始化插件所需的资源。
    
    Returns:
        bool: 初始化是否成功
    """
    try:
        # init here
        # - load config file
        # - initialize model
        # - connect database etc.
        # 这里可以添加初始化逻辑，比如：
        # - 加载配置文件
        # - 初始化模型
        # - 连接数据库等
        
        _plugin_state.mark_ready()
        print("[HelloWorld] Plugin initialized successfully")
        return True
        
    except Exception as e:
        print(f"[HelloWorld] Plugin initialization failed: {e}")
        return False


def plugin_ready() -> bool:
    """Check if the plugin is ready
    
    Returns:
        bool: Whether the plugin is ready
    """
    """检查插件是否就绪
    
    Returns:
        bool: 插件是否就绪
    """
    return _plugin_state.ready


def plugin_interval() -> int:
    """The interval of the plugin to process the screenshot
    
    Returns:
        int: The interval of the plugin to process the screenshot
    """
    """获取插件轮询间隔
    
    返回插件处理截图的间隔时间（毫秒）。
    0表示实时处理，>0表示定时处理。
    
    Returns:
        int: 轮询间隔（毫秒）
    """
    return 3000  # 3秒间隔，适合演示


def plugin_process(image_data: Dict[str, Any]) -> str:
    """Process the screenshot data
    
    This is the core processing function that receives screenshot data and returns the processing result.
    
    Args:
        image_data: The screenshot data dictionary, containing:
            - width: The width of the image
            - height: The height of the image
            - data: The image data (bytes)
    
    Returns:
        str: The JSON string containing the processing result
    """
    """处理截图数据
    
    这是插件的核心处理函数，接收截图数据并返回处理结果。
    
    Args:
        image_data: 截图数据字典，包含：
            - width: 图像宽度
            - height: 图像高度  
            - data: 图像数据（bytes）
    
    Returns:
        str: JSON字符串，包含处理结果
    """
    try:
        # 更新状态
        _plugin_state.update_timestamp()
        _plugin_state.increment_process_count()
        
        # 构建返回数据
        result = {
            "timestamp": _plugin_state.last_timestamp,
            "process_count": _plugin_state.process_count,
            "image_size": f"{image_data.get('width', 0)}x{image_data.get('height', 0)}",
            "message": "Hello from HelloWorld plugin!"
        }
        
        return json.dumps(result)
        
    except Exception as e:
        print(f"[HelloWorld] Process error: {e}")
        return json.dumps({"error": str(e)})


def plugin_cleanup() -> bool:
    """Plugin cleanup
    
    This function is called when the plugin is unloaded to clean up the resources.
    
    Returns:
        bool: Whether the cleanup is successful
    """
    """插件清理
    
    在插件卸载时调用，用于清理资源。
    
    Returns:
        bool: 清理是否成功
    """
    try:
        # cleanup here
        # - close file handle
        # - release memory
        # - disconnect database etc.
        # 这里可以添加清理逻辑，比如：
        # - 关闭文件句柄
        # - 释放内存
        # - 断开连接等
        
        print(f"[HelloWorld] Plugin cleanup completed. Total processed: {_plugin_state.process_count}")
        return True
        
    except Exception as e:
        print(f"[HelloWorld] Plugin cleanup failed: {e}")
        return False


def plugin_info() -> str:
    """Get plugin full information (configuration + state)
    
    Returns:
        str: The JSON string containing the plugin full information
    """
    """获取插件完整信息（配置+状态）
    
    Returns:
        str: 插件完整信息的JSON字符串
    """
    info = {
        "name": "HelloWorld",
        "version": "1.0.0",
        "description": "Demo Plugin - Example Plugin for demonstrating plugin interfaces and basic functions",
        "author": "Screen HUD Team",
        "features": [
            "Print timestamp",
            "Simple example",
            "Basic interface demonstration"
        ],
        "interval": 3000,
        "category": "example",
        "tags": ["demo", "example", "tutorial"],
        "ready": _plugin_state.ready,
        "last_timestamp": _plugin_state.last_timestamp,
        "process_count": _plugin_state.process_count,
        "uptime": _plugin_state.last_timestamp - (_plugin_state.last_timestamp % 1000) if _plugin_state.last_timestamp > 0 else 0,
        "last_activity": "Processing screenshot data" if _plugin_state.process_count > 0 else "Waiting for processing",
        "performance": {
            "avg_processing_time": "N/A",
            "memory_usage": "N/A"
        }
    }
    return json.dumps(info, ensure_ascii=False, indent=2)
