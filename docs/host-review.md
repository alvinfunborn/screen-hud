# Screen HUD 分发与维护

## 获取与分享

打开「发现与安装」即可使用内置离线目录，导入 .hudplugin，或在 GitHub 页连接公共或自建索引。安装前核对来源、版本、运行方式和输入权限。下载的包可以直接分享，加入公共索引完全自愿。宿主和插件均无需证书、密钥或签名。SHA-256 用于发现内容不一致，不能证明作者身份。

| 仓库 | 维护范围 |
| --- | --- |
| [screen-hud](https://github.com/alvinfunborn/screen-hud) | 桌面宿主、SDK、测试和离线快照 |
| [screen-hud-plugins](https://github.com/alvinfunborn/screen-hud-plugins) | 独立的插件源码与 [Release 附件](https://github.com/alvinfunborn/screen-hud-plugins/releases) |
| [screen-hud-registry](https://github.com/alvinfunborn/screen-hud-registry) | 公共索引、增量校验、人工审核和撤回记录 |

## 作者发布

1. 用 python sdk/hud.py check <目录> 检查现有插件。按 [SDK](sdk.md) 验证运行方式和权限，再执行 python sdk/hud.py pack <目录> --out packages。
2. 直接交付生成的文件即可。需要在线发现时，把 <id>-X.Y.Z.hudplugin 上传到自己公开仓库的 vX.Y.Z Release。
3. 向公共索引提交 PR 或维护自己的 index.json。条目包含 id、title、version、api、runtime、repository 和 sha256。摘要取 pack 输出的 payload 摘要。更新沿用 ID、运行方式和仓库，并提高版本号。
4. 只有索引内容有变化时才递增 sequence。撤回时移除对应条目，将摘要追加到 revoked。官方撤回记录在手动连接时同步，也能选择启动及定期同步。离线期间无法获知新增撤回。
5. 校验器只解析数据，检查格式、摘要与版本。公共目录的维护者还需人工复核来源、权限和变更。旧包的附加证明字段仅用于格式兼容，客户端忽略这些字段。

## 宿主交付

执行 python distribution/prepare.py --check-only 和 python distribution/audit.py 检查离线资产及待提交的文件名。文件名检查无法发现所有隐私内容，需另行复核差异。不要分发整个开发目录。使用 npm run tauri build 生成 NSIS 安装包，再用 python sdk/portable.py 生成 ZIP。桌面更新只从宿主仓读取发布元数据，下载时核对资产摘要，用户自行启动安装。

[桌面指南](windows.md) · [当前验证范围](validation.md)
