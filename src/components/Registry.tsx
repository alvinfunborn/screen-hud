import { zh, tr } from "../i18n";
import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Plugin } from "../host";

const official = "alvinfunborn/screen-hud-registry";
type Release = {
  publisher: string;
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

export function Registry({
  plugins,
  restore,
  inspect,
  add,
}: {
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
  const [name, setName] = useState(() => localStorage.getItem("registry") ?? official);
  const [index, show] = useState<Release[]>();
  const [query, search] = useState("");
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
  const results = index?.filter((p) =>
    restore
      ? p.id === restore
      : [p.title, p.id, p.repository].join(" ").toLowerCase().includes(query.toLowerCase()),
  );
  return (
    <>
      <p>
        {name.trim().toLowerCase() === official
          ? zh
            ? "连接时将验证官方索引签名，并同步已撤回的版本。"
            : "Connecting verifies the official index signature and syncs revoked versions."
          : zh
            ? "自定义索引由仓库所有者维护，请核对来源和发布者公钥。"
            : "Custom indexes are maintained by their owners. Check the source and publisher key."}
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
      {results?.length === 0 && <p>{tr("No matching releases.")}</p>}
      {results?.map((r) => {
        const existing = plugins.find((p) => p.name === r.id);
        const reason =
          r.api !== 1 || !["html", "python", "python-html"].includes(r.runtime)
            ? tr("Incompatible")
            : existing && !existing.digest
              ? tr("Local folder")
              : existing?.publisher && existing.publisher !== r.publisher
                ? zh
                  ? "发布者不匹配"
                  : "Publisher mismatch"
                : existing && existing.runtime !== r.runtime
                  ? tr("Runtime changed")
                  : existing?.version === r.version && existing.digest !== r.sha256
                    ? tr("Version conflict")
                    : null;
        const update = existing && newer(r.version, existing.version);
        return (
          <div className="package-row" key={r.id}>
            <div className="package-info">
              <strong>{r.title}</strong> <small>{r.version}</small>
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
