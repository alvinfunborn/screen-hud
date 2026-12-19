import { zh, tr, caption, pluginLabel } from "../i18n";
import { ReferenceImages } from "./ReferenceImages";
import { PluginSettings } from "./PluginSettings";
import { PagePreview } from "./PluginCenter";
import { invoke, Channel } from "@tauri-apps/api/core";
import { useRef, useState, useEffect } from "react";
import {
  Command,
  Display,
  Instance,
  Plugin,
  Snapshot,
  route,
  nextAnchor,
  Rect,
  defaultInstance,
  defaultsFor,
} from "../host";

export function Permissions({ data, c }: { data: Snapshot; c: Instance }) {
  const p = data.plugins.find((p) => p.name === c.plugin);
  if (!p)
    return (
      <p>
        {tr("Missing plugin · ")}
        {c.plugin}
      </p>
    );
  const localCode = !p.digest && p.runtime !== "html";
  return (
    <div className="permissions">
      <strong>
        {c.name || pluginLabel(p.title || p.name)} · {p.version}
      </strong>
      <div>
        {route(data, c)}
        {c.region &&
          " · (" + c.region.x + ", " + c.region.y + ") " + c.region.width + " × " + c.region.height}
      </div>
      {p.input === "screen" && (
        <div className="warn">{zh ? "将读取整个显示器的画面。" : "Reads the entire display."}</div>
      )}
      {p.input === "region" && (
        <div>{tr("Host captures the display and sends only the selected region")}</div>
      )}
      {localCode && (
        <div className="warn">
          {zh ? "本地代码可用你的账户访问文件和网络。" : "Local code can access your files and network."}
        </div>
      )}
      {p.api === 0 && (
        <div className="warn">
          {zh
            ? "未声明权限，可能安装其他软件或发送截图。"
            : "Access is undeclared. This may install software or send screenshots."}
        </div>
      )}
      {!!p.network?.length && (
        <div>
          {tr("Network · ")}
          {p.network.join(", ")}
        </div>
      )}
      {!!p.files?.length && (
        <div>
          {tr("Files · ")}
          {p.api === 2
            ? zh
              ? "仅可读取你选择的参考图片"
              : "Only the reference images you choose"
            : p.files.join(", ")}
        </div>
      )}
      <details>
        <summary>{zh ? "插件信息" : "Plugin details"}</summary>
        <small>
          {p.name} · {p.runtime} · {p.digest ? tr("Installed package") : tr("Local folder")}
        </small>
        {p.digest && p.runtime !== "html" && (
          <small>Windows AppContainer · {zh ? "禁止联网" : "No network access"}</small>
        )}
        {!!p.dependencies?.length && (
          <small>
            {tr("Dependencies · ")}
            {p.dependencies.join(", ")}
          </small>
        )}
        <small>{p.path?.replace(/^\\\\\?\\/, "")}</small>
      </details>
    </div>
  );
}

function SelectDisplay({
  label,
  value,
  displays,
  onChange,
}: {
  label: string;
  value: string | null;
  displays: Display[];
  onChange: (key: string) => void;
}) {
  return (
    <label>
      {label}
      <select aria-label={label} required value={value ?? ""} onChange={(e) => onChange(e.target.value)}>
        {!displays.some((m) => m.key === value) && (
          <option value={value ?? ""} disabled>
            {tr("Reconnect or rebind")}
          </option>
        )}
        {displays.map((m) => (
          <option key={m.key} value={m.key}>
            {tr("Display ")}
            {m.id + 1} · {m.width} × {m.height}
          </option>
        ))}
      </select>
    </label>
  );
}

