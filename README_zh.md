# Screen HUD

[English](README.md) · [SDK 与 MCP](docs/sdk.md) · [宿主设计](docs/host-design.md) · [插件场景](docs/plugin-scenarios.md)

Windows 桌面增强工具。把需要的插件添加到场景，每个实例独立设置输入、输出和运行节奏。主屏可以同时显示时钟和视觉标记，副屏可以只接收结果。没有像素订阅时不截屏。

![双屏控制台，演示数据](docs/control-panel.png)

## 下载 1.0

从 [GitHub Releases](https://github.com/alvinfunborn/screen-hud/releases/latest) 获取免费的 Windows x64 [安装包](https://github.com/alvinfunborn/screen-hud/releases/download/v1.0.0/screen-hud_1.0.0_x64-setup.exe) 或 [便携版](https://github.com/alvinfunborn/screen-hud/releases/download/v1.0.0/ScreenHUD-1.0.0-windows-x64.zip)。宿主采用 [MIT 许可](LICENSE)，允许商用、修改和再分发，请保留版权和许可声明。第三方插件各自授权。

想让不同应用使用各自的 HUD，在「管理场景」为场景绑定应用，审核并开启自动切换。切出时会停止该场景。可在「移动图层」中拖动定位、缩放并调整前后顺序。游戏建议使用无边框全屏。[全屏与录制实测](docs/windows-compatibility.md)

## 第一次运行

使用 Windows 10/11 x64 和 WebView2。便携包解压后运行 `screen-hud.exe`，也可以使用当前用户安装包。HTML 插件无需 Python。打包的 Python 插件可按需在设置里下载托管解释器。默认不加载开发目录。[桌面使用指南](docs/windows.md) · [历史版本](https://github.com/alvinfunborn/screen-hud/releases)

**第一次试用**　打开 **发现与安装 → Custom crosshair → 查看详情 → 安装 → 添加到场景**。拖动滑杆、调色或关闭阴影，预览会随之变化。点 **添加并启动** 显示到桌面。实例右侧滑杆按钮可重新打开设置，**保存并应用** 应用修改。关闭对话框会放弃本次编辑。

![插件设置与预览，演示数据](docs/customize.png)

插件库包含准星、聚焦圆环和对齐线三个可离线安装的 HTML 插件。安装其他作者分享的文件，选择 **导入 .hudplugin**，核对来源、版本和权限。更新前先停止相应实例，导入同 ID 的更高版本。在 **已安装** 内可切换到上一版或卸载，场景配置保留。校验和无法证明作者身份，只运行可信的代码。

**开发插件**　使用 `python sdk/hud.py new plugins/Badge --runtime html --id studio.example.badge` 生成可运行的 HTML 和设置清单。通过 `python sdk/hud.py pack plugins/Badge` 生成可分享的文件。详见 [SDK](docs/sdk.md)。

在 **发现与安装 → GitHub → 连接** 获取[公共索引](https://github.com/alvinfunborn/screen-hud-registry)和撤回记录。选择 **下载并检查** 可查看发布仓库和版本，然后决定是否安装。也可从[发布仓](https://github.com/alvinfunborn/screen-hud-plugins/releases)下载文件。详见[宿主评审和三仓状态](docs/host-review.md)。

## 更多桌面操作

左下角 **设置** 可切换中英文并按需启用快捷键。`Ctrl+Alt+H` 隐藏或显示全部图层，`Ctrl+Alt+N` 切换到下一场景并停止当前输入，`Ctrl+Alt+X` 全部停止。选中运行中图层左侧的定位按钮，点 **在桌面上移动**，拖动到目标位置后松开。右键或 Esc 可取消。**活动与诊断** 支持导出不含图像、事件内容、实例名和设置的计数报告。

1. 选择已安装的图层，指定输出屏幕，再点 **添加并启动**。绑定前台程序后，切走会停止该实例，切回会重新启动。同一程序的其他窗口也会触发。
2. 屏幕输入尽量只选需要的区域。选区使用桌面坐标，可能包含遮挡窗口。托盘红点表示屏幕输入已启用。全部停止也会关闭 MCP。
3. 点击显示器过滤关联实例。点实例右侧的 **…** 复制、编辑、移动图层或删除。**Position layer** 可拖动锚点，Esc 放弃修改。列表上方的图层显示在前。
4. 隐藏只改变可见性。暂停撤销输入并清屏，空闲实例可以保留进程。停止释放实例并撤销授权。**Stop all** 停止当前场景，保留设置。
5. 顶部场景菜单可创建、改名和删除场景。切换场景会停止上一组实例。**Start scene** 审核后启动当前场景。布局变化会暂停受影响的实例，检查位置后重新绑定。

最小化后可以从系统托盘重新打开主窗口或停止所有输入和图层。关闭主窗口会退出。缺失的插件点 **Restore** 恢复，失效的设置或显示器绑定点 **Fix settings**。启动场景时可跳过暂时不可用的实例。

保存时保留上一份有效配置 `scenes.bak`。损坏文件在下一次保存前会另存为 `scenes.damaged-*.json`。场景保存在 `%LOCALAPPDATA%\ScreenHUD\scenes.json`。重新打开应用保留配置，不会自动运行插件。可用环境变量 `SCREENHUD_HOME` 单独指定目录。插件库支持按名称或描述搜索。文件夹按钮可打开插件目录，刷新按钮重新扫描。跳过的插件可在 **See details** 查看原因。修改插件后重新扫描并重启对应实例。点击 **Activity** 查看处理延迟、采集次数和最近事件。

## 插件

| 插件 | 用途 |
| --- | --- |
| [Clock](plugins/Clock/screen_hud.py) | 12/24 小时时钟，不需要像素 |
| [ColorAlert](plugins/ColorAlert/screen_hud.py) | 检查选区中心点明暗变化，发控制台事件 |
| [InspectPoint](plugins/InspectPoint/screen_hud.py) | 手动取色，短时显示十六进制颜色 |
| [RegionProbe](plugins/RegionProbe/screen_hud.py) | 在选区采样并标出最亮的点 |
| [HelloWorld](plugins/HelloWorld/README_zh.md) | 旧版 Python + HTML 消息示例 |
| [FaceMask](plugins/FaceMask/README_zh.md) | 使用 OpenCV 4.x 检测并遮罩人脸。已有 OpenCV 5 的环境请另选安装了 `opencv-python-headless>=4.8,<5`、NumPy 和 Pillow 的解释器 |
| [FaceRecognition](plugins/FaceRecognition/README_zh.md) | 基于 InsightFace 的识别和跟踪，依赖模型和本地人脸库 |

只运行可信插件。发现插件时只读文件，启动时才导入 Python。安装包中的 Python 进程运行在 Windows AppContainer 中，不授予网络能力。本地开发目录和旧版 Python 仍可访问当前用户的文件和网络。权限声明由插件作者提供。旧插件可能安装依赖或向远端发送画面。宿主合并同屏读取区域，再为每个订阅者裁剪。桌面图层默认尝试从捕获中排除，本机可见的遮罩不保证出现在录屏和共享画面中。

MCP 默认关闭。启用后同一用户下的本地程序可读取状态与事件、控制已批准的实例、显示短时标注。[接入方法和权限](docs/sdk.md#mcp-接入)

## 开发与验证

安装 Node.js、Rust MSVC 工具链和 Visual Studio C++ 构建工具。开发时在仓库根目录执行。

```powershell
npm ci
npm run tauri dev
```

在设置中开启开发目录后，本地插件使用插件自有虚拟环境或开发机 Python，可通过 `SCREENHUD_PYTHON` 指定解释器。已安装的包使用独立的 CPython 3.13.13 x64 和按包隔离的依赖。[插件协议、离线回放与旧版兼容](docs/sdk.md)

```powershell
npm run test:ui
python tests/sdk_smoke.py
cargo test --manifest-path src-tauri/Cargo.toml --locked --lib
npm run tauri build -- --no-bundle
```

前端测试使用本机 Edge 和模拟显示器。Rust 测试使用合成帧、真实 Python 子进程和模拟图层。原生联调另需 uv，关闭正在运行的 Screen HUD，确保 1420 端口空闲，执行以下命令。测试使用临时场景目录，短暂显示两个时钟，执行一次 8×8 选区采集并验证 MCP。不会保存截图。

```powershell
npm run build
cargo build --manifest-path src-tauri/Cargo.toml --locked
python tests/native_smoke.py
```

执行 `npm run tauri build` 生成当前用户安装包，再用 `python sdk/portable.py` 生成便携 ZIP。归档只包含可执行文件和使用指南，离线目录已嵌入宿主。请勿把整个源码目录作为桌面版发布。

可选的 `config.toml` 示例

```toml
[monitoring]
interval = 16
capture_scale = 1.0

[system]
log_level = "info"
```

`capture_scale` 设置新增实例的默认输入缩放，范围 0.1 到 1。`interval` 是旧插件没有提供轮询间隔时的后备值，单位毫秒。
