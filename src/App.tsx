import { Preferences, exportDiagnostics, Bindings, Release } from "./components/Preferences";
import { zh, tr, matchesPlugin, pluginLabel } from "./i18n";
import PluginCenter from "./components/PluginCenter";
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { TitleBar } from "./components/TitleBar";
import DisplayMap from "./components/DisplayMap";
import { Icon } from "./components/Icon";
import { Editor, Layout, Permissions } from "./components/Editor";
import { Snapshot, Instance, Command, route, defaultInstance, availableName, nextAnchor } from "./host";
import { SceneRules } from "./components/SceneRules";
import "./App.css";

type Panel = { title: string; mode: string; instance?: Instance; args?: Record<string, unknown> };
function Modal({
  title,
  close,
  children,
}: {
  title: string;
  close: () => void;
  children: React.ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  return (
    <dialog aria-label={title} ref={ref} onClose={close}>
      <h2>
        {title}
        <button aria-label={tr("Close dialog")} onClick={close}>
          <Icon name="close" />
        </button>
      </h2>
      {children}
    </dialog>
  );
}

function App() {
  const sceneRef = useRef<number | undefined>(undefined);
  const [data, setData] = useState<Snapshot>();
  const [bindings, setBindings] = useState<Bindings>();
  const [release, setRelease] = useState<Release>();
  const [syncError, syncFail] = useState("");
  useEffect(() => {
    void invoke<Bindings>("shortcuts", { detail: true })
      .then(setBindings)
      .catch((e) => report(String(e)));
  }, []);
  useEffect(() => {
    if (!data?.desktop?.updates) return;
    void invoke<Release>("updates", { download: null })
      .then(setRelease)
      .catch(() => syncFail(zh ? "未能检查宿主更新" : "Host update check failed"));
  }, [data?.desktop?.updates]);
  useEffect(() => {
    if (!data?.desktop?.sync) return;
    const sync = () =>
      void invoke("registry", { repository: "alvinfunborn/screen-hud-registry", selection: null })
        .then(() => syncFail(""))
        .catch(() => syncFail(zh ? "撤回记录同步失败" : "Revocation sync failed"));
    sync();
    const timer = setInterval(sync, 21600000);
    return () => clearInterval(timer);
  }, [data?.desktop?.sync]);
  const conflict = bindings?.bindings?.some((key) => key && !bindings.active.includes(key));
  const [panel, open] = useState<Panel>();
  const [selected, select] = useState<string | null>(null);
  const [error, report] = useState("");
  const [scanNote, setScanNote] = useState("");
  useEffect(() => {
    if (!scanNote) return;
    const t = window.setTimeout(() => setScanNote(""), 3500);
    return () => window.clearTimeout(t);
  }, [scanNote]);
  const [query, search] = useState("");
  const [sceneName, nameScene] = useState("");
  const lock = useRef(0);
  const [stopping, setStopping] = useState(false);
  const [writing, setWriting] = useState(false);
  const latest = useRef(0);
  const polling = useRef(false);
  const known = useRef<number | undefined>(undefined);
  const request: Command = async (request) => {
    const write = request.op !== "snapshot";
    const emergency = request.op === "stop_all";
    if (!emergency && (lock.current || (!write && polling.current))) return false;
    if (emergency) setStopping(true);
    if (!write) polling.current = true;
    if (write) {
      lock.current++;
      setWriting(true);
      report("");
    }
    const seq = ++latest.current;
    try {
      const next = await invoke<Snapshot>("host", { request });
      if (seq !== latest.current) return false;
      if (!next.partial && sceneRef.current !== undefined && sceneRef.current !== next.library.active) {
        open(undefined);
        select(null);
        report("");
      }
      if (!next.partial) sceneRef.current = next.library.active;
      known.current = next.revision;
      setData((prev) => (next.partial && prev ? { ...prev, ...next } : next));
      if (request.op === "save" && (request.config as Instance).id === 0) {
        select(null);
        document.querySelector(".instances")?.scrollTo({ top: 0 });
      }
      if (request.op === "scan") {
        search("");
        setScanNote(tr("Scanned · ") + next.plugins.length + (zh ? " 个可用" : " available"));
      }
      return true;
    } catch (e) {
      if (seq === latest.current) report(String(e));
      return false;
    } finally {
      if (emergency) setStopping(false);
      if (write) {
        if (--lock.current === 0) setWriting(false);
      } else polling.current = false;
    }
  };
  useEffect(() => {
    const refresh = () => {
      if (!document.hidden) void request({ op: "snapshot", known: known.current });
    };
    refresh();
    const timer = window.setInterval(refresh, 750);
    document.addEventListener("visibilitychange", refresh);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", refresh);
    };
  }, []);
  const close = () => {
    open(undefined);
    report("");
  };
  const confirm: Command = async (args) => {
    const ok = await request(args);
    if (ok) close();
    return ok;
  };
  if (!data)
    return (
      <div className="app">
        <TitleBar />
        <p>{error || "Connecting to Screen HUD…"}</p>
      </div>
    );
  const d = data;
  const { active, scenes } = d.library;
  const rows = scenes[active].instances;
  const selectedKey = d.displays.some((m) => m.key === selected) ? selected : null;
  const visible = rows.filter((c) => !selectedKey || [c.source, c.target].includes(selectedKey));
  const state = (id: number) => d.states[id] ?? { state: "stopped" };
  const live = (id: number) => ["running", "starting", "waiting"].includes(state(id).state);
  const running = rows.filter((c) => live(c.id));
  const waiting = running.filter((c) => state(c.id).state === "waiting").length;
  const pending = rows.filter((row) => !live(row.id));
  const ready = pending.filter((row) => !d.blocked?.[row.id]);
  function preferences(page = "general") {
    open({ mode: "preferences", title: zh ? "宿主设置" : "Preferences", args: { page } });
  }
  function repair(row: Instance) {
    if (d.blocked?.[row.id]?.includes("managed Python")) return preferences("runtime");
    if (d.blocked?.[row.id]?.includes("revoked"))
      return open({ mode: "center", title: tr("Plugin library") });

    if (d.plugins.some((p) => p.name === row.plugin)) edit(row);
    else open({ mode: "center", title: tr("Restore plugin"), instance: row });
  }
  const withAccess = running.filter(
    (c) =>
      state(c.id).pixels ??
      ["screen", "region"].includes(d.plugins.find((p) => p.name === c.plugin)?.input ?? ""),
  );
  const matched = d.plugins.filter((p) =>
    matchesPlugin(query, p.title, p.name, p.description, p.runtime),
  );
  const c = panel?.instance;
  const plugin = d.plugins.find((p) => p.name === c?.plugin);
  function edit(instance: Instance) {
    open({
      mode: "editor",
      title: instance.id
        ? tr("Instance settings")
        : tr("Add ") + (d.plugins.find((p) => p.name === instance.plugin)?.title || instance.plugin),
      instance,
    });
  }
  function scene(action: string, index?: number) {
    const args = { op: "scene", action, index, name: sceneName };
    if (
      action === "delete" ||
      ((action === "select" || action === "create") &&
        rows.some((c) => live(c.id) || state(c.id).state === "paused"))
    ) {
      open({
        mode: "switch",
        title: action === "delete" ? tr("Delete this scene?") : tr("Switch scenes?"),
        args,
      });
    } else {
      void confirm(args);
    }
    select(null);
  }
  function start(instance: Instance) {
    if (d.blocked?.[instance.id]) return repair(instance);
    if (d.approved.includes(instance.id)) void request({ op: "start", id: instance.id });
    else open({ mode: "approve", title: tr("Review access"), instance });
  }
  const btn = (icon: string, label: string, click: () => void, disabled = false) => (
    <button type="button" title={label} aria-label={label} onClick={click} disabled={disabled}>
      <Icon name={icon} />
    </button>
  );
  return (
    <div className="app">
      <TitleBar />
      <aside>
        <h2>
          {tr("Plugins ")}
          <small>{d.plugins.length}</small>
          {d.desktop?.developer !== false &&
            btn(
              "folder",
              tr("Open plugins folder"),
              () => void invoke("open_plugins").catch((e) => report(String(e))),
            )}
          {btn("refresh", tr("Rescan plugins"), () => void request({ op: "scan" }))}
        </h2>
        <button
          className="discover"
          onClick={() => open({ mode: "center", title: tr("Plugin library") })}
        >
          <Icon name="discover" />
          {tr("Discover & install")}
        </button>
        <input
          type="search"
          aria-label={tr("Find plugin")}
          placeholder={tr("Find a plugin")}
          value={query}
          onChange={(e) => search(e.target.value)}
        />
        {!!d.issues?.length && (
          <button
            className="issue"
            onClick={() => open({ mode: "issues", title: tr("Plugin scan issues") })}
          >
            <Icon name="info" />
            {d.issues.length}
            {tr(" skipped · See details")}
          </button>
        )}
        {scanNote && (
          <div className="scan-note" role="status">
            {scanNote}
          </div>
        )}
        <nav aria-label={tr("Plugins")}>
          {[true, false].map((managed) => {
            const entries = matched.filter((p) => !!p.digest === managed);
            return entries.length ? (
              <div key={String(managed)}>
                <div className="group-label">
                  {managed ? (zh ? "已安装" : "Installed") : zh ? "本地目录" : "Local folders"} ·{" "}
                  {entries.length}
                </div>
                {entries.map((p) => (
                  <button
                    key={p.name}
                    title={p.description}
                    aria-label={pluginLabel(p.title || p.name)}
                    onClick={() => edit(defaultInstance(d, p, selectedKey))}
                  >
                    <Icon name={p.runtime === "html" ? "html" : p.name} />
                    <span>
                      {pluginLabel(p.title || p.name)}
                      <small>
                        {p.runtime === "html"
                          ? tr("HTML · No capture")
                          : p.api === 0
                            ? tr("Legacy · Full display")
                            : (
                                {
                                  none: tr("No capture"),
                                  screen: tr("Full display"),
                                  geometry: tr("Display size"),
                                  region: tr("Region"),
                                } as Record<string, string>
                              )[p.input] +
                              " · " +
                              (p.trigger === "live"
                                ? tr("Continuous")
                                : p.trigger === "manual"
                                  ? tr("Manual")
                                  : tr("Timer"))}
                      </small>
                    </span>
                    <Icon name="plus" />
                  </button>
                ))}
              </div>
            ) : null;
          })}
          {!!d.plugins.length && !matched.length && (
            <div className="no-match">
              <p>{tr("No matching plugins.")}</p>
              <button onClick={() => search("")}>{tr("Clear search")}</button>
            </div>
          )}
          {!d.plugins.length && (
            <p>
              {d.desktop?.developer === false
                ? zh
                  ? "从插件库安装图层，或在设置中开启开发目录。"
                  : "Install a layer from the library or enable development folders in Settings."
                : tr("No plugins found. Check your plugins folder and rescan.")}
            </p>
          )}
        </nav>
        <div className="side-tools">
          <button
            className="details"
            onClick={() => open({ mode: "preferences", title: zh ? "宿主设置" : "Preferences" })}
          >
            <Icon name="settings" />
            {zh ? "设置" : "Settings"}
          </button>
          <button
            className="details"
            onClick={() => open({ mode: "bridge", title: tr("Local MCP access") })}
          >
            <i className={d.bridge ? "ready" : "off"} />
            MCP
          </button>
        </div>
      </aside>
      <main>
        <div className="toolbar">
          <select
            aria-label={tr("Scene")}
            disabled={d.following}
            value={active}
            onChange={(e) => scene("select", Number(e.target.value))}
          >
            {scenes.map((s, i) => (
              <option key={i} value={i}>
                {s.name}
              </option>
            ))}
          </select>
          {btn("more", tr("Manage scenes"), () => {
            nameScene("");
            open({ mode: "scene", title: tr("Manage scenes") });
          })}
          {btn(
            d.hiddenAll ? "hide" : "show",
            d.hiddenAll
              ? zh
                ? "显示全部图层"
                : "Show all layers"
              : zh
                ? "隐藏全部图层，输入继续"
                : "Hide all layers · input continues",
            () => void request({ op: "toggle_layers" }),
          )}
          <div className="actions">
            <button
              className="primary"
              disabled={d.following || !rows.length || running.length === rows.length}
              onClick={() => open({ mode: "approve", title: tr("Start scene") })}
            >
              <Icon name="play" />
              {tr("Start scene")}
            </button>
            <button
              disabled={
                stopping ||
                (!writing &&
                  !d.following &&
                  !running.length &&
                  !d.approved.length &&
                  !rows.some((c) => state(c.id).state === "paused") &&
                  !d.bridge)
              }
              title={zh ? "停止所有实例并关闭 MCP" : "Stop all instances and close MCP"}
              onClick={() => void request({ op: "stop_all" })}
            >
              <Icon name="stop" />
              {stopping ? (zh ? "正在停止…" : "Stopping…") : tr("Stop all")}
            </button>
          </div>
        </div>
        <section>
          <div className="map-label">
            <Icon name="monitor" />
            {tr("Displays · ")}
            {d.displays.length}
          </div>
          <DisplayMap data={d} instances={rows} selected={selectedKey} select={select} />
          <div className="map-info">
            {selectedKey ? (
              <button onClick={() => select(null)}>{tr("Clear filter ×")}</button>
            ) : (
              tr("Select a display to filter")
            )}
          </div>
        </section>
        <h2>
          {tr("Instances ")}
          <small>{visible.length}</small>
          <button
            className="link"
            onClick={() => open({ mode: "diagnostics", title: tr("Activity & diagnostics") })}
          >
            {tr("Activity · ")}
            {d.events.length}
          </button>
        </h2>
        <div className="instances">
          {d.following && (
            <button className="notice" onClick={() => void request({ op: "stop_all" })}>
              {zh ? "正在按前台应用切换场景 · 停止并编辑" : "Automatic scene switching · Stop to edit"}
            </button>
          )}
          {d.recentExclusive && (
            <button className="notice warn" onClick={() => preferences("privacy")}>
              {zh
                ? "刚检测到独占全屏，HUD 可能被遮挡。请改用无边框全屏或输出到副屏。"
                : "Exclusive fullscreen detected recently. If the HUD is missing, try borderless mode or another display."}
            </button>
          )}
          {conflict && (
            <button className="notice warn" onClick={() => preferences()}>
              {zh ? "快捷键被占用，点此更换" : "Shortcut unavailable · change binding"}
            </button>
          )}
          {(release?.available || syncError) && (
            <button className="notice" onClick={() => preferences("updates")}>
              {release?.available
                ? (zh ? "发现新版本 " : "Update available ") + release.available
                : syncError}
            </button>
          )}
          {d.policyInvalid && (
            <div className="notice warn" role="status">
              {zh
                ? "本地索引校验失败，已暂停安装包。请在插件库的 GitHub 页重新连接官方仓库。"
                : "Package access paused. Reconnect to the official registry in the GitHub tab to repair the local index."}
            </div>
          )}
          {d.recovery && (
            <div className="notice warn" role="status">
              {d.recovery}
            </div>
          )}
          {!visible.length && (
            <div className="empty">
              {rows.length ? (
                <>
                  {tr("No instances on this display.")}
                  <button className="link" onClick={() => select(null)}>
                    {tr("Show all displays")}
                  </button>
                </>
              ) : (
                <>
                  <strong>{tr("Set up your first layer")}</strong>
                  <p>{tr("Choose a plugin, preview its settings, then start it on a display.")}</p>
                  <button
                    className="primary"
                    onClick={() => open({ mode: "center", title: tr("Plugin library") })}
                  >
                    {tr("Browse plugins")}
                  </button>
                </>
              )}
            </div>
          )}
          {[...visible].reverse().map((row) => {
            const { id } = row,
              s = state(id),
              on = live(id),
              blocked = !on && d.blocked?.[id],
              problem = blocked || s.error,
              missing = !d.plugins.some((p) => p.name === row.plugin),
              idx = rows.indexOf(row);
            return (
              <div className="row" key={id}>
                {row.target && on && !d.following ? (
                  <button
                    className="position-handle"
                    title={zh ? "移动图层" : "Position layer"}
                    aria-label={(zh ? "移动图层 " : "Position ") + row.name}
                    onClick={() =>
                      open({ mode: "layout", title: zh ? "移动图层" : "Position layer", instance: row })
                    }
                  >
                    <Icon name="cursor" />
                  </button>
                ) : (
                  <Icon name={row.plugin} />
                )}
                <div className="identity">
                  <strong title={row.name}>{row.name}</strong>
                  <span title={problem || route(d, row)} className={problem ? "warn" : ""}>
                    {problem || route(d, row)}
                  </span>
                </div>
                <span className={"status " + s.state}>
                  {s.hidden ? tr("hidden · ") : ""}
                  {blocked
                    ? tr("Needs attention")
                    : s.state === "running" && row.trigger === "manual"
                      ? s.busy
                        ? tr("Working")
                        : tr("Ready")
                      : s.state === "waiting"
                        ? zh
                          ? "等待前台"
                          : "Waiting"
                        : tr(s.state)}
                </span>
                <div className="tools">
                  {d.following ? (
                    <small>{zh ? "自动切换" : "Automatic"}</small>
                  ) : blocked ? (
                    <button className="run" onClick={() => repair(row)}>
                      {missing
                        ? tr("Restore")
                        : String(blocked).includes("managed Python")
                          ? zh
                            ? "准备环境"
                            : "Runtime"
                          : String(blocked).includes("revoked")
                            ? zh
                              ? "插件库"
                              : "Library"
                            : tr("Fix settings")}
                    </button>
                  ) : (
                    <>
                      {row.trigger === "manual" && (
                        <button
                          className="run"
                          disabled={s.state !== "running" || s.busy}
                          onClick={() => void request({ op: "trigger", id })}
                        >
                          {s.busy ? tr("Running…") : tr("Run once")}
                        </button>
                      )}
                      {row.target &&
                        btn(
                          s.hidden ? "hide" : "show",
                          s.hidden ? tr("Show layer") : tr("Hide layer · input continues"),
                          () => void request({ op: "visibility", id, hidden: !s.hidden }),
                          !on || s.state === "waiting",
                        )}
                      {on
                        ? btn("pause", tr("Pause ") + row.name, () => void request({ op: "pause", id }))
                        : btn("play", tr("Start ") + row.name, () => start(row))}
                      {btn(
                        "stop",
                        tr("Stop ") + row.name,
                        () => void request({ op: "stop", id }),
                        !on && s.state !== "paused" && !d.approved.includes(id),
                      )}
                      {btn(
                        "settings",
                        tr("Settings for ") + row.name,
                        () => edit(row),
                        !d.plugins.some((p) => p.name === row.plugin),
                      )}
                    </>
                  )}
                  {btn("more", tr("Manage ") + row.name, () =>
                    open({ mode: "manage", title: row.name, instance: row, args: { idx } }),
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </main>
      <footer>
        <i className={running.length > waiting ? "ready" : "off"} />
        {d.hiddenAll && <b className="warn">{zh ? "图层已隐藏" : "Layers hidden"}</b>}
        {running.length - waiting}
        {tr(" active")}
        {waiting > 0 && (
          <span>
            {waiting}
            {zh ? " 等待前台" : " waiting"}
          </span>
        )}
        <span>
          {withAccess.length ? withAccess.length + tr(" with pixel access") : tr("No screen input")}
        </span>
        <button onClick={() => open({ mode: "diagnostics", title: tr("Activity & diagnostics") })}>
          {d.events[d.events.length - 1]?.message ?? (zh ? "诊断" : "Diagnostics")}
        </button>
      </footer>
      {panel && (
        <Modal key={panel.mode} title={panel.title} close={close}>
          {panel.mode === "preferences" && (
            <Preferences
              data={d}
              send={request}
              bindings={bindings}
              setBindings={setBindings}
              release={release}
              setRelease={setRelease}
              initial={panel.args?.page as string | undefined}
              refresh={() => {
                open({ ...panel, title: zh ? "宿主设置" : "Preferences" });
              }}
            />
          )}
          {panel.mode === "center" && (
            <PluginCenter
              data={d}
              restore={c?.plugin}
              send={request}
              add={(p) => {
                report("");
                search("");
                edit(c?.plugin === p.name ? c : defaultInstance(d, p, selectedKey));
              }}
            />
          )}
          {panel.mode === "issues" && (
            <>
              <p>
                {tr("Fix the files below and rescan. Running instances keep using their loaded code.")}
              </p>
              {d.issues?.map((i, index) => (
                <div className="permissions" key={index}>
                  <strong>{i.name}</strong>
                  {i.message}
                  {i.repair && (
                    <button
                      className="warn"
                      onClick={() => void request({ op: "quarantine", plugin: i.repair })}
                    >
                      {zh ? "备份损坏记录并允许重新安装" : "Back up bad record and allow reinstall"}
                    </button>
                  )}
                </div>
              ))}
              <div className="actions">
                {d.desktop?.developer !== false && (
                  <button onClick={() => void invoke("open_plugins").catch((e) => report(String(e)))}>
                    {tr("Open plugins folder")}
                  </button>
                )}
                <button className="primary" onClick={() => void confirm({ op: "scan" })}>
                  {tr("Rescan plugins")}
                </button>
              </div>
            </>
          )}
          {panel.mode === "editor" && c && !plugin && (
            <p className="warn">
              {zh ? "插件已变更，请重新打开。" : "Plugin changed. Reopen the editor."}
            </p>
          )}
          {panel.mode === "editor" && c && plugin && (
            <Editor data={d} initial={c} error={error} p={plugin} send={request} close={close} />
          )}
          {panel.mode === "layout" && c && <Layout data={d} initial={c} send={request} close={close} />}
          {panel.mode === "manage" && c && (
            <>
              <Permissions data={d} c={c} />
              {!plugin && (
                <button className="primary" onClick={() => repair(c)}>
                  {tr("Find or import plugin")}
                </button>
              )}
              {state(c.id).error && <p className="warn">{state(c.id).error}</p>}
              {plugin && !plugin.digest && d.desktop?.developer && (
                <details open={!!state(c.id).error}>
                  <summary>{zh ? "开发与打包" : "Develop and package"}</summary>
                  <p>
                    {zh
                      ? "在开发目录的上一级使用 PowerShell。仅对可信 Python 代码运行回放。"
                      : "Use PowerShell one level above the plugin folder. Replay only trusted Python code."}
                  </p>
                  <code className="cli">
                    {[
                      "check",
                      ...(plugin.runtime === "html" ? [] : ["replay"]),
                      ...(plugin.api === 1 ? ["pack"] : []),
                    ].map((op) => (
                      <span key={op}>
                        python sdk/hud.py {op} &apos;{plugin.path.replace(/'/g, "''")}&apos;
                        {op === "replay" && " --profile"}
                        <br />
                      </span>
                    ))}
                  </code>
                </details>
              )}
              {d.desktop?.developer &&
                plugin?.api === 1 &&
                !plugin.digest &&
                state(c.id).state === "running" &&
                !d.following && (
                  <div className="permissions">
                    <label className="setting-row">
                      <input
                        type="checkbox"
                        checked={!!d.watching?.includes(c.id)}
                        onChange={(e) =>
                          void request({ op: "watch", id: c.id, enabled: e.target.checked })
                        }
                      />
                      {zh ? "热重载此实例" : "Hot reload this instance"}
                    </label>
                    {zh
                      ? "入口文件保存后会重新执行本地代码。仅用于可信目录，停止后关闭。"
                      : "Saving an entry file reruns local code. Use trusted folders only. Stops with this instance."}
                  </div>
                )}
              <div className="menu">
                <button disabled={!plugin} onClick={() => edit(c)}>
                  {tr("Settings")}
                </button>
                <button
                  disabled={!plugin}
                  onClick={() =>
                    edit({
                      ...c,
                      id: 0,
                      name: availableName(d, c.name.slice(0, 48) + (zh ? " 副本" : " copy")),
                      ...(plugin?.runtime !== "html" && plugin?.input === "none" && c.target
                        ? nextAnchor(d, c.target)
                        : {}),
                    })
                  }
                >
                  {tr("Duplicate")}
                </button>
                {c.target && (
                  <button
                    onClick={() => open({ mode: "layout", title: tr("Position layer"), instance: c })}
                  >
                    {tr("Position layer")}
                  </button>
                )}
                {[1, -1].map((dir) => {
                  const index = Number(panel.args?.idx) + dir;
                  return (
                    <button
                      key={dir}
                      disabled={index < 0 || index >= rows.length}
                      onClick={() => void confirm({ op: "move", id: c.id, index })}
                    >
                      {dir > 0 ? tr("Move up") : tr("Move down")}
                    </button>
                  );
                })}
                <button
                  className="warn"
                  onClick={() =>
                    open({ mode: "remove", title: tr("Remove ") + c.name + "?", instance: c })
                  }
                >
                  {tr("Remove")}
                </button>
              </div>
            </>
          )}
          {panel.mode === "remove" && c && (
            <>
              <p>{tr("Stop this instance and delete its settings from the scene.")}</p>
              <button className="primary" onClick={() => void confirm({ op: "remove", id: c.id })}>
                {tr("Remove instance")}
              </button>
            </>
          )}
          {panel.mode === "approve" && (
            <>
              {!c && ready.length !== pending.length && (
                <div className="notice">
                  <strong>
                    {pending.length - ready.length}
                    {tr(" skipped · needs attention")}
                  </strong>
                  {pending
                    .filter((row) => d.blocked?.[row.id])
                    .map((row) => (
                      <button className="link" key={row.id} onClick={() => repair(row)}>
                        {row.name} · {d.blocked?.[row.id]}
                      </button>
                    ))}
                </div>
              )}
              {(c ? [c] : ready).map((row) => (
                <Permissions key={row.id} c={row} data={d} />
              ))}
              {(c || ready.length > 0) && (
                <>
                  <p className="warn">
                    {tr(
                      "Only run trusted plugins. HTML pages run scripts. Python plugins can access files and the network.",
                    )}
                  </p>
                  <button
                    className="primary"
                    onClick={() =>
                      void confirm(
                        c
                          ? { op: "start", id: c.id, approve: true }
                          : { op: "start_all", approve: true, ids: ready.map((row) => row.id) },
                      )
                    }
                  >
                    {c || pending.length === ready.length
                      ? tr("Allow & start")
                      : tr("Start ") + ready.length + (zh ? " 个就绪实例" : " ready")}
                  </button>
                </>
              )}
            </>
          )}
          {panel.mode === "scene" && <SceneRules data={d} send={request} done={confirm} />}
          {panel.mode === "scene" && !d.following && (
            <>
              <label>
                {tr("Scene name")}
                <input
                  value={sceneName}
                  maxLength={48}
                  placeholder={scenes[active].name}
                  onChange={(e) => nameScene(e.target.value)}
                />
              </label>
              <div className="actions">
                <button disabled={scenes.length < 2} onClick={() => scene("delete")}>
                  {tr("Delete current")}
                </button>
                <button disabled={!sceneName} onClick={() => scene("rename")}>
                  {tr("Rename")}
                </button>
                <button className="primary" disabled={!sceneName} onClick={() => scene("create")}>
                  {tr("Create scene")}
                </button>
              </div>
            </>
          )}
          {panel.mode === "switch" && (
            <>
              <p>
                {tr("Running instances will stop.")}{" "}
                {panel.args?.action === "delete"
                  ? tr("All saved settings in this scene will be removed.")
                  : tr("Your settings stay saved.")}
              </p>
              <button className="primary" onClick={() => void confirm(panel.args!)}>
                {tr("Continue")}
              </button>
            </>
          )}
          {panel.mode === "bridge" && (
            <>
              <p>
                {tr(
                  "Local programs running as your user can view display layout, instance status and event text, control approved instances and display temporary notes. Access ends when the app closes.",
                )}
              </p>
              <button
                className="primary"
                onClick={() => void confirm({ op: "bridge", enabled: !d.bridge })}
              >
                {d.bridge ? tr("Disable access") : tr("Enable local MCP")}
              </button>
            </>
          )}
          {panel.mode === "diagnostics" && (
            <>
              <button className="primary" onClick={() => exportDiagnostics(d)}>
                {zh ? "导出匿名诊断" : "Export diagnostics"}
              </button>
              <p>
                {zh
                  ? "仅导出显示器尺寸、运行状态及性能计数，不含画面、名称、事件内容或设置。"
                  : "Includes dimensions and counters only. Excludes pixels, names, messages and settings."}
              </p>
              {d.displays.map((m) => (
                <p key={m.key}>
                  {tr("Display ")}
                  {m.id + 1} · {d.counts[m.key] ?? 0}
                  {tr(" captures")}
                  {d.rendering?.[m.key] && (
                    <small className="capture-stats">
                      {zh ? "图层提交 " : "Layer updates "}
                      {d.rendering[m.key].submitted}
                      {zh ? " · 复用 " : " · reused "}
                      {d.rendering[m.key].reused}
                    </small>
                  )}
                  {d.telemetry?.[m.key] && (
                    <small className="capture-stats">
                      {d.telemetry[m.key].backend} · {d.telemetry[m.key].width} ×{" "}
                      {d.telemetry[m.key].height} · {zh ? "读取" : "read"} {d.telemetry[m.key].read} ms ·{" "}
                      {zh ? "裁剪" : "crop"} {d.telemetry[m.key].crop} ms · p95 {d.telemetry[m.key].p95}{" "}
                      ms
                    </small>
                  )}
                </p>
              ))}
              {rows.map((row) => {
                const s = state(row.id);
                return (
                  <div className="permissions" key={row.id}>
                    <strong>
                      {row.name} · {tr(s.state)}
                    </strong>
                    <div>
                      {s.delivered ?? 0}
                      {tr(" inputs · ")}
                      {s.bytes ?? 0}
                      {tr(" bytes · ")}
                      {s.latency ?? 0}
                      {tr(" ms worker ·")} {s.endToEnd ?? 0}
                      {zh ? " ms 至处理完成 · " : " ms request to result · "}
                      {s.skipped ?? 0}
                      {tr(" skipped · ")}
                      {s.stale ?? 0}
                      {tr(" expired")}
                    </div>
                    {s.pageState && (
                      <div className={s.pageState === "frame" ? "" : "warn"}>
                        {s.pageState === "frame"
                          ? zh
                            ? "页面已响应首帧，仍可能被其他窗口遮挡"
                            : "First frame acknowledged · may still be obscured"
                          : s.pageState === "error"
                            ? zh
                              ? "页面脚本出错，请停止后重新启动"
                              : "Page error · stop and restart the layer"
                            : zh
                              ? "尚未收到页面回执，请检查是否被遮挡"
                              : "No page response · check for occlusion"}
                      </div>
                    )}
                    {s.last != null && (
                      <div>
                        {tr("Last success ")}
                        {Math.floor((d.now - s.last) / 1000)}
                        {tr("s ago")}
                      </div>
                    )}
                    {s.error}
                  </div>
                );
              })}
              <h2>
                {tr("Events · ")}
                {d.dropped}
                {tr(" evicted")}
              </h2>
              {[...d.events].reverse().map((e, i) => (
                <p key={i}>
                  {rows.find((row) => row.id === e.id)?.name ?? "#" + e.id} · {e.message}
                </p>
              ))}
              {!d.events.length && "No events yet."}
            </>
          )}
          {error && panel.mode !== "editor" && (
            <p className="warn" role="status">
              {error}
            </p>
          )}
        </Modal>
      )}
      {error && !panel && (
        <div role="alert" onClick={() => report("")}>
          {error}
        </div>
      )}
    </div>
  );
}
export default App;
