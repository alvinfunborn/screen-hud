import { zh, tr, matchesPlugin, pluginLabel } from "../i18n";
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Plugin } from "../host";

const official = "alvinfunborn/screen-hud-registry";
type Release = {
  title: string;
  id: string;
  runtime: string;
  version: string;
  api: number;
  repository: string;
  sha256: string;
};
export function newer(version: string, current: string) {
  const old = current.split(".");
  for (const [i, part] of version.split(".").entries()) {
    if (Number(part) !== Number(old[i])) return Number(part) > Number(old[i]);
  }
  return false;
}

// The review panel replaces the list. Keep its browsing state in the parent
// until the plugin center closes, without repeating network requests.
export function useRegistryBrowser() {
  const [name, setName] = useState(() => localStorage.getItem("registry") ?? official);
  const [index, show] = useState<Release[]>();
  const [query, search] = useState("");
  const [updatesOnly, filterUpdates] = useState(false);
  return { name, setName, index, show, query, search, updatesOnly, filterUpdates };
}

export function Registry({
  browser,
  plugins,
  restore,
  inspect,
  add,
}: {
  browser: ReturnType<typeof useRegistryBrowser>;
  plugins: Plugin[];
  restore?: string;
  inspect: (raw: string, source: string) => Promise<void>;
  add: (p: Plugin) => void;
}) {
  const mounted = useRef(false);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);
  const { name, setName, index, show, query, search, updatesOnly, filterUpdates } = browser;
  const [status, setStatus] = useState("");
  const [error, fail] = useState("");
  const request = async (entry?: Release) => {
    const repository = name.trim();
    fail("");
    setStatus(entry ? tr("Downloading and checking package…") : tr("Checking index…"));
    try {
      if (entry) {
        const raw = await invoke<string>("registry", {
          repository,
          selection: [entry.id, entry.sha256],
        });
        if (mounted.current) await inspect(raw, entry.repository + tr(" · index ") + repository);
      } else {
        show(undefined);
        const list = await invoke<Release[]>("registry", { repository, selection: null });
        if (!mounted.current) return;
        localStorage.setItem("registry", repository);
        show(list);
      }
    } catch (e) {
      fail(String(e));
    } finally {
      setStatus("");
    }
  };
  const updates = new Set(
    index
      ?.filter((entry) =>
        plugins.some((p) => p.name === entry.id && p.digest && newer(entry.version, p.version)),
      )
      .map((p) => p.id),
  );
  const results = index?.filter((p) =>
    restore
      ? p.id === restore
      : (!updatesOnly || updates.has(p.id)) &&
        matchesPlugin(query, p.title, p.id, p.repository, p.runtime),
  );
  return (
    <>
      <p>
        {name.trim().toLowerCase() === official
          ? zh
            ? "从 GitHub 获取公开目录，同时同步撤回记录。"
            : "Load the public catalog and sync revoked releases."
          : zh
            ? "任何人都可以维护索引。请自行核对来源与权限。"
            : "Anyone can publish an index. Review sources and permissions."}
      </p>
      <form
        className="registry-source"
        onSubmit={(e) => {
          e.preventDefault();
          void request();
        }}
      >
        <input
          aria-label={tr("GitHub repository")}
          placeholder="owner/screen-hud-registry"
          value={name}
          disabled={!!status}
          onChange={(e) => {
            setName(e.target.value);
            search("");
            filterUpdates(false);
            show(undefined);
            fail("");
          }}
        />
        <button className="primary" disabled={!name.trim() || !!status}>
          {index ? tr("Refresh") : tr("Connect")}
        </button>
      </form>
      {name.trim().toLowerCase() !== official && (
        <button
          className="link"
          disabled={!!status}
          onClick={() => {
            setName(official);
            filterUpdates(false);
            show(undefined);
            fail("");
            search("");
          }}
        >
          {zh ? "切回官方仓库" : "Use official registry"}
        </button>
      )}
      {status && <p role="status">{status}</p>}
      {error && (
        <p className="warn" role="status">
          {error}
        </p>
      )}
      {index && !restore && (
        <input
          type="search"
          aria-label={tr("Search index")}
          placeholder={tr("Search by name, ID or repository")}
          value={query}
          onChange={(e) => search(e.target.value)}
        />
      )}
      {index && !restore && (
        <label className="setting-row">
          <input
            type="checkbox"
            checked={updatesOnly}
            onChange={(e) => filterUpdates(e.target.checked)}
          />
          {zh ? "只看可更新插件" : "Updates only"} · {updates.size}
        </label>
      )}
      {results?.length === 0 && <p>{tr("No matching releases.")}</p>}
      {results?.map((r) => {
        const existing = plugins.find((p) => p.name === r.id);
        const reason =
          r.api !== 1 || !["html", "python", "python-html"].includes(r.runtime)
            ? tr("Incompatible")
            : existing && !existing.digest
              ? tr("Local folder")
              : existing && existing.runtime !== r.runtime
                ? tr("Runtime changed")
                : existing?.version === r.version && existing.digest !== r.sha256
                  ? tr("Version conflict")
                  : null;
        const update = existing && newer(r.version, existing.version);
        return (
          <div className="package-row" key={r.id}>
            <div className="package-info">
              <strong>{pluginLabel(r.title)}</strong> <small>{r.version}</small>
              <p>
                {r.id} · {r.runtime} · API {r.api}
                <br />
                {r.repository}
                {existing && tr(" · Installed ") + existing.version}
              </p>
            </div>
            {reason ? (
              <span className="warn">{reason}</span>
            ) : existing && !update ? (
              <button className="primary" onClick={() => add(existing)}>
                {tr("Add to scene")}
              </button>
            ) : (
              <button disabled={!!status} className="primary" onClick={() => void request(r)}>
                {update ? tr("Review update") : tr("Download & review")}
              </button>
            )}
          </div>
        );
      })}
    </>
  );
}
