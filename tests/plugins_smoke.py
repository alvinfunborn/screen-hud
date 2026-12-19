"""Check the shipped demo and FaceRecognition with a public JPEG fixture on Windows."""
import argparse
import base64
import json
import os
from pathlib import Path
import subprocess
import tempfile
import threading
import native_smoke as native

SCRIPT = b"""
<script type="module">
const invoke=window.__TAURI_INTERNALS__.invoke.bind(window.__TAURI_INTERNALS__);
const call=(op,kv={})=>invoke("host",{request:{op,...kv}});
const send=body=>fetch('/report',{method:'POST',body:JSON.stringify(body)});
const assert=(ok,msg)=>{if(!ok)throw Error(msg)};
const runtime=(action,info=null)=>invoke("runtime",{action,info,progress:"__CHANNEL__:99"});
try {
  const initial=await call("snapshot");
  const key=initial.displays[0].key;
  async function start(p) {
    const live=p.input==="region";
    const settings=Object.fromEntries(Object.entries(p.settings).map(([k,v])=>[k,v.default]));
    const config={id:0,plugin:p.name,name:p.title,settings,interval:p.interval,trigger:p.trigger,
      region:live?{x:0,y:0,width:640,height:480}:null,scale:100,source:live?key:null,target:key,x:50,y:50};
    const s=await call("save",{config,start:true});
    const id=s.library.scenes[s.library.active].instances.at(-1).id;
    for(let i=0;i<200;i++){
      await new Promise(r=>setTimeout(r,100));
      const row=(await call("snapshot")).states[id];
      if(row.error)throw Error(row.error);
      if(row.pageState==="frame" && (!live || row.delivered>=3)){
        await send({plugin:p.name,frames:row.delivered,html:row.pageState});
        return;
      }
      if(i===199)throw Error(JSON.stringify(row));
    }
  }
  const list=await call("catalog"),demo=list[0];
  assert(list.length===1 && demo.name==="org.screenhud.helloworld","Unexpected demo");
  await call("install",{plugin:demo.name,bundled:demo.name,digest:demo.digest});
  await start(demo);
  await call("stop_all");
  let raw;
  if(window.online) {
    const read=selection=>invoke("registry",{repository:"alvinfunborn/screen-hud-registry",selection});
    const entries=await read(null);
    const item=entries.find(e=>e.id==="org.screenhud.facerecognition");
    raw=await read([item.id,item.sha256]);
  } else raw=await (await fetch("/test-package")).text();
  const p=await call("inspect",{package:raw});
  assert(p.api===2 && p.name==="org.screenhud.facerecognition","Unexpected plugin");
  const version={plugin:p.name,digest:p.digest};
  await call("install",{...version,package:raw,trustPython:true});
  if(!(await runtime("check")).python)await runtime("download");
  await send({runtime:true});
  await runtime("prepare",[p.name,p.digest]);
  await send({prepared:true});
  const update=images=>call("references",{...version,images});
  assert(await update([window.photo])===1,"Cannot attach reference");
  await start(p);
  let blocked=false;
  try{await update([])}catch{blocked=true}
  assert(blocked,"Reference changed while running");
  await call("stop_all");
  assert(await update([])===0,"Cannot clear references");
  await start(p);
  await call("stop_all");
  await update([window.photo]);
  await call("uninstall",{plugin:p.name,expected:p.digest});
  await send({complete:true});
}catch(e){await send({error:String(e)})}
finally {await invoke("plugin:window|close",{label:"main"})}
</script>"""

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("jpeg", type=Path)
    parser.add_argument("--package", type=Path, help="Defaults to public registry")
    args = parser.parse_args()
    native.ONLINE = not args.package
    native.package = args.package.read_bytes() if args.package else b""
    photo = base64.b64encode(args.jpeg.read_bytes()).decode()
    native.SHELL = f"<script>window.photo={json.dumps(photo)}</script>".encode() + SCRIPT
    with tempfile.TemporaryDirectory(prefix="hud-integration-") as tmp, native.ThreadingHTTPServer(
            ("127.0.0.1", 1420), native.Handler) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        subprocess.run([native.ROOT / "src-tauri/target/debug/screen-hud.exe"],
                       env=dict(os.environ, SCREENHUD_HOME=tmp), cwd=native.ROOT, check=True, timeout=420)
        server.shutdown()
        assert {"complete": True} in native.REPORTS
        assert not list(Path(tmp).rglob("references-*.json"))
