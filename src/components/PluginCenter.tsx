import { zh, tr, matchesPlugin, pluginLabel, accessLabel, caption } from "../i18n";
import { Registry, newer, useRegistryBrowser } from "./Registry";
import { invoke } from "@tauri-apps/api/core";
import { useState, useEffect, useRef } from "react";
import { Plugin, Snapshot, Command, Settings, defaultsFor } from "../host";
import { pageDocument, updatePage } from "../page";
import { Icon } from "./Icon";

type Entry = Plugin & { preview?: string };
type Choice = { op: "install" | "rollback" | "uninstall"; plugin: Entry; raw?: string; source?: string };
const query = <T,>(request: Record<string, unknown>) => invoke<T>("host", { request });
const title = (p: Plugin) => pluginLabel(p.title || p.name);

function Preview({ html, settings }: { html: string; settings: Settings }) {
  const frame = useRef<HTMLIFrameElement>(null);
  const send = () => {
    if (frame.current)
      updatePage(frame.current, { settings, x: 50, y: 50, preview: true, hidden: false, data: null });
  };
  useEffect(send, [settings]);
  return (
    <iframe
      ref={frame}
      tabIndex={-1}
      className="page-preview"
      title={tr("Plugin preview")}
      sandbox="allow-scripts"
      srcDoc={pageDocument(html)}
      onLoad={send}
    />
  );
}

export function PagePreview({ plugin, settings }: { plugin: Plugin; settings: Settings }) {
  const [html, show] = useState("");
  const [error, fail] = useState("");
  useEffect(() => {
    if (!plugin.digest) return;
    let active = true;
    void query<Entry[]>({ op: "catalog" })
      .then((entries) => {
        const trusted = entries.find((row) => row.digest === plugin.digest);
        if (active && trusted?.preview) show(trusted.preview);
      })
      .catch((e) => fail(String(e)));
    return () => {
      active = false;
    };
  }, [plugin.digest]);
  return html ? (
    <Preview html={html} settings={settings} />
  ) : (
    <div className="preview-prompt">
      <button
        type="button"
        onClick={() =>
          void query<string>({ op: "preview", plugin: plugin.name })
            .then(show)
            .catch((e) => fail(String(e)))
        }
      >
        {zh ? "运行预览" : "Run preview"}
      </button>
      {error || (zh ? "使用当前设置运行插件页面。" : "Runs the plugin page with these settings.")}
    </div>
  );
}

