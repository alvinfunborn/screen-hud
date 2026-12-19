import { zh, tr, caption } from "../i18n";
import { defaultsFor, Field, Plugin, Settings } from "../host";

function Control({
  field: f,
  value,
  set,
}: {
  field: Field;
  value: Settings[string];
  set: (value: Settings[string]) => void;
}) {
  const label = { "aria-label": f.title };
  if (f.type === "boolean")
    return (
      <input
        {...label}
        type="checkbox"
        role="switch"
        checked={Boolean(value)}
        onChange={(e) => set(e.target.checked)}
      />
    );
  if (f.enum)
    return (
      <select {...label} value={String(value)} onChange={(e) => set(e.target.value)}>
        {f.enum.map((v) => (
          <option key={v}>{v}</option>
        ))}
      </select>
    );
  if (f.format === "color")
    return (
      <span className="swatch">
        <code>{String(value).toUpperCase()}</code>
        <input {...label} type="color" value={String(value)} onChange={(e) => set(e.target.value)} />
      </span>
    );
  if (f.type === "string")
    return (
      <input
        {...label}
        type="text"
        value={String(value)}
        onChange={(e) => {
          if (Array.from(e.target.value).length <= (f.maxLength ?? 256)) set(e.target.value);
        }}
      />
    );
  const slider = f.format === "slider";
  return (
    <span className="quantity">
      <input
        {...label}
        type={slider ? "range" : "number"}
        required
        min={f.minimum ?? (f.step ? -Math.floor(1e9 / f.step) * f.step : -1e9)}
        max={f.maximum ?? 1e9}
        step={f.step ?? (f.type === "integer" ? 1 : "any")}
        value={String(value)}
        onChange={(e) => set(e.target.value === "" ? "" : e.target.valueAsNumber)}
      />
      {slider && <output>{value}</output>}
    </span>
  );
}

export function PluginSettings({
  plugin,
  values,
  onChange,
}: {
  plugin: Plugin;
  values: Settings;
  onChange: (v: Settings) => void;
}) {
  const fields = Object.entries(plugin.settings ?? {}).sort(
    ([, a], [, b]) => (a.order ?? 100) - (b.order ?? 100),
  );
  if (!fields.length) return null;
  const groups = new Map<string, typeof fields>();
  for (const pair of fields) {
    const group = caption(pair[1].group || "") || (zh ? "插件设置" : "Plugin settings");
    if (!groups.has(group)) groups.set(group, []);
    groups.get(group)!.push(pair);
  }
  return (
    <div className="plugin-settings">
      {Array.from(groups, ([name, rows]) => (
        <div key={name} role="group" aria-label={name}>
          <h4>{name}</h4>
          {rows.map(([key, f]) => (
            <label className={"setting " + (f.format || f.type)} key={key}>
              <span>{caption(f.title)}</span>
              <Control
                field={{ ...f, title: caption(f.title) }}
                value={values[key]}
                set={(value) => onChange({ ...values, [key]: value })}
              />
              {f.description && <small>{caption(f.description)}</small>}
            </label>
          ))}
        </div>
      ))}
      <button type="button" className="link" onClick={() => onChange(defaultsFor(plugin))}>
        {tr("Reset plugin defaults")}
      </button>
    </div>
  );
}
