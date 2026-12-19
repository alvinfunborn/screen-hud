import type { Settings } from "./host";
// Both the preview and the desktop load the author's own document. The IPC surface stays outside.
export type PageState = {
  settings: Settings;
  x: number;
  y: number;
  data?: unknown;
  hidden?: boolean;
  preview?: boolean;
  rect?: number[];
  width?: number;
  height?: number;
};

export function pageDocument(html: string) {
  const bootstrap = `<!doctype html><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; font-src data:; base-uri 'none'; form-action 'none'; frame-src 'none'">
<style>html,body {margin:0;background:transparent;overflow:hidden;}</style>
<script>
(() => {
  let state, reported=false;
  function report(status) {parent.postMessage({type:'screenhud:page',status},'*')}
  window.addEventListener('error',()=>report('error'));
  window.addEventListener('unhandledrejection',()=>report('error'));
  const updates = new Set();
  window.ScreenHUD = Object.freeze({
    get state() {return state},
    onUpdate(callback) {
      updates.add(callback);
      if(state) callback(state);
      return () => updates.delete(callback);
    }
  });
  window.addEventListener('message', e=>{
    if(e.source !== window.parent || e.data?.type !== 'screenhud:update')return;
    state = e.data.state;
    document.documentElement.style.setProperty('--hud-x',state.x+'%');
    document.documentElement.style.setProperty('--hud-y',state.y+'%');
    for(const fn of updates)fn(state);
    if(!reported && !state.preview && !state.hidden){
      reported=true;
      requestAnimationFrame(()=>requestAnimationFrame(()=>report('frame')));
    }
  });
})();
</script>`;
  return bootstrap + html.replace(/^\s*<!doctype html>/i, "");
}

export function updatePage(frame: HTMLIFrameElement, state: PageState) {
  frame.contentWindow?.postMessage({ type: "screenhud:update", state }, "*");
}