export function Editor({
  data,
  initial,
  error,
  p,
  send,
  close,
}: {
  data: Snapshot;
  initial: Instance;
  p: Plugin;
  error: string;
  send: Command;
  close: () => void;
}) {
  const [c, set] = useState(() => {
    const defaults = defaultInstance(data, p, initial.source ?? initial.target);
    return {
      ...initial,
      source: p.input === "none" ? null : (initial.source ?? defaults.source),
      region: p.input === "region" ? (initial.region ?? defaults.region) : null,
      target:
        p.output !== "layer"
          ? null
          : !p.api
            ? (initial.source ?? defaults.source)
            : (initial.target ?? defaults.target),
      trigger:
        p.runtime === "html"
          ? "page"
          : p.api
            ? initial.trigger === "page"
              ? p.trigger
              : initial.trigger
            : "live",
      interval: p.runtime === "html" ? 0 : p.api ? Math.max(8, initial.interval) : p.interval,
      settings: defaultsFor(p, initial.settings),
    };
  });
  const active = ["running", "starting", "waiting"].includes(data.states[c.id]?.state);
  const settingsChanged = useRef(
    initial.id !== 0 &&
      (Object.keys(initial.settings).length !== Object.keys(c.settings).length ||
        Object.entries(c.settings).some(([k, v]) => initial.settings[k] !== v)),
  );
  const [apps, setApps] = useState<string[]>([]);
  const loadApps = async () => {
    try {
      const paths = await invoke<string[]>("host", { request: { op: "applications" } });
      setApps(paths ?? []);
    } catch (e) {
      setPickError(String(e));
    }
  };
  const [picking, setPicking] = useState(false);
  const [pickError, setPickError] = useState("");
  const [autoAnchor, auto] = useState(!initial.id);
  const pick = async () => {
    if (!m || picking) return;
    setPicking(true);
    setPickError("");
    try {
      const region = await invoke<Rect | null>("pick_region", { key: m.key });
      if (region) {
        change({ region });
        preview.current?.scrollIntoView({ block: "center" });
      }
    } catch (e) {
      setPickError(String(e));
    } finally {
      setPicking(false);
    }
  };
  const change = (patch: Partial<Instance>) => set((prev) => ({ ...prev, ...patch }));
  const m = data.displays.find((m) => m.key === c.source);
  const r = c.region;
  const preview = useRef<HTMLDivElement>(null);
  const origin = useRef<{ x: number; y: number } | null>(null);
  const draw = (e: React.PointerEvent<HTMLDivElement>) => {
    if (!m) return;
    const b = e.currentTarget.getBoundingClientRect();
    const x = Math.max(0, Math.min(m.width - 1, Math.floor(((e.clientX - b.left) / b.width) * m.width)));
    const y = Math.max(
      0,
      Math.min(m.height - 1, Math.floor(((e.clientY - b.top) / b.height) * m.height)),
    );
    if (e.type === "pointerdown") {
      origin.current = { x, y };
      e.currentTarget.setPointerCapture(e.pointerId);
    }
    const a = origin.current;
    if (a)
      change({
        region: {
          x: Math.min(x, a.x),
          y: Math.min(y, a.y),
          width: Math.abs(x - a.x) + 1,
          height: Math.abs(y - a.y) + 1,
        },
      });
  };
  const needsSetup = !!p.digest && !!data.needsSetup?.includes(p.name);
  const [savingImages, setSavingImages] = useState(false);
  const [stage, setStage] = useState("");
  const [preparing, prepare] = useState(false);
  const [failure, fail] = useState("");
  const mounted = useRef(false);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);
  const preparePlugin = async () => {
    if (preparing) return;
    prepare(true);
    fail("");
    try {
      const progress = new Channel<string>();
      progress.onmessage = (s) =>
        setStage(
          s === "Downloading plugin resources"
            ? zh
              ? "下载插件资源…"
              : "Downloading resources…"
            : s === "Downloading and verifying pinned wheels"
              ? zh
                ? "下载并验证依赖…"
                : "Checking dependencies…"
              : s === "Downloading managed Python"
                ? zh
                  ? "下载运行组件…"
                  : "Downloading runtime…"
                : "",
        );
      const info = await invoke<{ python?: string }>("runtime", {
        action: "check",
        info: null,
        progress,
      });
      if (!mounted.current) return;
      if (!info.python) await invoke("runtime", { action: "download", info: null, progress });
      if (!mounted.current) return;
      await invoke("runtime", { action: "prepare", info: [p.name, p.digest], progress });
      await send({ op: "snapshot" });
    } catch (e) {
      fail(tr(String(e)));
    } finally {
      prepare(false);
    }
  };
  const save = async (start: boolean) => {
    if (savingImages || preparing || (start && needsSetup)) return;
    if (await send({ op: "save", config: c, start })) close();
  };
  return (
    <form
      className={
        p.runtime === "html" && Object.keys(p.settings ?? {}).length ? "editor page-editor" : "editor"
      }
      onSubmit={(e) => {
        e.preventDefault();
        void save((e.nativeEvent as SubmitEvent).submitter?.id === "launch");
      }}
    >
      <div className="editor-body">
        <div className="page-side">
          {p.description !== p.name && <p>{caption(p.description)}</p>}
          {p.digest && p.api === 2 && p.files.includes("reference-images") && (
            <ReferenceImages
              key={p.digest}
              p={p}
              running={data.library.scenes[data.library.active].instances.some(
                (i) =>
                  i.plugin === p.name &&
                  ["running", "starting", "waiting"].includes(data.states[i.id]?.state),
              )}
              locked={savingImages || preparing}
              onBusy={setSavingImages}
            />
          )}
          {p.runtime === "html" && !data.policyInvalid && !data.revoked?.includes(p.digest!) && (
            <PagePreview plugin={p} settings={defaultsFor(p, c.settings)} />
          )}
          <details open={p.runtime !== "html" || undefined} className="binding">
            <summary>
              {zh ? "名称和显示条件" : "Name and visibility"}
              {c.application && " · " + c.application.split(/[\\/]/).pop()}
            </summary>
            <label>
              {tr("Instance name")}
              <input
                required
                maxLength={60}
                value={c.name}
                onChange={(e) => change({ name: e.target.value })}
              />
            </label>
            <details
              className="binding"
              open={c.application ? true : undefined}
              onToggle={(e) => {
                if (e.currentTarget.open && !apps.length) void loadApps();
              }}
            >
              <summary>
                {zh ? "前台应用" : "Foreground app"} ·{" "}
                {c.application?.split(/[\\/]/).pop() || (zh ? "不限" : "Any")}
              </summary>
              <div className="setting-row">
                <select
                  title={c.application}
                  aria-label="Foreground app"
                  value={c.application ?? ""}
                  onChange={(e) => change({ application: e.target.value || undefined })}
                >
                  <option value="">{zh ? "不限应用" : "Any app"}</option>
                  {[...new Set([...(c.application ? [c.application] : []), ...apps])].map((path) => (
                    <option key={path} value={path} title={path}>
                      {path.split(/[\\/]/).pop()} · {path}
                    </option>
                  ))}
                </select>
                <button type="button" onClick={() => void loadApps()}>
                  {zh ? "刷新" : "Refresh"}
                </button>
              </div>
              <p>
                {zh
                  ? "切到其他应用时停止，返回后重启。"
                  : "Stops when you switch away and restarts when you return."}
                {["screen", "region"].includes(p.input) &&
                  (zh ? "采集范围内可能包含遮挡窗口。" : "Capture may include overlapping windows.")}
              </p>
            </details>
          </details>
          <div className="fields">
            {p.input !== "none" && (
              <SelectDisplay
                label={tr("Input")}
                value={c.source}
                displays={data.displays}
                onChange={(source) => {
                  const display = data.displays.find((d) => d.key === source)!;
                  const region =
                    r && (r.x + r.width > display.width || r.y + r.height > display.height)
                      ? defaultInstance(data, p, source).region
                      : r;
                  change({ source, region, ...(!p.api ? { target: source } : {}) });
                }}
              />
            )}
            {p.output === "layer" && !!p.api && (
              <SelectDisplay
                label={tr("Output")}
                value={c.target}
                displays={data.displays}
                onChange={(target) =>
                  change({
                    target,
                    ...(autoAnchor && p.runtime !== "html" && p.input === "none"
                      ? nextAnchor(data, target)
                      : {}),
                  })
                }
              />
            )}
            {p.input === "none" && p.output === "layer" && (
              <label>
                {tr("Position")}
                <select
                  value={c.x + "," + c.y}
                  onChange={(e) => {
                    const [x, y] = e.target.value.split(",").map(Number);
                    auto(false);
                    change({ x, y });
                  }}
                >
                  {!["98,3", "2,3", "50,50", "2,97", "98,97"].includes(c.x + "," + c.y) && (
                    <option value={c.x + "," + c.y}>
                      {autoAnchor ? tr("Free spot") : tr("Custom")} · {c.x}%, {c.y}%
                    </option>
                  )}
                  <option value="98,3">{tr("Top right")}</option>
                  <option value="2,3">{tr("Top left")}</option>
                  <option value="50,50">{tr("Center")}</option>
                  <option value="98,97">{tr("Bottom right")}</option>
                  <option value="2,97">{tr("Bottom left")}</option>
                </select>
              </label>
            )}
            {p.runtime !== "html" && !!p.api && (
              <label>
                {tr("Trigger")}
                <select
                  value={c.trigger}
                  onChange={(e) =>
                    change({ trigger: e.target.value, interval: Math.max(c.interval, 8) })
                  }
                >
                  <option value="live">{tr("Continuous")}</option>
                  <option value="timer">{tr("Timer")}</option>
                  <option value="manual">{tr("Manual")}</option>
                </select>
              </label>
            )}
            {p.runtime !== "html" && c.trigger !== "manual" && !!p.api && (
              <label>
                {tr("Interval (ms)")}
                <input
                  type="number"
                  required
                  min={8}
                  max={86400000}
                  value={c.interval}
                  onChange={(e) => change({ interval: Number(e.target.value) })}
                />
              </label>
            )}
            {["screen", "region"].includes(p.input) && (
              <label>
                {tr("Input scale (%)")}
                <input
                  type="number"
                  min={10}
                  max={100}
                  required
                  value={c.scale}
                  onChange={(e) => change({ scale: Number(e.target.value) })}
                />
              </label>
            )}
            {Object.entries(p.options).map(([k, v]) => (
              <label key={k}>
                {k}
                <select
                  value={String(c.settings[k])}
                  onChange={(e) => change({ settings: { ...c.settings, [k]: e.target.value } })}
                >
                  {v.map((o) => (
                    <option key={o}>{o}</option>
                  ))}
                </select>
              </label>
            ))}
          </div>
          {r && m && (
            <>
              <div className="region-heading">
                {tr("Region · physical pixels")}
                <button type="button" onClick={() => void pick()} disabled={picking}>
                  {picking ? tr("Selecting…") : tr("Select on screen")}
                </button>
              </div>
              <div
                className="placement"
                style={{ aspectRatio: m.width / m.height }}
                ref={preview}
                onPointerDown={draw}
                onPointerMove={draw}
                onLostPointerCapture={() => (origin.current = null)}
              >
                <span
                  style={{
                    left: (r.x / m.width) * 100 + "%",
                    top: (r.y / m.height) * 100 + "%",
                    width: (r.width / m.width) * 100 + "%",
                    height: (r.height / m.height) * 100 + "%",
                  }}
                />
              </div>
              <div className="fields region">
                {(["x", "y", "width", "height"] as const).map((k) => (
                  <label key={k}>
                    {k}
                    <input
                      required
                      type="number"
                      min={k.length === 1 ? 0 : 1}
                      max={
                        {
                          x: m.width - r.width,
                          y: m.height - r.height,
                          width: m.width - r.x,
                          height: m.height - r.y,
                        }[k]
                      }
                      value={r[k]}
                      onChange={(e) => change({ region: { ...r, [k]: Number(e.target.value) } })}
                    />
                  </label>
                ))}
              </div>
            </>
          )}
        </div>
        <PluginSettings plugin={p} values={c.settings} onChange={(settings) => change({ settings })} />
      </div>
      <div className="editor-bottom">
        <Permissions data={data} c={c} />
        {settingsChanged.current && (
          <p role="status" className="warn">
            {tr("Plugin settings changed. Check the updated defaults before saving.")}
          </p>
        )}
        {(failure || error || pickError) && (
          <p className="warn" role="status">
            {failure || pickError || error}
          </p>
        )}
        <div className="actions">
          <span className="trust">
            {needsSetup || preparing
              ? zh
                ? "首次使用需联网下载组件。完成后再启动。"
                : "Download required before first use. Start when ready."
              : zh
                ? "只启动你信任的插件。"
                : "Start only plugins you trust."}
          </span>
          <button disabled={preparing || savingImages}>
            {active ? tr("Save & stop") : tr("Save only")}
          </button>
          {needsSetup || preparing ? (
            <button
              className="primary"
              type="button"
              disabled={preparing || savingImages}
              key="prepare"
              onClick={(event) => {
                event.preventDefault();
                void preparePlugin();
              }}
            >
              {preparing && stage
                ? stage
                : preparing
                  ? zh
                    ? "正在准备…"
                    : "Preparing…"
                  : zh
                    ? "下载所需组件"
                    : "Download components"}
            </button>
          ) : (
            <button disabled={savingImages} key="launch" className="primary" id="launch">
              {c.id
                ? !active
                  ? tr("Save & start")
                  : p.runtime === "html"
                    ? tr("Save & apply")
                    : tr("Save & restart")
                : tr("Add & start")}
            </button>
          )}
        </div>
      </div>
    </form>
  );
}

