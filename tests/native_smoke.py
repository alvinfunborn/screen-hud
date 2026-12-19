"""Windows integration run. Use the local debug binary and an isolated scene directory."""
import hashlib
import json
import uuid
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
from http.server import ThreadingHTTPServer, SimpleHTTPRequestHandler

ROOT = Path(__file__).resolve().parents[1]
SHELL = b"""
<script type="module">
const send = body=>fetch('/report',{method:'POST', body:JSON.stringify(body)});
const call=(op,kv={})=>window.__TAURI_INTERNALS__.invoke('host',{request:{op,...kv}});
const sleep = ms=>new Promise(resolve=>setTimeout(resolve,ms));
try {
  const initial=await call("snapshot");
  if(initial.desktop.developer||initial.plugins.some(p=>!p.digest))throw Error("Local code enabled by default");
  const d=await call("desktop",{desktop:{...initial.desktop,developer:true}});
  const scanned=await call("scan");
  if(!scanned.plugins.length)throw Error("Empty library after scan");
  const partial=await call("snapshot",{known:scanned.revision});
  if(!partial.partial||partial.library||partial.plugins)throw Error("Expected compact host snapshot");
  let invalid="";
  try{await window.__TAURI_INTERNALS__.invoke("registry",{repository:"invalid",selection:null})}
  catch(e){invalid=String(e)}
  if(!invalid.includes("owner/name"))throw Error("Registry command missing: "+invalid);
  const env=await window.__TAURI_INTERNALS__.invoke("runtime",{action:"check",info:null,progress:"__CHANNEL__:99"});
  if(!env.version)throw Error("Missing managed runtime metadata");
  if(window.testRuntime){
    const managed=await window.__TAURI_INTERNALS__.invoke("runtime",{action:"download",info:null,progress:"__CHANNEL__:99"});
    if(!managed.python)throw Error("Managed runtime setup failed");
    await send({managed:managed.python,bytes:managed.bytes});
  }
  const keys=(enabled)=>window.__TAURI_INTERNALS__.invoke("shortcuts",{key:"Ctrl+Alt+H",enabled});
  if(!(await keys(true)).includes("Ctrl+Alt+H")||(await keys(false)).includes("Ctrl+Alt+H"))throw Error("Shortcut registration");
  await send({runtime:env.python,shortcut:true});
  const key=d.displays[0].key;
  const clock={id:0,plugin:"Clock",name:"Test",settings:{format:"24h"},interval:1000,trigger:"timer",
     region:null,scale:100,source:null,target:key,x:20,y:20};
  await send({displays:d.displays.length,plugins:d.plugins.length});
  const selection=await window.__TAURI_INTERNALS__.invoke("pick_region",{key});
  if(selection!==null)throw Error("Picker did not cancel");
  await send({pickerCancelled:true});
  await call("save",{config:clock,start:true});
  await call("save",{config:{...clock,x:60,name:"Other"},start:true});
  for(let i=0;i<60;i++){
    await sleep(250);
    const current=await call("snapshot");
    if(Object.values(current.states).every(s=>s.delivered>=2))break;
    if(Object.values(current.states).some(s=>s.error))throw Error(JSON.stringify(current.states));
  }
  const pair=await call("snapshot");
  await send({states:pair.states,counts:pair.counts});
  if(!pair.states[2].delivered||Object.keys(pair.counts).length)throw Error("clock capture");
  await call("pause",{id:1});
  await call("start",{id:1});
  await call("visibility",{id:2,hidden:true});
  await call("stop",{id:1});
  await call("save",{config:{...clock,plugin:"RegionProbe",name:"Region",
    source:key,target:d.displays.at(-1).key,region:{x:0,y:0,width:8,height:8},
    trigger:"manual",settings:{}},start:true});
  for(let i=0;i<40;i++){
    if((await call("snapshot")).states[3].state==="running")break;
    await sleep(200);
  }
  await call("trigger",{id:3});
  for(let i=0;i<60;i++){
    const state=(await call("snapshot")).states[3];
    if(state.error)throw Error(state.error);
    if(state.last!=null)break;
    await sleep(100);
  }
  const probe=await call("snapshot");
  await send({probe:probe.states[3],telemetry:probe.telemetry[key]});
  if(probe.telemetry[key].width!==8||probe.telemetry[key].height!==8)throw Error("Region readback");
  if(probe.states[3].stale!==0||probe.states[3].bytes!==256||probe.counts[key]!==1||probe.states[3].last==null)throw Error("Manual input");
  await call("stop",{id:3});
  let raw=await (await fetch("/test-package")).text();
  if(window.online){
    const update=await window.__TAURI_INTERNALS__.invoke("updates",{download:null});
    if(!update.current)throw Error("Missing host version");
    await send({hostUpdate:update});
    const repository="alvinfunborn/screen-hud-registry";
    const read=selection=>window.__TAURI_INTERNALS__.invoke("registry",{repository,selection});
    const list=await read(null);
    const item=list.find(p=>p.id==="org.screenhud.crosshair");
    raw=await read([item.id,item.sha256]);
    await send({publicIndex:list.length});
  }
  const p=await call("inspect",{package:raw});
  if(!p.digest)throw Error("Missing checksum");
  await call("install",{plugin:p.name,package:raw,digest:p.digest});
  const options=Object.fromEntries(Object.entries(p.settings).map(([k,v])=>[k,v.default]));
  await call("save",{config:{...clock,plugin:p.name,name:p.title,settings:options,
     x:50,y:50,trigger:"page",interval:0},start:true});
  let page;
  for(let i=0;i<75;i++){
    await sleep(100);
    page=await call("snapshot");
    if(page.states[4].pageState==="frame")break;
  }
  if(page.states[4].pageState!=="frame")throw Error("Missing page response: "+page.states[4].pageState);
  if(page.states[4].state!=="running"||!page.states[4].hasLayer||page.states[4].delivered||page.counts[key]!==1)throw Error("HTML page");
  const config=page.library.scenes[page.library.active].instances.find(i=>i.id===4);
  config.settings.gap=12;
  config.settings.shadow=false;
  const saved=await call("save",{config,start:true});
  if(saved.states[4].session!==page.states[4].session||saved.counts[key]!==1)throw Error("Live settings");
  await send({html:page.states[4],applied:saved.library.scenes[saved.library.active].instances[3].settings});
  const arranged=await call("move",{id:4,x:40,y:42,zoom:145,index:3});
  if(arranged.states[4].session!==page.states[4].session||arranged.library.scenes[arranged.library.active].instances[3].zoom!==145)
    throw Error("Layout changed the session");
  let badZoom=false;
  try{await call("move",{id:4,zoom:0})}catch{badZoom=true}
  if(!badZoom)throw Error("Invalid zoom accepted");
  const moved=await window.__TAURI_INTERNALS__.invoke("pick_region",{key,instance:4});
  if(moved!==null)throw Error("Anchor cancellation");
  const muted=await call("toggle_layers");
  if(!muted.hiddenAll)throw Error("Global visibility");
  await call("toggle_layers");
  for(let i=0;i<window.soak;i++){
    await sleep(1000);
    const now=await call("snapshot");
    if(now.states[4].state!=="running"||now.states[4].delivered||now.counts[key]!==1||now.states[2].error)throw Error("Unexpected activity");
  }
  if(window.soak)await send({soakSeconds:window.soak});
  await call("stop",{id:4});
  const removed=await call("uninstall",{plugin:p.name,expected:p.digest});
  if(!removed.blocked[4]?.includes("Missing plugin"))throw Error("Missing package not flagged");
  await send({partial:JSON.stringify(partial).length,full:JSON.stringify(d).length,missing:removed.blocked[4]});
  if(window.testRuntime){
    const raw=await (await fetch("/managed-package")).text();
    const p=await call("inspect",{package:raw});
    const info=[p.name,p.digest];
    const run=action=>window.__TAURI_INTERNALS__.invoke("runtime",{action,info,progress:"__CHANNEL__:99"});
    const install={plugin:p.name,package:raw,digest:p.digest};
    let blocked=false;
    try{await call("install",install)}catch(e){blocked=String(e).includes("Confirm Python access")}
    if(!blocked)throw Error("Expected Python access prompt");
    await call("install",{...install,trustPython:true});
    const prepared=await run("prepare");
    if(!prepared.envs.some(e=>e.digest===p.digest&&e.ready))throw Error("Container not ready");
    const repaired=await run("download");
    if(repaired.envs.some(e=>e.digest===p.digest&&e.ready))throw Error("Stale runtime marker");
    const saved=await call("save",{config:{...clock,plugin:p.name,name:"Managed clock"},start:true});
    const id=saved.library.scenes[saved.library.active].instances.find(c=>c.plugin===p.name).id;
    for(let i=0;i<100;i++){
      await sleep(100);
      const row=(await call("snapshot")).states[id];
      if(row.state==="failed")throw Error(row.error);
      if(row.last!=null)break;
      if(i===99)throw Error("Managed worker timed out");
    }
    const checked=await run("check");
    if(!checked.envs.some(e=>e.digest===p.digest&&e.ready))throw Error("Generation not refreshed");
    await call("stop",{id});
    await call("remove",{id});
    await call("uninstall",{plugin:p.name,expected:p.digest});
    await sleep(750);
    if((await run("remove")).envs.some(e=>e.digest===p.digest))throw Error("Environment retained");
    await send({managedLifecycle:true});
  }
  await call("bridge",{enabled:true});
  const live = await call("snapshot");
  for (const exclude of [false,true]) {
    const after=await call("desktop",{desktop:{...live.desktop,exclude}});
    if(!after.bridge||after.desktop.exclude!==exclude||after.states[2].session!==live.states[2].session)
      throw Error("Changing capture exclusion interrupted MCP or the active session");
  }
  await send({mcp:true});
  for(let i=0;i<60;i++){
    await sleep(250);
    if(!(await call("snapshot")).states[2].hidden)break;
  }
  await call("bridge",{enabled:false});
  await call("stop_all");
  await send({complete:true});
}catch(e){await send({error:String(e)})}
finally {await window.__TAURI_INTERNALS__.invoke("plugin:window|close",{label:"main"})}
</script>"""
REPORTS = []
RUNTIME = os.getenv("SCREENHUD_TEST_RUNTIME") == "1"
ONLINE = os.getenv("SCREENHUD_TEST_ONLINE") == "1"
SOAK = int(os.getenv("HUD_SOAK_SECONDS", "0"))