export default function PluginCenter({
  data,
  restore,
  send,
  add,
}: {
  data: Snapshot;
  restore?: string;
  send: Command;
  add: (p: Plugin) => void;
}) {
  const [catalog, setCatalog] = useState<Entry[]>([]);
  const browser = useRegistryBrowser();
  const [filter, setFilter] = useState("");
  const [tab, setTab] = useState<"discover" | "installed" | "registry">("discover");
  const installed = tab === "installed";
  const [choice, review] = useState<Choice>();
  const [trust, accept] = useState(false);
  const [error, fail] = useState("");
  const [busy, wait] = useState(false);
  const file = useRef<HTMLInputElement>(null);
  useEffect(() => {
    void query<Entry[]>({ op: "catalog" })
      .then(setCatalog)
      .catch((e) => fail(String(e)));
  }, [data.policyInvalid]);
  const local = data.plugins.filter((p) => p.digest);
  const matches = (installed ? local : catalog).filter((p) =>
    restore ? p.name === restore : matchesPlugin(filter, p.name, p.title, p.runtime, p.description),
  );
  const current = (p: Plugin) => data.plugins.find((row) => row.name === p.name);
  const choose = (next?: Choice) => {
    fail("");
    accept(false);
    review(next);
  };
  const reviewFile = async (raw: string, source?: string) => {
    const plugin = await query<Entry>({ op: "inspect", package: raw });
    if (restore && plugin.name !== restore)
      throw Error(tr("Expected ") + restore + tr(". This file contains ") + plugin.name);
    const old = current(plugin);
    if (old && !old.digest)
      throw Error(
        tr("An active development folder uses this ID. Move it out of plugins and rescan first."),
      );
    if (old?.version === plugin.version)
      throw Error(
        tr("Version ") +
          plugin.version +
          tr(" is already installed. Use Installed to add it to your scene."),
      );
    choose({ op: "install", plugin, raw, source });
  };
  const inspect = async (input?: File) => {
    if (!input) return;
    wait(true);
    fail("");
    try {
      if (input.size > 1048576) throw Error(tr("Maximum package size is 1 MiB."));
      const raw = await input.text();
      await reviewFile(raw);
    } catch (e) {
      fail(String(e));
    } finally {
      wait(false);
    }
  };
  const addBundled = async (p: Entry) => {
    if (busy) return;
    wait(true);
    try {
      if (
        await send({ op: "install", plugin: p.name, expected: null, bundled: p.name, digest: p.digest })
      )
        add(p);
    } finally {
      wait(false);
    }
  };
  const apply = async () => {
    if (!choice || busy) return;
    const p = choice.plugin;
    wait(true);
    try {
      if (
        await send({
          op: choice.op,
          plugin: p.name,
          expected: current(p)?.digest ?? null,
          digest: p.digest,
          bundled: choice.raw ? undefined : p.name,
          package: choice.raw,
          trustPython: trust,
        })
      ) {
        choose();
        setFilter("");
        setTab("installed");
      }
    } finally {
      wait(false);
    }
  };
  if (choice) {
    const { op, plugin: p } = choice;
    const old = current(p);
    const users = data.library.scenes.filter((scene) =>
      scene.instances.some((i) => i.plugin === p.name),
    );
    const active = data.library.scenes[data.library.active].instances.filter(
      (i) =>
        i.plugin === p.name &&
        ["running", "starting", "paused", "waiting"].includes(data.states[i.id]?.state),
    );
    const python = op === "install" && p.runtime !== "html";
    const label =
      op === "install"
        ? old
          ? tr("Update")
          : tr("Install")
        : op === "rollback"
          ? tr("Switch version")
          : tr("Uninstall");
    return (
      <>
        <h3>
          {label} {title(p)}
        </h3>
        <div className="permissions">
          <strong>
            {op === "rollback"
              ? p.version + " → " + p.previous
              : op === "install" && old
                ? old.version + " → " + p.version
                : p.version}
          </strong>
          <div>{caption(p.description)}</div>
          {op === "install" && (
            <>
              <div>
                {tr("Source ·")}{" "}
                {choice.source || (choice.raw ? tr("Local file") : tr("Included with Screen HUD"))}
              </div>
              <div>
                {tr("Input · ")}
                {accessLabel(p.input)}
                {tr(" · Output · ")}
                {accessLabel(p.output)}
              </div>
              {!!p.network.length && (
                <div>
                  {tr("Network · ")}
                  {p.network.join(", ")}
                </div>
              )}
              {!!p.files.length && (
                <div>
                  {tr("Files · ")}
                  {p.api === 2
                    ? zh
                      ? "可读取你主动选择的参考图片"
                      : "May read reference images you choose"
                    : p.files.join(", ")}
                </div>
              )}
              {p.resources && (
                <div>
                  {zh ? "插件资源" : "Resources"} · GitHub ·{" "}
                  {(Object.values(p.resources).reduce((sum, r) => sum + r.bytes, 0) / 1048576).toFixed(
                    1,
                  )}{" "}
                  MiB {zh ? "（运行组件另计）" : "(plus runtime and dependencies)"}
                </div>
              )}
              {python && (
                <div>
                  {zh
                    ? "插件在隔离环境中运行，无法直接联网。首次使用可能需要下载组件。"
                    : "Runs in isolation without network access. First use may require a download."}
                </div>
              )}
            </>
          )}
          <details>
            <summary>{zh ? "技术信息" : "Technical details"}</summary>
            <small>
              {p.name} · {p.runtime}
            </small>
            {!!p.dependencies.length && (
              <small>
                {tr("Dependencies · ")}
                {p.dependencies.join(", ")}
              </small>
            )}
            <small>SHA-256 · {p.digest}</small>
            <small>
              {zh
                ? "校验和只验证文件完整性，不能确认作者身份。"
                : "Checksums do not verify the publisher."}
            </small>
          </details>
        </div>
        <p>
          {op === "install"
            ? zh
              ? "安装后不会自动启动。请核对来源。"
              : "Check the source. Installation does not start this plugin."
            : op === "uninstall"
              ? zh
                ? "移除两个版本及参考图片，保留场景设置与已下载的组件。"
                : "Removes both versions and reference images. Scene settings and downloaded components stay on disk."
              : tr("Your scene settings stay saved. Review the new version before starting.")}
        </p>
        {!!users.length && (
          <p>
            {tr("Used in ")}
            {users.length}
            {tr(" scenes · ")}
            {users.map((s) => s.name).join(", ")}
          </p>
        )}
        {!!active.length && (
          <p className="warn">
            {tr("Stop these instances first · ")}
            {active.map((i) => i.name).join(", ")}
            <button
              type="button"
              disabled={busy || data.following}
              onClick={async () => {
                wait(true);
                try {
                  for (const instance of active) {
                    if (!(await send({ op: "stop", id: instance.id }))) break;
                  }
                } finally {
                  wait(false);
                }
              }}
            >
              {zh ? "停止这些实例" : "Stop these instances"}
            </button>
          </p>
        )}
        {python && (
          <label className="trust-check">
            <input type="checkbox" checked={trust} onChange={(e) => accept(e.target.checked)} />
            {zh ? "我信任此来源，允许运行此插件。" : "I trust this source and allow this plugin to run."}
          </label>
        )}
        <div className="actions">
          <button disabled={busy} onClick={() => choose()}>
            {tr("Back")}
          </button>
          <button
            className={op === "uninstall" ? "warn" : "primary"}
            disabled={busy || !!active.length || (python && !trust)}
            onClick={() => void apply()}
          >
            {label}
          </button>
        </div>
      </>
    );
  }
  return (
    <div className="center">
      <div className="library-bar">
        <button
          aria-pressed={tab === "discover"}
          onClick={() => {
            if (tab !== "discover") setFilter("");
            setTab("discover");
          }}
        >
          {tr("Discover")}
        </button>
        <button aria-pressed={tab === "registry"} onClick={() => setTab("registry")}>
          GitHub
        </button>
        <button
          aria-pressed={installed}
          onClick={() => {
            if (!installed) setFilter("");
            setTab("installed");
          }}
        >
          {tr("Installed · ")}
          {local.length}
        </button>
        <input
          ref={file}
          type="file"
          hidden
          accept=".hudplugin"
          onChange={(e) => {
            void inspect(e.target.files?.[0]);
            e.target.value = "";
          }}
        />
        <button disabled={busy} onClick={() => file.current?.click()}>
          <Icon name="plus" />
          {tr("Import .hudplugin")}
        </button>
      </div>
      {error && <p className="warn">{error}</p>}
      {data.policyInvalid && tab !== "registry" && (
        <button className="link" onClick={() => setTab("registry")}>
          {zh ? "连接官方仓库以修复索引" : "Reconnect to the official registry to repair the index"}
        </button>
      )}
      {restore && (
        <p>
          {tr("Restore ")}
          {restore}
          {tr(" to use the saved settings for this instance.")}
        </p>
      )}
      {tab === "registry" ? (
        <Registry
          browser={browser}
          plugins={data.plugins}
          restore={restore}
          inspect={reviewFile}
          add={add}
        />
      ) : (
        <>
          <p>
            {installed
              ? zh
                ? "选择插件添加到当前场景。"
                : "Pick a plugin to add to this scene."
              : zh
                ? "内置演示无需联网或截图。更多插件请打开 GitHub。"
                : "Try the demo offline without screen capture. Open GitHub for more plugins."}
          </p>
          {installed && !local.length && (
            <div className="empty">{tr("Install a plugin from Discover or import a file.")}</div>
          )}
          {restore && !(installed ? local : catalog).some((p) => p.name === restore) && (
            <div className="empty">
              {tr("No matching plugin here. Try GitHub or import its .hudplugin file.")}
            </div>
          )}
          {!restore && (
            <input
              type="search"
              aria-label={zh ? "搜索插件库" : "Search library"}
              placeholder={zh ? "搜索插件名称或功能" : "Search by name or feature"}
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
            />
          )}
          {!restore && filter && !matches.length && (
            <p role="status">{zh ? "没有匹配的插件" : "No matching plugins"}</p>
          )}
          {matches.map((p: Entry) => {
            const existing = current(p);
            const bundled = catalog.find((row) => row.digest === p.digest);
            const preview = bundled?.preview;
            const defaults = defaultsFor(p);
            return (
              <div className="package-row" key={p.name}>
                {preview &&
                !data.revoked?.includes(p.digest!) &&
                (!existing || existing.digest === p.digest) ? (
                  <Preview html={preview} settings={defaults} />
                ) : (
                  <Icon name={p.runtime === "html" ? "html" : "plugin"} />
                )}
                <div className="package-info">
                  <strong>{title(p)}</strong> <small>{p.version}</small>
                  <p>{caption(p.description)}</p>
                  {!installed && existing && existing.digest !== p.digest && (
                    <p className="warn">
                      {tr("Active source · ")}
                      {existing.digest ? tr("Installed package") : tr("Development folder")} ·{" "}
                      {existing.version}
                    </p>
                  )}
                  {installed && (
                    <div className="package-actions">
                      {p.previous && (
                        <button onClick={() => choose({ op: "rollback", plugin: p })}>
                          {tr("Switch to ")}
                          {p.previous}
                        </button>
                      )}
                      <button onClick={() => choose({ op: "uninstall", plugin: p })}>
                        {tr("Uninstall")}
                      </button>
                    </div>
                  )}
                </div>
                {data.revoked?.includes(p.digest!) ? (
                  <span className="warn">{zh ? "已撤回" : "Revoked"}</span>
                ) : existing &&
                  (installed ||
                    existing.digest === p.digest ||
                    !newer(p.version, existing.version) ||
                    !existing.digest) ? (
                  <button className="primary" onClick={() => add(existing)}>
                    {restore ? tr("Review settings") : tr("Add to scene")}
                  </button>
                ) : !restore && !installed && !existing && p.runtime === "html" && p.input === "none" ? (
                  <button
                    className="primary"
                    disabled={busy || data.policyInvalid}
                    onClick={() => void addBundled(p)}
                  >
                    {zh ? "安装并设置" : "Install & customize"}
                  </button>
                ) : (
                  <button className="primary" onClick={() => choose({ op: "install", plugin: p })}>
                    {existing ? tr("Review version") : tr("Review")}
                  </button>
                )}
              </div>
            );
          })}
        </>
      )}
    </div>
  );
}
