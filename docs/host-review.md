# Screen HUD 桌面宿主与分发

## 获取插件

在 **发现与安装 → GitHub** 里点击 **连接**。默认连接 [官方索引](https://github.com/alvinfunborn/screen-hud-registry)。搜索插件，选择 **下载并检查**，核对版本、来源、签名、访问声明后安装。在 **已安装** 里添加到场景，选择目标屏幕并启动。用户也可以使用离线目录或导入 `.hudplugin`。安装后不会自动运行。

升级前要先停止该插件的全部实例。更新保留场景里的实例设置，设置不兼容时需要重新检查。每个插件保留一个可切回的版本。卸载保留场景和 Python 环境。缺失插件可以按 ID 恢复。

## 三个仓库

| 仓库 | 职责 | 如何变更 |
| --- | --- | --- |
| [screen-hud](https://github.com/alvinfunborn/screen-hud) | Windows 宿主、SDK、协议、验证工具和离线快照 | 常规代码评审。内置快照和在线索引独立更新 |
| [screen-hud-plugins](https://github.com/alvinfunborn/screen-hud-plugins) | 官方发布的插件源码和[签名资产](https://github.com/alvinfunborn/screen-hud-plugins/releases/tag/v1.0.0) | 默认分支要求人工审核。第三方可使用自己的公开发布仓 |
| [screen-hud-registry](https://github.com/alvinfunborn/screen-hud-registry) | 版本、发布仓、公钥、摘要及撤回记录 | 默认分支要求人工审核和 validate 检查。工作流用基准分支的校验程序读取变更包，不执行包内代码 |

两个分发仓的 main 要求一次批准，禁止强推和删除，管理员保留绕过权限。开发机可运行 `python distribution/prepare.py` 检查离线快照并克隆缺失的仓库到 `.local-repos`。已有工作区只检查远端和状态。加 `--fetch` 更新远端引用，加 `--check-only` 仅检查快照。需要 Git、Python 和 Node.js。

## 发布与撤回

1. 作者在自己的仓库维护稳定的反向域名 ID。使用 [SDK](sdk.md) 的 check、replay 和 pack，核对入口文件、权限与依赖。官方保留 `org.screenhud.*`。更新沿用同一运行方式、发布仓及公钥，并递增三段式版本。
2. Windows 作者首次运行 `node distribution/sign.cjs init` 生成独立发布密钥。已初始化的机器使用 `node distribution/sign.cjs public` 查看公钥。私钥由当前用户的 DPAPI 保护，不能上传。签名设备失效将影响后续更新，应单独规划密钥备份和轮换。
3. 执行 `node distribution/sign.cjs package <文件路径>` 签署已审核的包。将文件作为 Release 的资产上传，标签使用 `vX.Y.Z`，资产名使用 `<id>-X.Y.Z.hudplugin`。一个标签可以有多个资产。包内 SHA-256 对应原始 UTF-8 payload。
4. 作者向索引仓提交源码、版本、运行方式、权限说明、发布仓、公钥和摘要。维护者复核作者与内容，更新 `index.json` 和 `sequence`，在受信设备上使用宿主仓的 `node distribution/sign.cjs index <索引路径>` 生成相邻的 `index.json.sig`。保持 LF 换行。签名后在索引仓执行 `python verify.py --download`，将两份文件一起送审。
5. 撤回时从有效条目移除对应版本，把摘要追加到 `revoked`，递增序号并重新签名。客户端连接官方索引时检查签名和序号，阻止旧索引覆盖新记录。已撤回版本会停用，无法重新安装、回退或预览。离线客户端需再次连接才能收到新撤回记录。

官方索引使用内置 Ed25519 公钥。自定义索引由用户自行决定是否信任，下载时按索引列出的公钥核验包。已签名的安装包拒绝更换发布者的更新。文件导入允许非官方 ID 的未签名包，界面会提示。签名不能证明代码本身安全。

## 宿主评审与剩余风险

| 问题 | 当前处理 |
| --- | --- |
| 分发时误收个人数据 | 便携包只按白名单生成。个人素材和缓存不再纳入新版本，既有 Git 历史需要单独处理 |
| 插件目录同名覆盖与代码变更 | 安装包优先并报告冲突。重新启动时比对本地入口，改动后需要重新扫描和批准。无法覆盖任意外部依赖的变化 |
| 场景或索引损坏 | 场景有备份和恢复提示。索引验签失败时暂停安装包，仍可进入主窗口重新连接官方仓库 |
| 误触发或无法迅速停止 | 启动前预检，切换场景后等待确认。托盘、快捷键和主窗口都可停止全部。隐藏只影响显示 |
| Python 权限和依赖 | 安装包通过 Windows AppContainer 运行，不授予网络能力。依赖由用户确认后按摘要安装 wheel。本地开发目录和旧版 Python 仍有用户权限。只运行可信代码 |
| 控制台资源开销 | 状态未变时使用增量快照，窗口隐藏后暂停轮询。双屏短时测试见[验证记录](validation.md)，长期满载和不同显卡仍需实测 |

桌面分发不依赖 Steam。Steam Workshop 尚未接入。
