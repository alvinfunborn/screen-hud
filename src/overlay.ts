import type { Settings } from "./host";
import { pageDocument, updatePage } from "./page";
import { invoke } from "@tauri-apps/api/core";

type Item = {
  kind: string;
  text: string;
  x?: number;
  y?: number;
  size: number;
  color: string;
  width: number;
  height: number;
};
type Layer = {
  keep?: boolean;
  zoom?: number;
  id: number;
  html?: string;
  legacy?: unknown;
  page?: boolean;
  data?: unknown;
  settings?: Settings;
  factor: number;
  x: number;
  y: number;
  rect: number[];
  width: number;
  height: number;
  items: Item[];
  serial: number;
  hidden: boolean;
};
type View = {
  el: HTMLElement;
  frame?: HTMLIFrameElement;
  loaded?: boolean;
  pageStatus?: string;
  timer?: number;
  layer: Layer;
  last?: number;
  position?: string;
};
const views = new Map<number, View>();

function report(view: View, state: "error" | "frame" | "timeout") {
  if (view.pageStatus === state || view.pageStatus === "error" || views.get(view.layer.id) !== view)
    return;
  view.pageStatus = state;
  clearTimeout(view.timer);
  void invoke("page_status", { id: view.layer.id, state }).catch(() => {});
}
window.addEventListener("message", (event) => {
  if (event.data?.type !== "screenhud:page") return;
  const status = event.data.status;
  if (status !== "error" && status !== "frame") return;
  for (const v of views.values())
    if (v.layer.page && v.frame && event.source === v.frame.contentWindow) report(v, status);
});

// Legacy pages receive the original object after their own load event. Do not expose the host API.
const adapter = `<script>
window.addEventListener("message", function(e) {
  if (e.source !== window.parent || !e.data?.screenhud) return;
  e.stopImmediatePropagation();
  window.setConfig?.({scaleFactor:e.data.factor});
  if(window.__SCREEN_HUD_DELIVER) window.__SCREEN_HUD_DELIVER(e.data.value);
  else window.dispatchEvent(new MessageEvent("message",{data:e.data.value}));
}, true);
</script>`;

function deliver(view: View) {
  if (view.loaded && view.frame && view.layer.page) {
    const { x, y, settings, data, hidden, rect, width, height } = view.layer;
    updatePage(view.frame, { x, y, settings: settings ?? {}, data, hidden, rect, width, height });
    return;
  }
  if (view.loaded && view.layer.legacy !== undefined)
    view.frame?.contentWindow?.postMessage(
      { screenhud: true, value: view.layer.legacy, factor: view.layer.factor },
      "*",
    );
}

function create(layer: Layer) {
  const el = document.createElement("div");
  el.className = "layer";
  const view: View = { el, layer };
  if (layer.html) {
    const frame = document.createElement("iframe");
    frame.setAttribute("sandbox", "allow-scripts");
    view.frame = frame;
    frame.onload = () => {
      view.loaded = true;
      deliver(view);
    };
    frame.tabIndex = -1;
    frame.srcdoc = layer.page ? pageDocument(layer.html) : adapter + layer.html;
    el.append(frame);
  }
  document.body.append(el);
  return view;
}

function draw(view: View) {
  const { layer, el } = view;
  if (view.frame) {
    if (layer.page) {
      if (layer.hidden) {
        clearTimeout(view.timer);
        view.timer = undefined;
      } else if (!view.timer && !view.pageStatus)
        view.timer = window.setTimeout(() => report(view, "timeout"), 8000);
      const position = [layer.x, layer.y, layer.hidden].join("/");
      if (view.last !== layer.serial || position !== view.position) deliver(view);
      view.position = position;
      view.last = layer.serial;
      return;
    }
    el.style.transform = `translate(${layer.x - 50}%,${layer.y - 50}%)`;
    if (view.last !== layer.serial) deliver(view);
    view.last = layer.serial;
    return;
  }
  const [left, top, w, h] = layer.rect;
  const nodes = (layer.items ?? []).map((item) => {
    const node = document.createElement("div");
    const box = item.kind === "box";
    node.className = "item " + (box ? "box" : "text");
    const s = node.style;
    s.color = item.color || "#fff";
    const anchor = item.x == null || item.y == null;
    const x = anchor ? layer.x : left + (w * item.x!) / layer.width + layer.x - 50;
    const y = anchor ? layer.y : top + (h * item.y!) / layer.height + layer.y - 50;
    s.left = x + "%";
    s.top = y + "%";
    if (box) {
      s.width = (w * item.width) / layer.width + "%";
      s.height = (h * item.height) / layer.height + "%";
    } else {
      if (anchor) s.transform = `translate(-${x}%,-${y}%)`;
      s.fontSize = Math.min(160, Math.max(8, Number(item.size) || 20)) + "px";
      node.textContent = String(item.text);
    }
    return node;
  });
  el.replaceChildren(...nodes);
}

function renderLayers(layers: Layer[]) {
  const live = new Set(layers.map((l) => l.id));
  for (const [id, view] of views)
    if (!live.has(id)) {
      clearTimeout(view.timer);
      view.el.remove();
      views.delete(id);
    }
  layers.forEach((layer, index) => {
    const current = views.get(layer.id);
    if (layer.keep && current) {
      if (current.el.style.zIndex !== String(index)) current.el.style.zIndex = String(index);
      return;
    }
    const view = current ?? create(layer);
    views.set(layer.id, view);
    view.layer = layer;
    view.el.hidden = layer.hidden;
    view.el.style.zIndex = String(index);
    view.el.style.transformOrigin = layer.x + "% " + layer.y + "%";
    view.el.style.scale = String((layer.zoom ?? 100) / 100);
    draw(view);
  });
}
Object.assign(window, { renderLayers });
void invoke("overlay_ready");