export function Layout({
  data,
  initial,
  send,
  close,
}: {
  data: Snapshot;
  initial: Instance;
  send: Command;
  close: () => void;
}) {
  const rows = data.library.scenes[data.library.active].instances;
  const display = data.displays.find((m) => m.key === initial.target);
  const [zoom, setZoom] = useState(initial.zoom ?? 100);
  const [index, order] = useState(rows.findIndex((row) => row.id === initial.id));
  const [pos, set] = useState({ x: initial.x, y: initial.y });
  const [issue, fail] = useState("");
  const moveOnDesktop = async () => {
    try {
      const point = await invoke<Rect | null>("pick_region", {
        key: initial.target,
        instance: initial.id,
      });
      if (point && (await send({ op: "move", id: initial.id, zoom, index, x: point.x, y: point.y })))
        close();
    } catch (e) {
      fail(String(e));
    }
  };
  const drag = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.type === "pointerdown") e.currentTarget.setPointerCapture(e.pointerId);
    if (!e.currentTarget.hasPointerCapture(e.pointerId)) return;
    const b = e.currentTarget.getBoundingClientRect();
    const pct = (x: number) => Math.min(100, Math.max(0, Math.round(x * 100)));
    set({ x: pct((e.clientX - b.left) / b.width), y: pct((e.clientY - b.top) / b.height) });
  };
  return (
    <>
      <p>
        {tr("Drag the anchor. For tracked items this offsets the original position from the center.")}
      </p>
      <div
        className="placement"
        style={{ aspectRatio: display ? display.width + "/" + display.height : undefined }}
        onPointerDown={drag}
        onPointerMove={drag}
      >
        {rows
          .filter((row) => row.id !== initial.id && row.target === initial.target)
          .map((row) => (
            <span key={row.id} className="other-anchor" style={{ left: row.x + "%", top: row.y + "%" }}>
              {row.name}
            </span>
          ))}
        <b style={{ left: pos.x + "%", top: pos.y + "%", scale: String(zoom / 100) }} />
      </div>
      <label>
        {zh ? "图层缩放" : "Layer zoom"} · {zoom}%
        <input
          type="range"
          min="25"
          max="300"
          step="5"
          value={zoom}
          onChange={(e) => setZoom(+e.target.value)}
        />
      </label>
      {rows.length > 1 && (
        <label>
          {zh ? "叠放位置" : "Layer order"}
          <select value={index} onChange={(e) => order(+e.target.value)}>
            {rows.map((_, i) => (
              <option key={i} value={i}>
                {i + 1} / {rows.length}{" "}
                {i === 0 ? (zh ? "底层" : "Back") : i === rows.length - 1 ? (zh ? "顶层" : "Front") : ""}
              </option>
            ))}
          </select>
        </label>
      )}
      {(["x", "y"] as const).map((k) => (
        <label key={k}>
          {k} · {pos[k]}%
          <input
            type="range"
            value={pos[k]}
            onChange={(e) => set({ ...pos, [k]: Number(e.target.value) })}
          />
        </label>
      ))}
      <div className="actions">
        {issue && <p className="warn">{issue}</p>}
        <button onClick={() => void moveOnDesktop()}>{tr("Move on desktop")}</button>
        <button onClick={() => set({ x: 50, y: 50 })}>{tr("Center")}</button>
        <button
          className="primary"
          onClick={async () => {
            if (await send({ op: "move", id: initial.id, zoom, index, ...pos })) close();
          }}
        >
          {tr("Apply")}
        </button>
      </div>
    </>
  );
}