class Handler(SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=str(ROOT / "dist"), **kwargs)

    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.path in ("/", "/index.html"):
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.end_headers()
            self.wfile.write(f"<script>window.testRuntime={int(RUNTIME)};window.online={int(ONLINE)};window.soak={SOAK}</script>".encode())
            self.wfile.write(SHELL)
        elif self.path == "/managed-package" and RUNTIME:
            # Reuse Clock in memory. A fresh ID keeps profile cleanup isolated from user installs.
            path = ROOT / "plugins/Clock"
            manifest = json.loads((path / "plugin.json").read_bytes())
            manifest["id"] = "test.clock." + "r" + uuid.uuid4().hex
            payload = json.dumps(dict(manifest=manifest, python=(path / "screen_hud.py").read_text(encoding="utf8")))
            digest = hashlib.sha256(payload.encode()).hexdigest()
            self.send_response(200)
            self.end_headers()
            self.wfile.write(json.dumps(dict(format=1, payload=payload, sha256=digest)).encode())
        elif self.path == "/focus-package":
            self.send_response(200)
            self.end_headers()
            self.wfile.write(json.dumps(json.loads((ROOT / "tests/fixtures/layers.json").read_bytes())[1]).encode())
        elif self.path == "/test-package":
            self.send_response(200)
            self.end_headers()
            self.wfile.write(package)
        elif self.path == "/picker.html":
            # Test the real webview and command round trip without injecting OS input.
            script = b"""<script>
            window.addEventListener('load', () => requestAnimationFrame(() =>
              window.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',code:'Escape'}))));
            </script>"""
            html = (ROOT / "dist/picker.html").read_bytes().replace(b"</body>", script + b"</body>")
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.end_headers()
            self.wfile.write(html)
        else:
            super().do_GET()

    def do_POST(self):
        report = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        print(report, flush=True)
        REPORTS.append(report)
        self.send_response(204)
        self.end_headers()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="hud-test-") as tmp, ThreadingHTTPServer(("127.0.0.1", 1420), Handler) as server:
        package = json.dumps(json.loads((ROOT / "tests/fixtures/layers.json").read_text(encoding="utf8"))[0]).encode()
        env = dict(os.environ, SCREENHUD_HOME=tmp)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        with subprocess.Popen([ROOT / "src-tauri/target/debug/screen-hud.exe"], env=env,
                              cwd=ROOT, creationflags=subprocess.CREATE_NO_WINDOW,
                              stdout=subprocess.DEVNULL) as app:
            try:
                for _ in range(400 + SOAK * 10 + 1200 * ONLINE + 1800 * RUNTIME):
                    if app.poll() is not None:
                        break
                    if any("mcp" in r for r in REPORTS):
                        subprocess.run(["uv", "run", "--with", "mcp>=1.9,<2", "python",
                                        "tests/mcp_smoke.py"], cwd=ROOT, env=env, timeout=20, check=True)
                        break
                    threading.Event().wait(.1)
                assert app.wait(timeout=10) == 0
                assert {"pickerCancelled": True} in REPORTS
                assert {"complete": True} in REPORTS
            finally:
                if app.poll() is None:
                    app.terminate()
                server.shutdown()
