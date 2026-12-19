# Windows 宿主验证记录 · 0.2.0

所有原生测试均使用临时场景目录。运行前关闭其他 Screen HUD 实例，确保本机端口 1420 可用。测试对已有插件做回归，未增加示例。

| 验证入口 | 覆盖范围 |
| --- | --- |
| npm run test:ui | Edge 及模拟宿主，场景、安装、预览、设置、窄窗口、慢扫描时首次点击全部停止 |
| python tests/sdk_smoke.py | SDK 清单、打包、回放、错误和超时 |
| cargo test --manifest-path src-tauri/Cargo.toml --locked --lib | Rust 控制逻辑、工作进程、前台与显示器状态、损坏记录保留、撤回、宿主更新资产 |
| python tests/native_smoke.py | WebView2、双屏、手动 8×8、快捷键、选择器、真实 HTML 首帧响应、设置热更新、卸载及 MCP |
| python tests/windows_focus.py | 受控普通窗口与无边框窗口的前台进入、退出、再次启动及全部停止。若 Windows 阻止自动激活，在 30 秒内点击测试窗口 |

执行原生测试前先 npm run build 和 cargo build --manifest-path src-tauri/Cargo.toml --locked。设置 SCREENHUD_TEST_ONLINE=1 测试公开索引、Release 下载和宿主版本检查，SCREENHUD_TEST_RUNTIME=1 验证托管 Python 下载。已准备托管运行时的独立 SCREENHUD_HOME 可在 Rust 命令后附加 -- --include-ignored，额外检查打包 Python 进程的 AppContainer 令牌。

## 本机结果

- 默认未启用本地目录。联网获取 3 条公开索引记录。安装并启动现有 HTML 包后收到页面回执，修改设置保持会话，屏幕输入计数没有增加。首帧回执仅代表页面响应。
- 手动 DXGI 读取 8×8，交付 256 字节。前台切出两次，后台计数分别保持在 4 和 8，图层和输入均清空，停止后未再次启动。测试窗口大小为 420×160。
- CPython 3.13.13 下载、展开及缓存合计约 30.7 MiB。复用 Clock 入口，验证未确认 Python 权限时拒绝安装、确认后准备容器、修复解释器后环境标记失效、重新启动、卸载及清理容器。该用例只有标准库，第三方 wheel 仍需逐包验证。实际占用随依赖变化。开发目录不受安装包容器限制。
- 索引校验器检查了现有 3 个线上资产，索引内容不变的检查以及由旧格式迁移的检查均通过。

## 兼容性边界

[Windows 图形后端、并发采集及游戏启动实测](windows-compatibility.md)记录了发布后的验证。下表列出仍需扩展的场景。

| 组合 | 仍需验证 |
| --- | --- |
| DX11、DX12、Vulkan、独占全屏、HDR、VRR | 分别验证图层可见性、颜色、切出恢复、帧时间、CPU 与 GPU 占用，做无宿主和开启宿主的对照 |
| OBS、Teams、Zoom、Discord、远程桌面 | 比较游戏、窗口和桌面捕获，检查接收端是否包含图层 |
| 多显卡、旋转屏幕、混合 DPI | 热拔插、休眠与唤醒，检查受影响输入能否及时停止 |
| 商业游戏和反作弊 | 逐款核对规则和运行条件。受控窗口通过不能证明游戏兼容性或获得厂商许可 |
| 干净 Windows、离线和代理环境 | 全新安装、升级、卸载、WebView2 缺失与依赖修复 |

[用户操作和故障处理](windows.md)
