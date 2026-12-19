const messages: Record<string, string> = {
  "Close dialog": "关闭对话框",
  "Scanned ·": "已扫描 ·",
  "Restore plugin": "恢复插件",
  "Instance settings": "插件设置",
  Add: "添加",
  "Delete this scene?": "删除当前场景？",
  "Switch scenes?": "切换场景？",
  "Review access": "检查权限",
  Plugins: "插件",
  "Open plugins folder": "打开插件目录",
  "Rescan plugins": "重新扫描插件",
  "Plugin library": "插件库",
  "Discover & install": "发现与安装",
  "Find plugin": "查找插件",
  "Find a plugin": "搜索插件",
  "Plugin scan issues": "扫描插件时遇到问题",
  "skipped · See details": "项已跳过 · 查看详情",
  Installed: "已安装",
  "Local folders": "本地目录",
  "HTML · No capture": "HTML · 无需截图",
  "Legacy · Full display": "旧版 · 全屏",
  "No capture": "无需截图",
  "Full display": "全屏",
  "Display size": "显示器尺寸",
  Region: "区域",
  Continuous: "连续",
  Manual: "手动",
  Timer: "定时",
  "No matching plugins.": "找不到匹配的插件。",
  "Clear search": "清空搜索",
  "No plugins found. Check your plugins folder and rescan.": "未找到插件，请检查插件目录并重新扫描。",
  Preferences: "宿主设置",
  Settings: "设置",
  "Local MCP access": "本地 MCP 访问",
  Scene: "场景",
  "Manage scenes": "管理场景",
  "Show all layers": "显示全部图层",
  "Hide all layers · input continues": "隐藏全部图层，输入继续",
  "Start scene": "启动场景",
  "Stop all": "全部停止",
  "Displays ·": "显示器 ·",
  "Clear filter ×": "取消筛选 ×",
  "Select a display to filter": "选择显示器来筛选",
  Instances: "场景中的插件",
  "Activity & diagnostics": "活动与诊断",
  "Activity ·": "活动 ·",
  "No instances on this display.": "此显示器上没有插件。",
  "Show all displays": "显示所有显示器",
  "Set up your first layer": "设置第一个图层",
  "Choose a plugin, preview its settings, then start it on a display.":
    "选择插件，预览设置，然后在显示器上启动。",
  "Browse plugins": "浏览插件",
  "Position layer": "移动图层",
  Position: "位置",
  "hidden ·": "已隐藏 ·",
  "Needs attention": "待处理",
  Working: "处理中",
  Ready: "就绪",
  Restore: "恢复",
  "Fix settings": "修复设置",
  "Running…": "运行中…",
  "Run once": "运行一次",
  "Show layer": "显示图层",
  "Hide layer · input continues": "隐藏图层，输入继续",
  Pause: "暂停",
  Start: "启动",
  Stop: "停止",
  "Settings for": "设置",
  Manage: "管理",
  "Layers hidden": "图层已隐藏",
  active: "个运行中",
  "with pixel access": "个读取屏幕像素",
  "No screen input": "未读取屏幕",
  "Fix the files below and rescan. Running instances keep using their loaded code.":
    "修复以下文件后重新扫描。正在运行的实例会继续使用已加载的代码。",
  "Plugin changed. Reopen the editor.": "插件已变更，请重新打开。",
  "Find or import plugin": "查找或导入插件",
  "Check the plugin locally and replay it with synthetic input to see the full traceback.":
    "在本地检查插件并用模拟输入回放，查看完整错误信息。",
  Duplicate: "复制",
  "Move up": "上移",
  "Move down": "下移",
  Remove: "移除",
  "Stop this instance and delete its settings from the scene.":
    "停止这个插件，并删除它在当前场景中的设置。",
  "Remove instance": "从场景移除",
  "skipped · needs attention": "项已跳过 · 待处理",
  "Only run trusted plugins. HTML pages run scripts. Python plugins can access files and the network.":
    "只运行可信插件。HTML 页面可以执行脚本，本地 Python 代码可访问文件和网络。",
  "Allow & start": "允许并启动",
  "Scene name": "场景名称",
  "Delete current": "删除当前场景",
  Rename: "重命名",
  "Create scene": "新建场景",
  "Running instances will stop.": "正在运行的插件将停止。",
  "All saved settings in this scene will be removed.": "将删除此场景中保存的全部设置。",
  "Your settings stay saved.": "已保存的设置会保留。",
  Continue: "继续",
  "Local programs running as your user can view display layout, instance status and event text, control approved instances and display temporary notes. Access ends when the app closes.":
    "同一用户下的本地程序可读取显示器布局、实例状态和事件文字，控制已批准的实例，并显示临时便签。关闭应用后访问结束。",
  "Disable access": "关闭访问",
  "Enable local MCP": "开启本地 MCP",
  "Export diagnostics": "导出匿名诊断",
  "Includes dimensions and counters only. Excludes pixels, names, messages and settings.":
    "仅导出尺寸和计数，不含像素、名称、消息和设置。",
  Display: "显示器",
  captures: "次截图",
  "inputs ·": "次输入 ·",
  "bytes ·": "字节 ·",
  "ms worker ·": "毫秒处理 ·",
  "ms from frame ·": "毫秒端到端 ·",
  "skipped ·": "次跳过 ·",
  expired: "次过期",
  "Last success": "上次成功",
  "s ago": "秒前",
  "Events ·": "事件 ·",
  evicted: "条已移除",
  Disconnected: "已断开",
  "· region": "· 区域",
  "· size": "· 尺寸",
  Events: "事件",
  Background: "后台",
  "No displays connected": "没有连接显示器",
  "Pixel input enabled": "屏幕像素输入已开启",
  "Missing plugin ·": "缺少插件 ·",
  "· HTML page": "· HTML 页面",
  "No Python process or screen input.": "无需 Python 进程或屏幕输入。",
  "Installed package": "已安装的包",
  "Local folder": "本地目录",
  "Full display pixels": "全屏像素",
  "Host captures the display and sends only the selected region": "宿主截取整屏，仅传递所选区域",
  "No screen pixels requested": "无需读取屏幕像素",
  "Legacy · undeclared access. May install packages or send screenshots externally.":
    "旧版插件未声明权限，可能安装依赖或对外发送截图。",
  "Network ·": "网络 ·",
  "Files ·": "文件 ·",
  "Dependencies ·": "依赖 ·",
  "No network, file access or dependencies declared": "未声明网络、文件访问或依赖",
  "Reconnect or rebind": "重新连接或重新绑定",
  "Instance name": "名称",
  Input: "输入",
  Output: "输出",
  "Free spot": "空闲位置",
  Custom: "自定义",
  "Top right": "右上",
  "Top left": "左上",
  Center: "居中",
  "Bottom right": "右下",
  "Bottom left": "左下",
  Trigger: "触发方式",
  "Interval (ms)": "间隔 (ms)",
  "Input scale (%)": "输入缩放 (%)",
  "Region · physical pixels": "区域 · 物理像素",
  "Selecting…": "选择中…",
  "Select on screen": "在屏幕上选择",
  "Plugin settings changed. Check the updated defaults before saving.":
    "插件设置已更改，请在保存前检查新默认值。",
  "Only run trusted HTML. The plugin draws its own layer.": "只运行可信 HTML。图层由插件自行绘制。",
  "Only run trusted Python code. Access declarations are not enforced.":
    "只运行可信 Python 代码。宿主不会限制本地插件的权限。",
  "Save & stop": "保存并停止",
  "Save only": "仅保存",
  "Save & start": "保存并启动",
  "Save & apply": "保存并应用",
  "Save & restart": "保存并重启",
  "Add & start": "添加并启动",
  "Drag the anchor. For tracked items this offsets the original position from the center.":
    "拖动锚点调整位置。跟踪类图层会按锚点相对中心的偏移量移动。",
  "Move on desktop": "在桌面上移动",
  Apply: "应用",
  "Plugin preview": "插件预览",
  "Run HTML preview": "运行 HTML 预览",
  Expected: "预期",
  ". This file contains": "。此文件包含",
  "An active development folder uses this ID. Move it out of plugins and rescan first.":
    "本地开发目录已使用此 ID。请先将其移出插件目录并重新扫描。",
  Version: "版本",
  "is already installed. Use Installed to add it to your scene.": "已安装。请从已安装列表添加到场景。",
  "Maximum package size is 1 MiB.": "安装包最大为 1 MiB。",
  Update: "更新",
  Install: "安装",
  "Switch version": "切换版本",
  Uninstall: "卸载",
  "Source ·": "来源 ·",
  "Local file": "本地文件",
  "Included with Screen HUD": "随 Screen HUD 提供",
  "Input ·": "输入 ·",
  "· Output ·": "· 输出 ·",
  "Installation does not run the plugin. Only start code from sources you trust. A checksum does not verify the publisher.":
    "安装不会启动插件。请仅启动来源可信的代码，校验和只能检查文件完整性。",
  "Removes both package versions. Saved scene entries and any Python environments stay on disk.":
    "将移除当前版本和备份版本。场景设置和 Python 环境仍保留在磁盘上。",
  "Your scene settings stay saved. Review the new version before starting.":
    "保留场景设置，启动前请检查新版本。",
  "Used in": "使用此插件的场景数",
  "scenes ·": "个场景 ·",
  "Stop these instances first ·": "请先停止以下插件 ·",
  Back: "返回",
  Discover: "发现",
  "Installed ·": "已安装 ·",
  "Import .hudplugin": "导入 .hudplugin",
  "to use the saved settings for this instance.": "以恢复已保存的设置。",
  "Managed packages only. Local development folders stay in the sidebar.":
    "这里仅列出已安装的包，本地开发目录在侧栏中。",
  "Included with Screen HUD · HTML pages · No Python or capture required":
    "随 Screen HUD 提供 · HTML 页面 · 无需 Python 或截图",
  "Install a plugin from Discover or import a file.": "从发现页面安装插件，或导入本地文件。",
  "No matching plugin here. Try GitHub or import its .hudplugin file.":
    "未找到匹配的插件，请尝试 GitHub 或导入 .hudplugin 文件。",
  "Active source ·": "当前来源 ·",
  "Development folder": "开发目录",
  "Switch to": "切换到",
  "Review settings": "检查设置",
  "Add to scene": "添加到场景",
  "Review version": "检查版本",
  Review: "查看详情",
  "Reset plugin defaults": "恢复插件默认值",
  "Downloading and checking package…": "正在下载并校验安装包…",
  "Checking index…": "正在检查索引…",
  "· index": "· 索引",
  "GitHub repository": "GitHub 仓库",
  Refresh: "刷新",
  Connect: "连接",
  "Search index": "搜索索引",
  "Search by name, ID or repository": "按名称、ID 或仓库搜索",
  "No matching releases.": "未找到匹配的版本。",
  Incompatible: "不兼容",
  "Runtime changed": "运行环境已变更",
  "Version conflict": "版本冲突",
  "· Installed": "· 已安装",
  "Review update": "检查更新",
  "Download & review": "下载并检查",
  Minimize: "最小化",
  "Minimize and keep layers running": "最小化并保持图层运行",
  Maximize: "最大化",
  Close: "关闭",
  "Quit Screen HUD and stop all inputs": "退出 Screen HUD 并停止所有输入",
  running: "运行中",
  starting: "启动中",
  stopped: "已停止",
  paused: "已暂停",
  error: "出错",
  failed: "失败",
  "Preparing Windows AppContainer": "正在准备 Windows AppContainer",
  "Runtime ready": "运行环境已就绪",
  "Downloading and verifying pinned wheels": "正在下载并校验依赖",
  "Downloading managed Python": "正在下载托管 Python",
  "Prepare managed Python in Settings": "首次使用需要下载组件",
  "Review after scan": "扫描完成，请重新确认后启动",
  "Desktop locked. Review input.": "桌面已锁定，请重新检查输入范围",
  "Stop packaged Python workers before runtime changes": "请先停止正在使用这些组件的插件",
  "Wheel setup failed. Check hashes, network and Python compatibility.":
    "依赖安装失败，请核对文件摘要、网络及 Python 版本兼容性",
};
export let zh =
  (localStorage.getItem("lang") ?? (navigator.language.startsWith("zh") ? "zh" : "en")) === "zh";
