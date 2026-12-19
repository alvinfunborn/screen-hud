import { zh, tr } from "../i18n";
import { useEffect, useRef, useState } from "react";
import { Snapshot, Instance } from "../host";

export default function DisplayMap({
  data,
  instances,
  selected,
  select,
}: {
  data: Snapshot;
  instances: Instance[];
  selected: string | null;
  select: (key: string | null) => void;
}) {
  const viewport = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ width: 0, height: 0 });
  useEffect(() => {
    const observer = new ResizeObserver(([entry]) => setSize(entry.contentRect));
    observer.observe(viewport.current!);
    return () => observer.disconnect();
  }, []);
  const ms = data.displays;
  const x = Math.min(...ms.map((m) => m.x)),
    y = Math.min(...ms.map((m) => m.y));
  const w = Math.max(...ms.map((m) => m.x + m.width)) - x,
    h = Math.max(...ms.map((m) => m.y + m.height)) - y;
  const scale = Math.min(size.width / w, size.height / h);
  return (
    <div className="map" ref={viewport}>
      {!ms.length && <p>{tr("No displays connected")}</p>}
      {ms.map((m) => {
        const active = instances.filter((c) => data.states[c.id]?.state === "running");
        const layers = active.filter(
          (c) =>
            !data.hiddenAll &&
            c.target === m.key &&
            data.states[c.id]?.hasLayer !== false &&
            !data.states[c.id]?.hidden,
        ).length;
        const captures = active.filter(
          (c) =>
            c.source === m.key &&
            (data.states[c.id]?.pixels ??
              data.plugins.find((p) => p.name === c.plugin)?.input !== "geometry") &&
            (c.trigger !== "manual" || data.states[c.id]?.busy),
        );
        return (
          <button
            key={m.key}
            className="screen"
            aria-pressed={selected === m.key}
            title={`${tr("Display")} ${m.id + 1} · ${Math.round(m.scale_factor * 100)}% · ${data.counts[m.key] ?? 0} ${tr("captures")}\n${captures.map((c) => c.name).join(", ")}`}
            onClick={() => select(m.key === selected ? null : m.key)}
            style={{
              left: (size.width - w * scale) / 2 + (m.x - x) * scale,
              top: (size.height - h * scale) / 2 + (m.y - y) * scale,
              width: m.width * scale,
              height: m.height * scale,
            }}
          >
            <span className="number">{m.id + 1}</span>
            <span className="resolution">
              {m.width} × {m.height}
            </span>
            <span className="action">
              {!!captures.length && <i title={tr("Pixel input enabled")} />}
              {layers} {zh ? "个图层" : layers === 1 ? "layer" : "layers"}
            </span>
          </button>
        );
      })}
    </div>
  );
}
