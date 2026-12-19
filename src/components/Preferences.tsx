import { version } from "../../package.json";
import { useEffect, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { Snapshot, Command } from "../host";
import { zh, language, tr } from "../i18n";

const keys = [
  ["Ctrl+Alt+H", "Show or hide layers", "显示或隐藏图层"],
  ["Ctrl+Alt+N", "Next scene", "下一场景"],
  ["Ctrl+Alt+X", "Stop all and disconnect external control", "全部停止并断开外部控制"],
];
export type Bindings = { bindings: (string | null)[]; active: string[] };
type Info = {
  python?: string;
  version?: string;
  bytes?: number;
  envs?: { digest: string; bytes: number; ready: boolean }[];
};
export type Release = { current: string; available?: string; downloaded?: boolean };
const size = (bytes = 0) => (bytes / 1048576).toFixed(1) + " MiB";
export function Preferences({
  data,
  refresh,
  send,
  initial,
  bindings,
  setBindings,
  release,
  setRelease,
}: {
  data: Snapshot;
  refresh: () => void;
  send: Command;
  initial?: string;
  bindings?: Bindings;
  setBindings: (v: Bindings) => void;
  release?: Release;
  setRelease: (v: Release) => void;
}) {
  const [page, tab] = useState(initial || "general");
  const [env, setEnv] = useState<Info>();
  const [message, report] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, fail] = useState("");
  const [confirm, ask] = useState("");
  const prompt = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (confirm) prompt.current?.scrollIntoView({ block: "nearest" });
  }, [confirm, page]);
  const packages = data.plugins.filter((p) => p.runtime !== "html" && p.digest);
  const desktop = data.desktop ?? {
    developer: false,
    budget: "balanced",
    exclude: true,
    updates: false,
    sync: false,
  };
  const change = async (patch: Partial<typeof desktop>) => {
    if (await send({ op: "desktop", desktop: { ...desktop, ...patch } })) ask("");
  };
  const hints = bindings?.bindings ?? [];
  const update = async (slot: number, key: string, enabled: boolean) => {
    fail("");
    try {
      setBindings(await invoke<Bindings>("shortcuts", { key, enabled, slot, detail: true }));
    } catch (e) {
      fail(zh ? "快捷键被占用，请选择其他组合。 " + String(e) : String(e));
    }
  };
  const run = async (action: string, info?: string[]) => {
    setBusy(true);
    fail("");
    report("");
    try {
      const progress = new Channel<string>();
      progress.onmessage = report;
      setEnv(await invoke<Info>("runtime", { action, info: info ?? null, progress }));
      if (action !== "check") await send({ op: "snapshot" });
    } catch (e) {
      fail(String(e));
      report("");
    } finally {
      setBusy(false);
    }
  };
  useEffect(() => {
    void run("check");
  }, []);
  const check = async (download?: string) => {
    setBusy(true);
    fail("");
    try {
      setRelease(await invoke<Release>("updates", { download: download ?? null }));
    } catch (e) {
      fail(String(e));
    } finally {
      setBusy(false);
    }
  };
  const toggle = (field: "exclude" | "developer" | "updates" | "sync", label: string) => (
    <div>
      <label className="setting-row">
        <input
          type="checkbox"
          checked={desktop[field]}
          onChange={() =>
            field === "exclude" || field === "developer"
              ? ask(field)
              : void change({ [field]: !desktop[field] })
          }
        />
        <span>{label}</span>
      </label>
      {confirm === field && (
        <div ref={prompt} className="permissions">
          <p>
            {field === "exclude"
              ? zh
                ? "更改立即作用于所有屏幕，正在录制或共享的画面也可能改变。"
                : "This applies to every display immediately, including active recordings and shares."
              : zh
                ? "更改此项会停止当前场景并断开外部控制。"
                : "This stops the current scene and disconnects external control."}
          </p>
          {field === "developer" && !desktop.developer && (
            <p className="warn">
              {zh
                ? "本地代码可以使用你的账户访问文件与网络。只加载可信目录。"
                : "Local code can access your files and network. Use trusted folders only."}
            </p>
          )}
          <div className="actions">
            <button onClick={() => ask("")}>{zh ? "取消" : "Cancel"}</button>
            <button className="primary" onClick={() => void change({ [field]: !desktop[field] })}>
              {zh ? "确认更改" : "Confirm change"}
            </button>
          </div>
        </div>
      )}
    </div>
  );
  return (
    <div className="preferences">
      <div className="pref-tabs">
        {[
          ["general", "通用", "General"],
          ["privacy", "采集与隐私", "Capture"],
          ["runtime", "插件组件", "Components"],
          ["updates", "更新", "Updates"],
          ["developer", "开发者", "Developer"],
        ].map(([id, cn, en]) => (
          <button
            key={id}
            aria-pressed={page === id}
            onClick={() => {
              tab(id);
              ask("");
              fail("");
            }}
          >
            {zh ? cn : en}
          </button>
        ))}
      </div>
      {page === "general" && (
        <>
          <label className="setting-row">
            <strong>{zh ? "界面语言" : "Language"}</strong>
            <select
              aria-label="Language"
              value={zh ? "zh" : "en"}
              onChange={(e) => {
                language(e.target.value);
                refresh();
              }}
            >
              <option value="zh">简体中文</option>
              <option value="en">English</option>
            </select>
          </label>
          <h3>{zh ? "全局快捷键" : "Global shortcuts"}</h3>
          {keys.map(([def, en, cn], slot) => {
            const key = hints[slot] || def;
            const conflict = hints[slot] && !bindings?.active.includes(key);
            return (
              <div key={slot}>
                <div className="setting-row">
                  <input
                    type="checkbox"
                    aria-label={zh ? cn : en}
                    checked={!!hints[slot]}
                    onChange={(e) => void update(slot, key, e.target.checked)}
                  />
                  <span>{zh ? cn : en}</span>
                  <select
                    aria-label={en + " binding"}
                    value={key}
                    onChange={(e) => void update(slot, e.target.value, true)}
                  >
                    {["Ctrl+Alt+", "Ctrl+Shift+", "Alt+Shift+"].map((prefix) => (
                      <optgroup label={prefix} key={prefix}>
                        {Array.from("ABCDEFGHIJKLMNOPQRSTUVWXYZ", (l) => (
                          <option key={l}>{prefix + l}</option>
                        ))}
                      </optgroup>
                    ))}
                  </select>
                </div>
                {conflict && (
                  <small className="warn">
                    {zh ? "注册失败，请换一个组合。" : "Unavailable. Choose another combination."}
                  </small>
                )}
              </div>
            );
          })}
          <p>
            {zh
              ? "隐藏后采集仍会继续。需要保护屏幕内容时，请使用全部停止。"
              : "Hiding keeps inputs running. Use Stop all to end capture."}
          </p>
        </>
      )}
      {page === "developer" && (
        <>
          <h3>{zh ? "本地插件" : "Local plugins"}</h3>
          {toggle("developer", zh ? "加载本地插件" : "Load local plugins")}
          {desktop.developer ? (
            <div className="permissions">
              <strong>{zh ? "本地开发目录" : "Local plugin folder"}</strong>
              <code className="cli">{data.developerFolder}</code>
              <button onClick={() => void invoke("open_plugins").catch((e) => fail(String(e)))}>
                {tr("Open plugins folder")}
              </button>
              <p>
                {zh
                  ? "每个插件使用独立子目录，放入后点击侧栏刷新。上一级目录中有 sdk/hud.py 和 docs/sdk.md。"
                  : "Use one subfolder per plugin, then rescan in the sidebar. Find sdk/hud.py and docs/sdk.md one level up."}
              </p>
              <p>
                {zh
                  ? "开发工具和本地 Python 插件需要系统 Python。托管环境仅用于已安装的包。"
                  : "The CLI and local Python plugins use your system Python. Managed Python is for installed packages."}
              </p>
            </div>
          ) : (
            <p>
              {zh
                ? "默认仅加载从插件库或文件安装的包。"
                : "Only managed packages are loaded by default."}
            </p>
          )}
          <small>Python · {env?.python ?? (zh ? "可按需安装" : "Optional")}</small>
        </>
      )}
      {page === "privacy" && (
        <>
          <label className="setting-row">
            <strong>{zh ? "采集性能" : "Capture budget"}</strong>
            <select
              aria-label="Capture budget"
              value={desktop.budget}
              onChange={(e) => void change({ budget: e.target.value })}
            >
              <option value="eco">{zh ? "节能" : "Eco"} · 10 Hz</option>
              <option value="balanced">{zh ? "均衡" : "Balanced"} · 30 Hz</option>
              <option value="fast">{zh ? "高速" : "Fast"} · 120 Hz</option>
            </select>
          </label>
          <p>
            {zh
              ? "限制每个连续采集实例的最高频率。实际频率取决于硬件和插件处理时间。"
              : "Per continuous input. Actual frequency depends on hardware and processing time."}
          </p>
          <h3>{zh ? "全屏游戏" : "Fullscreen games"}</h3>
          <p>
            {zh
              ? "建议使用无边框全屏。独占全屏可能盖住 HUD，遇到这种情况可将图层输出到副屏。"
              : "Use borderless fullscreen. Exclusive fullscreen may cover the HUD. You can also send layers to a second display."}
          </p>
          <h3>{zh ? "录屏与共享" : "Recording and sharing"}</h3>
          {toggle(
            "exclude",
            zh ? "请求 Windows 在录屏时排除 HUD" : "Ask Windows to exclude HUD windows from capture",
          )}
          <p>
            {zh
              ? "想录入 HUD，可关闭排除并在 OBS 选择显示器采集。游戏或窗口采集可能看不到独立图层。关闭排除也可能造成重复采集。请检查成片，不要依靠 HUD 遮挡隐私。"
              : "To include the HUD, turn exclusion off and try OBS Display Capture. Game or Window Capture may omit overlays. Check a test recording for feedback or sensitive content. Never rely on overlays for privacy."}
          </p>
          <h3>{zh ? "前台应用" : "Foreground app"}</h3>
          <p>
            {zh
              ? "在实例设置中绑定应用，切出时会停止该实例，返回时重新启动。采集区域始终使用屏幕坐标。"
              : "Bind an app in instance settings to stop on focus loss and restart on return. Regions use screen coordinates."}
          </p>
          {data.displays.map((m) => {
            const t = data.telemetry?.[m.key];
            return (
              <p key={m.key}>
                {m.width} × {m.height} · {Math.round(m.scale_factor * 100)}% ·{" "}
                {t?.backend ?? (zh ? "暂无采样" : "No samples")}
              </p>
            );
          })}
        </>
      )}
      {page === "runtime" && (
        <>
          <div className="setting-row">
            <strong>
              {zh ? "共享组件" : "Shared components"} ·{" "}
              {env?.python ? (zh ? "已就绪" : "Ready") : zh ? "未下载" : "Not downloaded"}
            </strong>
            <button disabled={busy} onClick={() => void run("check")}>
              {zh ? "重新检测" : "Refresh"}
            </button>
          </div>
          <p>
            {zh
              ? "只有部分插件需要额外下载。使用自带图层时无需在这里设置。"
              : "Only some plugins need downloads. The included overlays work without any setup."}
          </p>
          <div className="setting-row">
            <span>{env?.bytes ? size(env.bytes) : zh ? "按需下载" : "Optional"}</span>
            <button disabled={busy} onClick={() => void run("download")}>
              {env?.python
                ? zh
                  ? "修复组件"
                  : "Repair components"
                : zh
                  ? "下载共享组件"
                  : "Download components"}
            </button>
          </div>
          {packages.map((p) => (
            <div className="setting-row" key={p.name}>
              <div>
                {p.title || p.name} <small>{p.version}</small>
                <p>
                  {data.needsSetup?.includes(p.name)
                    ? zh
                      ? "需下载组件"
                      : "Download needed"
                    : zh
                      ? "已就绪"
                      : "Ready"}
                </p>
              </div>
              <button
                disabled={busy || !env?.python || data.revoked?.includes(p.digest!)}
                onClick={() => void run("prepare", [p.name, p.digest!])}
              >
                {data.needsSetup?.includes(p.name)
                  ? zh
                    ? "下载组件"
                    : "Download"
                  : zh
                    ? "修复"
                    : "Repair"}
              </button>
            </div>
          ))}
          <details>
            <summary>{zh ? "组件详情与清理" : "Details and cleanup"}</summary>
            <p>Python · {env?.python || env?.version} · Windows AppContainer</p>
            {!!env?.envs?.length && <h3>{zh ? "已下载的数据" : "Downloaded data"}</h3>}
            {env?.envs?.map((e) => (
              <div className="setting-row" key={e.digest}>
                <span>
                  {packages.find((p) => p.digest === e.digest)?.name || e.digest.slice(0, 12)} ·{" "}
                  {size(e.bytes)} ·{" "}
                  {e.ready ? (zh ? "容器就绪" : "Container ready") : zh ? "需重新准备" : "Prepare again"}
                </span>
                <button
                  disabled={busy}
                  onClick={() => {
                    if (confirm === e.digest) {
                      ask("");
                      void run("remove", ["", e.digest]);
                    } else ask(e.digest);
                  }}
                >
                  {confirm === e.digest
                    ? zh
                      ? "确认删除环境和容器数据"
                      : "Delete environment and container data?"
                    : zh
                      ? "清理"
                      : "Remove"}
                </button>
              </div>
            ))}
          </details>
          {message && (
            <p role="status">
              {busy ? (zh ? "正在准备插件组件…" : "Preparing components…") : zh ? "操作完成" : "Done"}
            </p>
          )}
        </>
      )}
      {page === "updates" && (
        <>
          <div className="setting-row">
            <strong>Screen HUD {release?.current ?? version}</strong>
            <button disabled={busy} onClick={() => void check()}>
              {zh ? "检查更新" : "Check for updates"}
            </button>
          </div>
          <p>{zh ? "免费开源桌面版 · MIT 许可证" : "Free and open source · MIT license"}</p>
          {release?.available ? (
            <button className="primary" disabled={busy} onClick={() => void check(release.available)}>
              {zh ? "下载安装包 " : "Download installer "}
              {release.available}
            </button>
          ) : (
            release && <p>{zh ? "暂无更新。" : "Up to date."}</p>
          )}
          {release?.downloaded && (
            <p>
              {zh
                ? "校验完成。退出宿主后，在打开的文件夹里运行安装程序。"
                : "Verified. Quit the host and run the installer from the opened folder."}
            </p>
          )}
          {toggle("updates", zh ? "启动时检查宿主更新" : "Check for host updates on startup")}
          <h3>{zh ? "插件目录" : "Plugin catalog"}</h3>
          {toggle(
            "sync",
            zh
              ? "启动时和每 6 小时检查已撤回的插件"
              : "Refresh public revocations at startup and every six hours",
          )}
          <p>
            {data.lastSync
              ? new Date(data.lastSync * 1000).toLocaleString()
              : zh
                ? "尚未同步"
                : "Never synced"}
          </p>
          <p>
            {zh
              ? "联网检查使用 GitHub。插件和宿主均不会自动执行下载的文件。"
              : "Checks use GitHub. Downloaded files never run automatically."}
          </p>
        </>
      )}
      {error && (
        <p className="warn" role="status">
          {tr(error)}
        </p>
      )}
    </div>
  );
}

export function exportDiagnostics(d: Snapshot) {
  const data = {
    version,
    capture: Object.values(d.telemetry ?? {}),
    rendering: Object.values(d.rendering ?? {}),
    performance: d.desktop?.budget,
    webview: navigator.userAgent.match(/Edg\/[0-9.]+/)?.[0],
    displays: d.displays.map((m) => [m.width, m.height, m.scale_factor, d.counts[m.key] ?? 0]),
    instances: d.library.scenes[d.library.active].instances.map((c) => {
      const s = d.states[c.id] ?? { state: "stopped" };
      return {
        id: c.id,
        runtime: d.plugins.find((p) => p.name === c.plugin)?.runtime,
        state: s.state,
        inputs: s.delivered,
        bytes: s.bytes,
        pageState: s.pageState,
        latency: s.latency,
        endToEnd: s.endToEnd,
        stale: s.stale,
        skipped: s.skipped,
        blocked: !!d.blocked?.[c.id],
      };
    }),
    events: d.events.length,
    dropped: d.dropped,
  };
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([JSON.stringify(data, null, 2)], { type: "application/json" }));
  a.download = "ScreenHUD-diagnostics.json";
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 5000);
}
