import { invoke } from "@tauri-apps/api/core";
import type { Rect } from "./host";

const [w, h] = (window as Window & { screenHudSize?: number[] }).screenHudSize ?? [
  innerWidth,
  innerHeight,
];
const box = document.querySelector("div")!;
const hint = document.querySelector("output")!;
let start: { x: number; y: number; id: number } | undefined;
let finished = false;
const moving = !!(window as Window & { positionMode?: boolean }).positionMode;
import { zh as chinese } from "./i18n";
if (moving) {
  document.body.classList.add("moving");
  hint.textContent = chinese
    ? "拖动定位 · 松开应用 · 右键取消"
    : "Drag to position · Release to apply · Right-click to cancel";
} else if (chinese) hint.textContent = "拖动框选 · 右键取消";
let last = "";
let busy = false;
let queued: Rect | undefined;
async function preview() {
  if (busy || finished || !queued) return;
  busy = true;
  const point = queued;
  queued = undefined;
  try {
    await invoke("preview_anchor", { x: point.x, y: point.y });
  } catch {
    finish(null);
  } finally {
    busy = false;
    if (queued) void preview();
  }
}
function finish(region: Rect | null) {
  if (finished) return;
  finished = true;
  void invoke("finish_selection", { region });
}
const point = (e: PointerEvent) => ({
  x: Math.min(w, Math.max(0, Math.round((e.clientX * w) / innerWidth))),
  y: Math.min(h, Math.max(0, Math.round((e.clientY * h) / innerHeight))),
});
function update(e: PointerEvent) {
  if (!start || e.pointerId !== start.id) return;
  const p = point(e);
  if (moving) {
    const x = Math.round((p.x / w) * 100),
      y = Math.round((p.y / h) * 100);
    const result = { x, y, width: 1, height: 1 };
    const text = x + "% · " + y + "%";
    if (last !== text) {
      last = text;
      box.style.left = x + "%";
      box.style.top = y + "%";
      box.hidden = false;
      hint.textContent =
        text + (chinese ? " · 松开应用 · 右键取消" : " · Release to apply · Right-click to cancel");
      hint.style.top = y < 18 ? "calc(100% - 60px)" : "18px";
      queued = result;
      void preview();
    }
    return result;
  }
  const x = Math.min(w - 1, start.x, p.x),
    y = Math.min(h - 1, start.y, p.y);
  const width = Math.max(1, Math.abs(start.x - p.x)),
    height = Math.max(1, Math.abs(start.y - p.y));
  Object.assign(box.style, {
    left: (x / w) * 100 + "%",
    top: (y / h) * 100 + "%",
    width: (width / w) * 100 + "%",
    height: (height / h) * 100 + "%",
  });
  box.hidden = false;
  hint.textContent =
    width + " × " + height + " px · (" + x + ", " + y + (chinese ? ") · Esc 取消" : ") · Esc to cancel");
  hint.style.top = y < h / 6 ? "calc(100% - 60px)" : "18px";
  return { x, y, width, height };
}
const cancel = document.querySelector("button")!;
if (chinese) cancel.textContent = "取消";
cancel.addEventListener("click", () => finish(null));
cancel.addEventListener("pointerdown", (e) => e.stopPropagation());
window.addEventListener("pointerdown", (e) => {
  if (e.button !== 0 || start) return;
  document.body.setPointerCapture(e.pointerId);
  document.body.classList.add("dragging");
  start = { ...point(e), id: e.pointerId };
  update(e);
});
window.addEventListener("pointermove", update);
window.addEventListener("pointerup", (e) => {
  const r = update(e);
  if (r) finish(r);
});
window.addEventListener("pointercancel", () => finish(null));
window.addEventListener("contextmenu", (e) => {
  e.preventDefault();
  finish(null);
});
function cancelOnEscape(e: KeyboardEvent) {
  if (e.key === "Escape" || e.code === "Escape") {
    e.preventDefault();
    finish(null);
  }
}
window.addEventListener("keydown", cancelOnEscape, true);
window.addEventListener("keyup", cancelOnEscape, true);

window.requestAnimationFrame(() => {
  void invoke("picker_ready").then(() => cancel.focus({ preventScroll: true }));
});
