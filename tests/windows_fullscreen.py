"""Observe a foreground app on the primary display using the bundled HTML ring.

Only sample the 96x96 marker patch. Never store screenshots or game footage.
"""
import argparse
import json
import os
import re
import subprocess
import tempfile
import threading
import time

import native_smoke as native


SCRIPT = r"""
try {
 const d=await call("snapshot");
 const main=d.displays.find(m=>m.x===0 && m.y===0);
 if(!main||d.desktop.developer||d.bridge)throw Error("Expected primary display and clean profile");
 await call("desktop",{desktop:{...d.desktop,exclude:options.exclude}});
 const raw=await (await fetch("/focus-package")).text();
    const p=await call("inspect",{package:raw});
 await call("install",{package:raw,plugin:p.name,digest:p.digest});
 await send({ready:true,width:main.width,height:main.height});
 const deadline=performance.now()+options.wait*1000;
 let application;
 while(!application && performance.now()<deadline){
   const paths=(await call("applications")).filter(p=>p.split("\\").at(-1).toLowerCase()===options.app);
   if(paths.length>1)throw Error("Ambiguous app");
   application=paths[0];
   if(!application)await sleep(200);
 }
 if(!application)throw Error("Missing app");
 const config={id:0,plugin:p.name,name:"Foreground test",application,source:null,target:main.key,
    region:null,interval:0,trigger:"page",scale:100,x:20,y:20,
    settings:{color:"#ff00e7",radius:32,stroke:8,shadow:false}};
 if(options.follow){
   await call("scene",{action:"create",name:"Fullscreen"});
   await call("save",{config:{...config,application:null},start:false});
   await call("scene",{action:"bind",application});
   const home=await call("scene",{action:"select",index:0});
   await call("follow",{approve:true,revision:home.revision});
 }else await call("save",{config,start:true});
 let prev="",started=0,phase=0,losses=0,session,exclusive=false;
 while(performance.now()<deadline){
   const s=await call("snapshot");
   if(options.follow && (!s.following || (s.library.active===0 && s.states[1]?.hasLayer)))throw Error("Bad routing");
   const c=s.states[1]??{state:"waiting"};
   if(s.recentExclusive && !exclusive){exclusive=true;await send({exclusive:true})}
   if(Object.keys(s.counts).length)throw Error("Unexpected input");
   if(c.state!==prev){
     await send({state:c.state});
     prev=c.state;
     if(prev==="waiting" && session)losses++;
   }
   if(c.state==="waiting" && c.hasLayer)throw Error("Stale background layer");
   if(!["running","waiting"].includes(c.state))throw Error(c.error||c.state);
   if(c.state==="running" && c.pageState==="frame"){
     if(session!==c.session) {
       session=c.session;
       started=performance.now();
       if(s.hiddenAll)await call("toggle_layers");
       phase=1;
       await send({phase,losses});
     }
     if(performance.now()-started>options.seconds*1000){
       if(phase===3 && losses>=options.switches){await send({complete:true,losses,exclusive});break}
       if(phase<3){
         if(options.live){
           const updated=await call("desktop",{desktop:{...d.desktop,exclude:phase===1}});
           if(updated.states[1]?.session!==session)throw Error("Capture change interrupted the session");
         }else await call("toggle_layers");
         started=performance.now();
         await send({phase:++phase,losses});
       }
     }
   }
   await sleep(100);
 }
}catch(e){await send({error:String(e)})}
finally{await call("stop_all");await window.__TAURI_INTERNALS__.invoke("plugin:window|close",{label:"main"})}
</script>"""


def count_marker(width, height):
    x, y = round(width / 5) - 48, round(height / 5) - 48
    data = subprocess.check_output([
        "ffmpeg", "-v", "error", "-nostdin", "-f", "lavfi", "-i",
        f"ddagrab=output_idx=0:video_size=96x96:offset_x={x}:offset_y={y}",
        "-vf", "hwdownload,format=bgra", "-frames:v", "1", "-f", "rawvideo", "-"
    ], timeout=4, creationflags=subprocess.CREATE_NO_WINDOW)
    assert len(data) == 96 * 96 * 4
    return sum(b > 180 and g < 55 and r > 210 for b, g, r in zip(data[::4], data[1::4], data[2::4]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--app", required=True)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--exclude", action="store_true")
    mode.add_argument("--live", action="store_true", help="Toggle capture exclusion in place instead of hiding")
    mode.add_argument("--expect-occlusion", action="store_true",
                      help="Require both the exclusive Direct3D warning and an absent marker")
    parser.add_argument("--follow",action="store_true",help="Bind a second scene to the app and switch automatically")
    parser.add_argument("--switches", type=int, default=0)
    parser.add_argument("--seconds", type=int, default=5)
    parser.add_argument("--wait", type=int, default=90)
    args = parser.parse_args()
    args.app = args.app.lower()
    if not re.fullmatch(r"[\w .-]+\.exe", args.app) or not 3 <= args.seconds < args.wait / 3 <= 100:
        parser.error("Expected executable name and 3 <= seconds < wait/3 <= 100")
    native.SHELL = native.SHELL.split(b"try {")[0] + b"const options=" + json.dumps(vars(args)).encode() + b";" + SCRIPT.encode()
    with tempfile.TemporaryDirectory(prefix="hud-display-") as temp, native.ThreadingHTTPServer(
            ("127.0.0.1", 1420), native.Handler) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        host = subprocess.Popen([native.ROOT / "src-tauri/target/debug/screen-hud.exe"],
                                env=dict(os.environ, SCREENHUD_HOME=temp), cwd=native.ROOT,
                                creationflags=subprocess.CREATE_NO_WINDOW, stdout=subprocess.DEVNULL)
        deadline = time.monotonic() + args.wait + 12
        seen = 0
        checks = {}
        try:
            while host.poll() is None and time.monotonic() < deadline:
                if len(native.REPORTS) > seen:
                    report = native.REPORTS[seen]
                    seen += 1
                    if "phase" in report:
                        info = native.REPORTS[0]
                        time.sleep(1)
                        count = count_marker(info["width"], info["height"])
                        if len(native.REPORTS) != seen:
                            continue
                        key = (report["losses"], report["phase"])
                        checks[key] = count
                        print(key, "matching pixels", count, flush=True)
                time.sleep(.03)
            assert host.wait(5) == 0
            end = native.REPORTS[-1]
            assert end.get("complete"), "Test incomplete"
            counts = [checks[end["losses"], phase] for phase in range(1, 4)]
            if args.expect_occlusion:
                assert end["exclusive"], "Missing exclusive fullscreen warning"
            absent = args.exclude or args.expect_occlusion
            assert counts[1] < 50 and all(n < 50 if absent else n > 900 for n in counts[::2]), counts
        finally:
            if host.poll() is None:
                host.kill()
                host.wait()
            server.shutdown()


if __name__ == "__main__":
    main()
