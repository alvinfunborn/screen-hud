import { tr, pluginLabel } from "./i18n";
export type Rect = { x: number; y: number; width: number; height: number };
export type Display = Rect & { id: number; key: string; scale_factor: number };
export type Settings = Record<string, string | number | boolean>;
export type Field = {
  type: "integer" | "number" | "string" | "boolean";
  title: string;
  default: Settings[string];
  group?: string;
  description?: string;
  order?: number;
  format?: "slider" | "color";
  minimum?: number;
  maximum?: number;
  step?: number;
  maxLength?: number;
  enum?: string[];
};

function accepts(f: Field, v: Settings[string]) {
  if (f.type === "boolean") return typeof v === "boolean";
  if (f.type === "string")
    return (
      typeof v === "string" &&
      Array.from(v).length <= (f.maxLength ?? 256) &&
      (!f.enum || f.enum.includes(v)) &&
      (f.format !== "color" || /^#[0-9a-f]{6}$/i.test(v))
    );
  if (
    typeof v !== "number" ||
    !Number.isFinite(v) ||
    v < (f.minimum ?? -1e9) ||
    v > (f.maximum ?? 1e9) ||
    (f.type === "integer" && !Number.isInteger(v))
  )
    return false;
  const index = (v - (f.minimum ?? 0)) / (f.step ?? 1);
  return !f.step || Math.abs(index - Math.round(index)) < 1e-6;
}

export function defaultsFor(p: Plugin, previous: Settings = {}): Settings {
  return Object.fromEntries([
    ...Object.entries(p.options ?? {}).map(([k, v]) => [
      k,
      v.some((item) => item === previous[k]) ? previous[k] : v[0],
    ]),
    ...Object.entries(p.settings ?? {}).map(([k, f]) => [
      k,
      accepts(f, previous[k]) ? previous[k] : f.default,
    ]),
  ]);
}

export type Plugin = {
  settings?: Record<string, Field>;
  id?: string;
  title?: string;
  digest?: string;
  previous?: string;
  runtime?: "html" | "python" | "python-html";
  name: string;
  path: string;
  description: string;
  api: number;
  version: string;
  trigger: string;
  interval: number;
  input: string;
  output: string;
  network: string[];
  files: string[];
  resources?: Record<string, { source: string; path: string; sha256: string; bytes: number }>;
  dependencies: string[];
  options: Record<string, string[]>;
};
export type Instance = {
  zoom?: number;
  application?: string;
  name: string;
  plugin: string;
  id: number;
  source: string | null;
  target: string | null;
  region: Rect | null;
  trigger: string;
  interval: number;
  scale: number;
  x: number;
  y: number;
  settings: Settings;
};
export type State = {
  state: string;
  error?: string;
  hidden?: boolean;
  busy?: boolean;
  pixels?: boolean;
  hasLayer?: boolean;
  pageState?: "frame" | "error" | "timeout" | null;
  delivered?: number;
  interval?: number;
  stale?: number;
  skipped?: number;
  last?: number;
  endToEnd?: number;
  latency?: number;
  bytes?: number;
};
export type Snapshot = {
  rendering?: Record<string, { submitted: number; reused: number }>;
  telemetry?: Record<
    string,
    { backend: string; read: number; crop: number; p95: number; width: number; height: number }
  >;
  desktop?: { developer: boolean; budget: string; exclude: boolean; sync: boolean; updates: boolean };
  lastSync?: number;
  policyInvalid?: boolean;
  revision: number;
  watching?: number[];
  developerFolder?: string;
  needsSetup?: string[];
  following?: boolean;
  hiddenAll?: boolean;
  recentExclusive?: boolean;
  revoked?: string[];
  recovery?: string;
  partial?: boolean;
  blocked?: Record<number, string>;
  now: number;
  displays: Display[];
  plugins: Plugin[];
  issues?: { name: string; message: string; repair?: string }[];
  approved: number[];
  bridge: boolean;
  states: Record<number, State>;
  counts: Record<string, number>;
  defaultScale: number;
  library: { active: number; scenes: { name: string; application?: string; instances: Instance[] }[] };
  events: { id: number; time: number; message: string }[];
  dropped: number;
};
export type Command = (request: Record<string, unknown>) => Promise<boolean>;

export function displayLabel(d: Snapshot, key: string | null) {
  const m = d.displays.find((m) => m.key === key);
  return m ? tr("Display ") + (m.id + 1) : tr("Disconnected");
}
export function route(d: Snapshot, c: Instance) {
  const p = d.plugins.find((p) => p.name === c.plugin);
  const input = c.source
    ? displayLabel(d, c.source) +
      (c.region ? tr(" · region") : p?.input === "geometry" ? tr(" · size") : "")
    : tr("No capture");
  return (
    (c.application ? c.application.split(/[\\/]/).pop() + " · " : "") +
    input +
    " → " +
    (c.target ? displayLabel(d, c.target) : p?.output === "events" ? tr("Events") : tr("Background"))
  );
}
export function nextAnchor(d: Snapshot, target: string | null) {
  const rows = d.library.scenes[d.library.active].instances.filter((r) => r.target === target);
  for (const x of [98, 2, 50])
    for (const y of [3, 11, 19, 27, 35, 43, 51, 59, 67, 75, 83, 91]) {
      if (!rows.some((r) => Math.abs(r.x - x) < 8 && Math.abs(r.y - y) < 7)) return { x, y };
    }
  return { x: 50, y: 50 };
}
export function availableName(d: Snapshot, name: string) {
  const rows = d.library.scenes[d.library.active].instances;
  const base = Array.from(name).slice(0, 54).join("");
  let label = base,
    i = 2;
  while (rows.some((c) => c.name === label)) label = base + " " + i++;
  return label;
}
export function defaultInstance(d: Snapshot, p: Plugin, key: string | null): Instance {
  const m = d.displays.find((m) => m.key === key) ?? d.displays[0];
  const display = m?.key ?? null;
  return {
    name: availableName(d, pluginLabel(p.title || p.name)),
    plugin: p.name,
    id: 0,
    source: p.input === "none" ? null : display,
    target: p.output === "layer" ? display : null,
    region:
      p.input === "region"
        ? { x: 0, y: 0, width: Math.min(480, m?.width ?? 480), height: Math.min(270, m?.height ?? 270) }
        : null,
    trigger: p.trigger,
    interval: p.runtime === "html" ? 0 : p.api ? Math.max(8, p.interval) : p.interval,
    scale: Math.round(d.defaultScale),
    ...(p.input === "none" && p.output === "layer" && p.runtime !== "html"
      ? nextAnchor(d, display)
      : { x: 50, y: 50 }),
    settings: defaultsFor(p),
  };
}
