# Screen HUD SDK v1

插件自己实现 HUD，Screen HUD 管理桌面窗口、显示器、锚点、实例设置、数据和生命周期。建议先从 [准星清单](https://github.com/alvinfunborn/screen-hud-plugins/blob/main/Crosshair/plugin.json) 和 [Canvas 页面](https://github.com/alvinfunborn/screen-hud-plugins/blob/main/Crosshair/screen_hud.html) 开始。

## 安装版与便携版开发

从 1.1 起，两种桌面包都带有命令行工具。打开「设置 → 开发者 → 加载本地插件」，确认后点击「打开插件目录」。在它的上一级目录（包含 `screen-hud.exe`、`sdk` 和 `plugins`）打开 PowerShell，运行 `python sdk/hud.py --help`。也可以在源码仓库根目录使用同样的命令。CLI 需要本机 Python，纯 HTML 插件的日常使用不需要 Python。

安装版只扫描安装目录内的 `plugins`。把项目复制进去或在那里开发，点击侧栏刷新。每个插件使用单独的子目录，不要将个人文件放进分发包。开始运行后，可在实例「…」查看本地检查、回放和打包命令。请自行备份开发源码，尤其是在卸载或更换安装目录之前。

## 选择运行方式

| `runtime` | 插件文件（都需要 `plugin.json`） | 适用场景 |
| --- | --- | --- |
| `html` | `screen_hud.html` | 纯显示和前端逻辑。没有 Python 工作进程、采集或宿主帧调度。使用 `input: none`、`output: layer`、`trigger: page`、`interval: 0`，三个访问列表为空 |
| `python-html` | `screen_hud.py` 和 `screen_hud.html` | Python 处理选区、识别或定时任务，`process(frame)` 返回 `screenhud.page(data)`，作者的页面展示数据。`None` 保留画面，`page(None)` 清除 |
| `python`（兼容默认值） | `screen_hud.py` | 后台事件和原有文字、矩形结果。每个 Python 实例有自己的进程，宿主提供 [screenhud](../sdk/screenhud.py) 模块 |

```powershell
python sdk/hud.py new plugins/Badge --runtime html --id studio.example.badge
python sdk/hud.py check plugins/Badge
python sdk/hud.py pack plugins/Badge --out packages
```

在设置中启用开发目录，再刷新左侧插件列表，点击 Badge 查看编辑器预览。开发目录可以不填 `id`，此时目录名就是场景引用的标识。分发前确定稳定的反向域名 ID，显示名称另用 `title`。同一个 ID 只保留一个来源。已安装包优先，本地冲突会显示在扫描问题中。测试安装包时先把开发目录移出 `plugins/` 再刷新，或关闭开发模式再导入（便携版默认也使用同一个用户数据目录）。

## 在 Screen HUD 里配置插件

把以下字段放进 `plugin.json`。键名是持久化标识，修改文案时只改 `title`。下例为三个独立设置。

```json
{
  "settings": {
    "color": {"type":"string", "format":"color", "title":"Color", "default":"#69e5bc", "order":1},
    "gap": {"type":"integer", "format":"slider", "title":"Gap (px)", "minimum":0, "maximum":24, "step":1, "default":4, "order":2},
    "shadow": {"type":"boolean", "title":"Drop shadow", "default":true, "order":3}
  }
}
```

- 每项必填 `type`、`title`、`default`。可选 `group`、`order` 和 `description`。键名限 1 至 64 个英文字母、数字、下划线或连字符。连同旧 `options` 共最多 64 项，键不可重复。
- `boolean` 生成开关。`integer` 和 `number` 生成数字框，可用 `minimum`、`maximum`、`step` 约束。`format: slider` 需要三个值齐备。步长从最小值起算，省略最小值时从 0 起算。
- `string` 生成文本框，`maxLength` 默认 256，最大 2048。可指定 `enum: ["compact","full"]` 生成下拉框，或用 `format: color` 生成 `#RRGGBB` 颜色选择器。
- 每个实例独立保存。**Reset plugin defaults** 只重置插件参数。编辑器关闭时丢弃未保存的改动。更新后兼容的键保留原值，新增或失效的键在编辑器里使用默认值，确认保存后写回。场景是明文，不要存放凭据。

![实例编辑器和实时预览](customize.png)

在自己的 HTML 里订阅初始值和后续更新，使用原生布尔值、数字和字符串。以下示例用设置画一个空心圆。

```html
<div id="ring" style="position:fixed;left:var(--hud-x);top:var(--hud-y);transform:translate(-50%,-50%);border:2px solid;border-radius:50%"></div>
<script>
ScreenHUD.onUpdate(({settings}) => {
  const ring = document.getElementById("ring");
  ring.style.borderColor = settings.color;
  ring.style.width = ring.style.height = (2 * settings.gap + 4) + "px";
  ring.style.boxShadow = settings.shadow ? "0 0 3px black" : "none";
});
</script>
```

`ScreenHUD.state` 直到第一条消息到达才有值。`x`、`y` 是百分比，预览固定居中并设置 `preview: true`。桌面还提供 `hidden`、`rect`（百分比矩形）、`width`、`height` 和 `data`。`onUpdate` 返回取消订阅函数。HTML、CSS、JS 和资源应内联，图片可用 data URL。脚本运行在 `sandbox="allow-scripts"` 的 iframe 中，SDK 页面限制外部资源和网络请求。不要依赖相对路径或 Tauri API，只预览和运行可信页面。

纯 HTML 的 **Save & apply** 在页面、目标屏和插件版本不变时更新现有页面。Python 在 `setup(settings)` 接收同一份参数，保存并重新启动时生效。混合插件还会把 `settings` 传到 HTML。用 `python sdk/hud.py new plugins/Counter --runtime python-html --id studio.example.counter` 生成完整示例。

## 分发和安装

`pack` 生成版本化的 `.hudplugin` 文件，只收录清单和运行方式要求的入口文件，最大 1 MiB。可直接分享文件，也可以发布到自己的仓库并按[公共索引流程](https://github.com/alvinfunborn/screen-hud/blob/main/docs/host-review.md)申请收录。分发无需注册、证书或密钥。发布新版本前提高 `version`（例如 `1.0.1`），保持 ID 和运行方式稳定。模型、第三方库和其他资源不会自动打包。SHA-256 用于检查内容完整性，无法验证作者身份。

接收方打开 **Discover & install → Import .hudplugin**，核对来源、访问声明及版本。安装后在 **Installed** 选 **Add to scene**。更新和切换版本前先停止该插件的所有实例。支持切换至上一个版本。卸载移除包的两个版本，保留场景和独立 Python 环境。内置发现页是随应用发布的离线目录。GitHub 索引格式、版本化 Release 和独立分仓见[宿主评审](https://github.com/alvinfunborn/screen-hud/blob/main/docs/host-review.md)。

### 可选资源和图片输入

Screen HUD 1.1 新增 API 2，供 python 和 python-html 使用。无需额外文件时继续用 API 1 即可。业务逻辑、页面、设置和依赖均由作者决定。已安装包不能直接联网，用户点击下载后由宿主准备组件。开发模式下本地代码使用当前账户的权限。

- 在 [FaceRecognition 清单](https://github.com/alvinfunborn/screen-hud-plugins/blob/v1.1.0/FaceRecognition/plugin.json) 中查看 `resources`。每个键对应 `source`（`github` 或 `github-lfs`）、`path`（owner/repo/40 位小写提交哈希/文件路径）、`bytes` 和小写 `sha256`。最多 4 项，每项 24 MiB 以内。可放字典、模板或模型。插件通过 `screenhud.resources[key]` 获取本地路径，宿主不会自动执行这些文件。
- 本地执行 `python sdk/hud.py resources <插件目录>` 下载到插件目录下的 `resources/<sha256>.<扩展名>`。开发时可以自行放入相同的文件。校验、回放和打包不会自动下载。发布包不含资源，发布前确认上游许可和可用性。
- 如需用户选图，声明 `"files": ["reference-images"]`。宿主在已安装包的设置页提供选择器。用户可提供最多 8 张 JPG 或 PNG。插件在 setup 前收到 `screenhud.reference_images`，即最长边 480 像素的 JPEG 字节列表，无原文件路径。未选择或本地回放时列表为空。图片按安装包摘要隔离，同一版本的不同场景共用。请在插件说明中写明用途和未提供图片时的行为。

### 准备 GitHub Release

桌面版 1.1 继续支持 API 1，无需修改旧清单。将下方路径和仓库替换成自己的项目。

```powershell
python sdk/hud.py check plugins/MyClock
python sdk/hud.py release plugins/MyClock --repository owner/repo --out packages
```

命令只生成本地文件。按清单版本创建 GitHub Release（标签为 `v<version>`），将生成的 `.hudplugin` 原名上传。要让用户在线发现它，把同目录下的 `.entry.json` 作为单个条目合入索引，再提交索引变更。用户也可以直接导入下载的包。

## Python 依赖

本地开发目录使用 `python sdk/hud.py env plugins/Counter` 创建或查找 `.venv`。可用打印的解释器路径执行 `-m pip install`。本地目录和旧版插件保留用户权限。API 1 和 2 的本地实例优先使用插件自身的 `.venv/Scripts/python.exe`，否则使用 `SCREENHUD_PYTHON` 指定的解释器或系统 `python`。已安装的包单独使用宿主管理的 Python。

打包的 Python 由宿主在 Windows AppContainer 中启动，不授予网络能力。先在 **设置 → 运行环境** 下载托管 CPython 3.13.13 x64。无依赖包首次启动会准备容器，其他包需点击 **准备环境**。依赖位于 `packages/envs/<digest>/3.13.13`，每项必须使用 `name==1.2.3 --hash=sha256:<64位小写十六进制摘要>`，包含传递依赖。宿主按需获取 pip 和兼容 Windows x64、CPython 3.13 的 wheel，禁止源码构建。打包前检查格式，准备时才能确认下载、平台和摘要是否匹配。可在设置中修复解释器、查看占用、清理闲置环境。

## 回放 Python 插件

在仓库根目录运行以下命令。创建命令不会覆盖已有目录。

```powershell
python sdk/hud.py new plugins/MyClock --id studio.example.clock
python sdk/hud.py check plugins/MyClock
python sdk/hud.py replay plugins/MyClock --frames 3
python sdk/hud.py replay plugins/Clock --set format=12h --frames 1
```

`check` 解析 JSON 和 Python 语法树，不导入插件。`replay` 启动真实进程并喂入合成数据，不连接桌面。仅运行可信插件。插件仍可自行联网、安装依赖和访问文件。调试输出走 stderr，桌面应用默认丢弃这些输出，回放时可在终端查看。使用真实 BGRA 文件时按参数顺序重放，每帧恰好 `width × height × 4` 字节，无行填充，自上而下。

```powershell
python sdk/hud.py replay plugins/InspectPoint --width 320 --height 180 --bgra first.bgra second.bgra
```

回放先等待插件初始化，再逐帧收发。用可重复的 `--set key=value` 覆盖清单中声明的选项，布尔值写 true 或 false，数字按 JSON 解析。未指定的设置使用 default，旧 options 使用第一项。此操作不修改场景和插件文件。默认总时限 30 秒，包含初始化、处理和退出。可用 `--timeout 120` 调整。Windows 超时后会尝试终止回放进程及其子进程。

插件库支持打开开发目录，重扫后若出现 **See details**，可按插件名查看缺失文件、清单语法或字段问题。清单支持 UTF-8 和带 BOM 的 UTF-8。`check` 还会检查 Python 入口能否接受宿主传入的参数。启动或处理异常时，宿主仅显示异常类型和可定位的入口文件行号。需要详细堆栈时，请在本地终端重放可信插件。

在控制台点击插件库的刷新图标，新建实例，审核输入与去向后启动。修改代码后停止再启动，暂停可能保留工作进程。已保存的场景不会随插件代码自动迁移。

在开发模式下，可以在运行中实例的更多菜单勾选「热重载此实例」。它只适用于本地可信的 API 1 或 2 插件。保存入口文件后会重新启动该实例，内存状态会重置。清单变动需重新扫描并审核。停止后再次运行需重新勾选。已安装的包不参与热重载。

`python sdk/hud.py replay plugins/MyClock --frames 50 --profile` 向标准错误输出回放的 p50、p95 和 p99 往返耗时，标准输出保留逐帧结果。该耗时不包含桌面采集和合成。

## Python 清单示例

```json
{
  "api": 1,
  "version": "1.0.0",
  "description": "Read a selected pixel",
  "input": "region",
  "trigger": "manual",
  "interval": 1000,
  "output": "layer",
  "network": [],
  "files": [],
  "dependencies": [],
  "options": { "style": ["hex", "decimal"] }
}
```

| 属性 | 取值与行为 |
| --- | --- |
| input | `none` 不读像素，尺寸为 0。`geometry` 只读显示器尺寸。`screen` 读整屏。`region` 由宿主截屏后裁剪，只交付选区 |
| trigger | `timer` 按间隔运行，繁忙时跳过到期任务。`live` 尽快处理新画面，受间隔和实际吞吐限制。`manual` 等待 Run once |
| interval | 毫秒，最小运行间隔 8，最大 86400000。定时器至少填 8。实例可覆盖默认节奏 |
| output | `layer` 允许图层和事件，`events` 仅允许事件，`none` 不消费结果 |
| network / files / dependencies | 分别列出网络目的地、文件用途和依赖安装要求。声明用于知情选择。安装包不会因声明而获得网络或文件权限，依赖准备需在设置中确认 |
| options | 可省略。键对应配置名，值为非空的字符串选项列表，第一项为默认值。不要在这里放密钥 |

## Python 入口

```python
from screenhud import event, result, text


def setup(settings):
    global style
    style = settings["style"]


def process(frame):
    rgb = frame.rgb(frame.width // 2, frame.height // 2)
    label = "#%02X%02X%02X" % rgb if style == "hex" else str(rgb)
    return result(text(label), events=[event(frame.sequence, label)], ttl_ms=5000)


def cleanup():
    pass
```

只有同步函数 `process(frame)` 必需。`setup(settings)` 与 `cleanup()` 可选。每个实例的工作进程一次处理一个输入。仅本地开发模式可直接联网调用外部模型，自己设置网络超时并处理错误。宿主准备超时 180 秒，单次处理超时 45 秒。正常停止通过输入管道 EOF 请求清理，约 450 ms 后回收仍未退出的进程。崩溃、强制终止和应用关闭时不能依赖清理回调。

| Frame 字段 | 含义 |
| --- | --- |
| sequence | 宿主递增序号，共用同次采集的实例收到同一序号，允许跳号 |
| timestamp_ms | 本次宿主启动后的单调时间，图像输入采用取得画面时刻的近似值。非墙上时间 |
| session / geometry | 当前运行会话与显示器布局版本，暂停恢复可能改变会话 |
| width / height / data | 实际交付尺寸与只读 BGRA bytes。无像素时 data 是空字节串 |
| source / region | 来源显示器键和缩放前物理矩形 `{x,y,width,height}`，无对应输入时为 `None` |
| rgb(x,y) | 使用交付图像坐标读取 RGB 元组 |

### 绘制和事件

- `result(text("提示"))` 使用布局编辑器的百分比锚点。传入 `text("提示", x, y)` 或 `box(x, y, width, height)` 时坐标相对交付图像。宿主映射回选区并转换 DPI。跨屏时显式坐标按整个目标屏的比例映射，独立的译文建议不传坐标。锚点偏离中心时也会平移跟踪图形。
- 每次返回 `result(...)` 替换本实例图层。`result()` 清空，返回 `None` 保留上次结果。只发事件且要保留图层时返回 `{"events": [event(key, message)]}`。每次最多 4096 个图元、64 个事件，单条响应 JSON 最多 1 MiB。
- `ttl_ms` 从输入时间算起。`version` 是可选非负递增内容版本，较旧结果将被丢弃。事件键在当前会话最近 256 个键中去重，宿主保留最近 100 条事件并统计淘汰数。事件文本可能出现在控制台和已启用的 MCP 中。
- 插件应只依赖当前实例内存。空闲暂停可保留进程，处理中的暂停会终止旧进程。重新启动必须能从干净状态恢复。优先按 `frame.session` 清理对时间连续性敏感的缓存。

### 旧插件

没有 `plugin.json` 时，宿主识别同目录的 `screen_hud.py` 和 `screen_hud.html`，按需调用 `plugin_init()`、`plugin_ready()`、`plugin_interval()`、`plugin_process(image_data)`、`plugin_cleanup()`。处理入口收到 `width`、`height`、`data`，返回 JSON 字符串或可序列化对象。每个实例运行独立进程。HTML 在本屏的独立沙箱 iframe 中接收已解析的值，优先调用 `window.__SCREEN_HUD_DELIVER(value)`，否则派发 `message`。可实现 `window.setConfig({scaleFactor})` 处理 DPI。旧页面建议内联资源，不依赖 Tauri 权限或相对路径。动态 `plugin_info()` 不再用于扫描。

## MCP 接入

`mcp-server/server.py` 提供可选的 stdio 工具。需要安装 uv，首次启动会解析并下载 Python MCP 依赖。按 MCP 客户端的配置方式设置程序为 `uv`，参数为 `run` 和脚本绝对路径。以下为 Codex 客户端的配置示例，路径按本机调整。

```toml
[mcp_servers.screen_hud]
command = "uv"
args = ["run", "C:/path/to/ScreenHUD/mcp-server/server.py"]
```

在主窗口点击 MCP disabled 后启用。通道通过当前用户本地目录中的短期文件交换请求，不开启网络监听。知道该目录且能读写的本地程序也能使用它。只有需要时才开启。会话结束需再次启用。

| 工具 | 行为 |
| --- | --- |
| `status()` | 返回显示器键、实例 ID、授权、计数和最近事件，不返回画面 |
| `control(instance_id, action)` | 接受 `start`、`pause`、`stop`、`trigger`、`hide`、`show`。需要本次会话内从界面批准，停止后撤销 |
| `annotate(display_key, text, x, y, ttl_ms)` | 在指定屏幕临时显示一条纯文本，坐标为百分比，最多 60 秒，下一条替换上一条 |

桥接不允许安装插件、修改场景、自动批准或读取原始像素。脚手架和离线测试由 [仓库 Skill](../.agents/skills/screen-hud/SKILL.md) 配合本地 CLI 完成。