document.documentElement.lang = zh ? "zh-CN" : "en";
export function language(value: string) {
  zh = value === "zh";
  localStorage.setItem("lang", value);
  document.documentElement.lang = zh ? "zh-CN" : "en";
}
// Keep the original publisher name visible and searchable in both languages.
const captions = new Map([
  [
    "An editable greeting with an optional timestamp.",
    "在桌面显示一句问候，可修改文字、颜色和时间显示。",
  ],
  [
    "Mask faces in a selected area. Detection can miss faces or lag behind motion.",
    "框选画面，默认遮挡检测到的所有人脸。添加参考图后只遮挡匹配人脸，每张图限一人。可能漏检或延迟，录屏也可能没有遮罩，请勿依赖它脱敏。",
  ],
  ["Greeting", "问候语"],
  ["Text size", "文字大小"],
  ["Show timestamp", "显示时间"],
  ["Mask color", "遮挡颜色"],
  ["Extra coverage (%)", "扩大遮挡范围 (%)"],
  ["Match threshold (%)", "匹配阈值 (%)"],
  ["Fine-tune the gap, arm length, stroke and center dot.", "调整准星的颜色、间距、线条和中心点。"],
  ["A center circle for aim practice or framing a subject.", "用屏幕中心的圆环练习瞄准或辅助构图。"],
  [
    "A pair of guide lines for centering artwork or aligning windows.",
    "用横竖辅助线对齐窗口或让画面居中。",
  ],
  ["Appearance", "外观"],
  ["Dimensions", "尺寸"],
  ["Color", "颜色"],
  ["Drop shadow", "阴影"],
  ["Gap (px)", "间距（像素）"],
  ["Arm length (px)", "线长（像素）"],
  ["Radius (px)", "半径（像素）"],
  ["Center dot radius (px)", "中心点半径（像素）"],
  ["Line width (px)", "线宽（像素）"],
  ["Set to 0 to hide the dot.", "设为 0 隐藏中心点。"],
]);
export function caption(text: string) {
  return zh ? (captions.get(text) ?? text) : text;
}
export function reason(text: string) {
  if (text.startsWith("Missing plugin · "))
    return tr("Missing plugin · ") + text.slice("Missing plugin · ".length);
  if (text === "Prepare managed Python in Settings")
    return zh ? "首次使用需要下载组件" : "Download required before first use";
  if (text === "Release revoked. Update or uninstall.")
    return zh
      ? "此版本已撤回，请更新或卸载。"
      : "This release has been withdrawn. Update or uninstall it.";
  return tr(text);
}
const aliases = new Map([
  ["HelloWorld", "HelloWorld 演示"],
  ["FaceRecognition", "人脸遮挡"],
  ["Custom crosshair", "自定义准星"],
  ["Focus ring", "聚焦圆环"],
  ["Alignment guides", "对齐辅助线"],
]);
export function pluginLabel(name: string) {
  const alias = aliases.get(name);
  return zh && alias ? alias : name;
}
export function matchesPlugin(query: string, ...fields: (string | undefined)[]) {
  const haystack = fields
    .map((s) => s && s + " " + (aliases.get(s) ?? "") + " " + caption(s))
    .join(" ")
    .toLowerCase();
  return query
    .trim()
    .toLowerCase()
    .split(/\s+/)
    .every((word) => haystack.includes(word));
}
const access = new Map([
  ["none", ["无需截图", "No capture"]],
  ["geometry", ["仅屏幕尺寸", "Display size only"]],
  ["region", ["选区像素", "Selected region"]],
  ["screen", ["整屏像素", "Full display"]],
  ["events", ["事件", "Events"]],
  ["layer", ["桌面图层", "Desktop layer"]],
]);
export function accessLabel(value: string) {
  return access.get(value)?.[zh ? 0 : 1] ?? value;
}
export function tr(value: string) {
  if (!zh) return value;
  const key = value.trim();
  return Object.prototype.hasOwnProperty.call(messages, key) ? value.replace(key, messages[key]) : value;
}
