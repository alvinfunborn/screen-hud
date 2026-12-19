import { useEffect, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { Snapshot, Plugin } from "../host";
import { zh, language, tr } from "../i18n";

const keys = [
  ["Ctrl+Alt+H", "Show or hide all layers", "显示或隐藏所有图层"],
  ["Ctrl+Alt+N", "Next scene · stops current inputs", "下一场景 · 停止当前输入"],
  ["Ctrl+Alt+X", "Stop all inputs and layers", "停止所有输入和图层"],
];
type Info = { python?: string; uv: boolean };
export function Preferences({ data, refresh }: { data: Snapshot; refresh: () => void }) {
  const [shortcuts, setKeys] = useState<string[]>([]);
  const [env, setEnv] = useState<Info>();
  const [message, report] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, fail] = useState("");
  const packages = data.plugins.filter((p) => p.runtime !== "html" && p.digest);
  const update = async (key?: string, enabled?: boolean) => {
    fail("");
    try {
      setKeys((await invoke<string[]>("shortcuts", { key, enabled })) ?? []);
    } catch (e) {
      fail(String(e));
    }
  };
  const run = async (action: string, p?: Plugin) => {
    setBusy(true);
    fail("");
    report("");
    try {
      const progress = new Channel<string>();
      progress.onmessage = report;
      const result = await invoke<Info>("runtime", {
        action,
        info: p ? [p.name, p.digest] : null,
        progress,
      });
      setEnv(result);
    } catch (e) {
      fail(String(e));
      report("");
    } finally {
      setBusy(false);
    }
  };
  useEffect(() => {
    void update();
    void run("check");
  }, []);
  return (
    <div className="preferences">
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
      {keys.map(([key, en, cn]) => (
        <label className="setting-row" key={key}>
          <input
            type="checkbox"
            checked={shortcuts.includes(key)}
            onChange={(e) => void update(key, e.target.checked)}
          />
          <span>{zh ? cn : en}</span>
          <kbd>{key}</kbd>
        </label>
      ))}
      <p>
        {zh
          ? "隐藏时输入继续运行。切换场景后，请在主窗口确认启动。"
          : "Hiding keeps inputs active. Review the next scene before starting it."}
      </p>
      <h3>{zh ? "运行环境" : "Runtime"}</h3>
      <div className="setting-row">
        <strong>Python · {env?.python ?? (env ? (zh ? "未找到" : "Not detected") : "…")}</strong>
        <button disabled={busy} onClick={() => void run("check")}>
          {zh ? "重新检测" : "Check again"}
        </button>
      </div>
      {env && !env.python && env.uv && (
        <button className="primary" disabled={busy} onClick={() => void run("download")}>
          {zh ? "通过 uv 下载 Python 3.12" : "Download Python 3.12 via uv"}
        </button>
      )}
      {env && !env.python && !env.uv && (
        <p>
          {zh
            ? "需要 Python 时，请安装 Python 3 或 uv 后重新检测。"
            : "Install Python 3 or uv and check again."}
        </p>
      )}
      <p>
        {zh
          ? "HTML 图层无需 Python。安装包的 Python 进程在 Windows AppContainer 中运行，不授予网络能力。开发目录和旧版插件仍以当前用户权限运行。"
          : "HTML needs no Python. Packaged Python runs in Windows AppContainer without network capabilities. Local folders and legacy code retain user access."}
      </p>
      {packages.map((p) => (
        <div className="setting-row" key={p.name}>
          <div>
            {p.title || p.name} <small>{p.version}</small>
            <p>{p.dependencies.join(", ") || (zh ? "仅标准库" : "Standard library")}</p>
          </div>
          <button
            disabled={busy || !env?.python || data.revoked?.includes(p.digest!)}
            onClick={() => void run("prepare", p)}
          >
            {zh ? "准备环境" : "Prepare"}
          </button>
        </div>
      ))}
      {message && <p role="status">{tr(message)}</p>}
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
    displays: d.displays.map((m) => [m.width, m.height, m.scale_factor, d.counts[m.key] ?? 0]),
    instances: d.library.scenes[d.library.active].instances.map((c) => {
      const s = d.states[c.id] ?? { state: "stopped" };
      return {
        id: c.id,
        runtime: d.plugins.find((p) => p.name === c.plugin)?.runtime,
        state: s.state,
        inputs: s.delivered,
        bytes: s.bytes,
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
