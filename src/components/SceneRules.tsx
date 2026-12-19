import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Command, Snapshot } from "../host";
import { zh } from "../i18n";
import { Permissions } from "./Editor";

export function SceneRules({ data, send, done }: { data: Snapshot; send: Command; done: Command }) {
  const { scenes, active } = data.library;
  const current = scenes[active];
  const [apps, setApps] = useState<string[]>([]);
  const [path, select] = useState(current.application ?? "");
  const [review, setReview] = useState(false);
  const [error, setError] = useState("");
  const bound = scenes.filter((s) => s.application);
  async function refresh() {
    try {
      setApps(await invoke<string[]>("host", { request: { op: "applications" } }));
      setError("");
    } catch (e) {
      setError(String(e));
    }
  }
  useEffect(() => {
    void refresh();
  }, []);
  if (data.following)
    return (
      <button onClick={() => void done({ op: "stop_all" })}>
        {zh ? "停止自动切换" : "Stop automatic switching"}
      </button>
    );
  const saved = path === (current.application ?? "");
  return (
    <section className="scene-rules">
      <h3>{zh ? "按前台应用切换" : "Switch with foreground app"}</h3>
      <label>
        {zh ? "当前场景的应用" : "App for this scene"}
        <select
          value={path}
          onChange={(e) => {
            select(e.target.value);
            setReview(false);
          }}
        >
          <option value="">{zh ? "仅手动切换" : "Manual only"}</option>
          {path && !apps.includes(path) && <option value={path}>{path}</option>}
          {apps.map((a) => (
            <option key={a} value={a}>
              {a.split("\\").pop()} · {a}
            </option>
          ))}
        </select>
      </label>
      {error && <p role="alert">{error}</p>}
      <div className="actions">
        <button onClick={() => void refresh()}>{zh ? "刷新应用" : "Refresh apps"}</button>
        <button
          disabled={saved}
          onClick={() => void send({ op: "scene", action: "bind", application: path || null })}
        >
          {zh ? "保存绑定" : "Save binding"}
        </button>
      </div>
      {bound.length > 0 && (
        <>
          {bound.map((s) => (
            <div key={s.name} className="scene-rule">
              <strong>{s.name}</strong> · {s.application?.split("\\").pop()} · {s.instances.length}
              {review && (
                <>
                  <small>{s.application}</small>
                  {s.instances.map((c) => (
                    <Permissions key={c.id} data={data} c={c} />
                  ))}
                </>
              )}
            </div>
          ))}
          {review && (
            <p>
              {zh
                ? "将停止当前任务并断开外部控制。本次运行期间，匹配时启动以上插件，切出即停止。点击全部停止可退出自动切换。"
                : "This stops current tasks and disconnects external control. Matching apps start the listed instances until focus changes. Stop all ends automatic switching for this session."}
            </p>
          )}
          <button
            className="primary"
            disabled={!saved}
            onClick={() =>
              review
                ? void done({ op: "follow", approve: true, revision: data.revision })
                : setReview(true)
            }
          >
            {review
              ? zh
                ? "允许并开启自动切换"
                : "Allow automatic switching"
              : zh
                ? "审核自动切换"
                : "Review automatic switching"}
          </button>
        </>
      )}
    </section>
  );
}
