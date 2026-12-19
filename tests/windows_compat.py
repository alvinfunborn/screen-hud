"""Windows coexistence smoke tests. Real app mode observes a user-opened menu, never starts a game."""
import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import threading
import time

import native_smoke as native

SCRIPT = r"""
try {
 const d = await call("snapshot");
 if (d.desktop.developer || d.bridge) throw Error("Expected a fresh profile");
 const main = options.display ? d.displays[options.display-1] : d.displays.find(m=>m.x===0 && m.y===0);
 if(!main) throw Error("Monitor not found");
 const key = main.key;
 await call("desktop",{desktop:{...d.desktop,developer:true}});
 const base={id:0,source:null,target:key,region:null,scale:100,x:4,y:6};
 await send({ready:true,displays:d.displays.map(m=>[m.width,m.height,m.scale_factor])});
 let application;
 const begin=performance.now();
 while(!application && performance.now()-begin<options.wait*1000){
   const paths=(await call("applications")).filter(p=>p.split("\\").at(-1).toLowerCase()===options.app);
   if(paths.length>1) throw Error("Ambiguous app name");
   application=paths[0];
   if(!application)await sleep(250);
 }
 if(!application)throw Error("No matching window");
 await send({window:true});
 const clock={...base,application,plugin:"Clock",name:"Compatibility clock",settings:{format:"24h"},
              interval:1000,trigger:"timer"};
 await call("save",{config:clock,start:true});
 if(options.video){
    const raw=await (await fetch("/focus-package")).text();
    const p=await call("inspect",{package:raw});
    await call("install",{package:raw,plugin:p.name,digest:p.digest});
    const settings=Object.fromEntries(Object.entries(p.settings).map(([k,v])=>[k,v.default]));
    await call("save",{config:{...base,application,plugin:p.name,settings,x:50,y:50,
       name:"HTML layer",interval:0,trigger:"page"},start:true});
    await call("save",{config:{...base,application,plugin:"InspectPoint",settings:{},x:10,y:10,
       name:"Video check",interval:50,trigger:"live",source:key,
       region:{x:256,y:208,width:8,height:8}},start:true});
 }
 let samples=[],active=0,previous=null,losses=0,last,session,matched=0;
 const deadline=performance.now()+options.wait*1000;
 while(performance.now()<deadline){
    await sleep(120);
    if(!options.video && !(await call("applications")).includes(application)){
       throw Error("Target window closed before the test finished");
    }
    const s=await call("snapshot");
    if(Object.values(s.states).some(row=>row.state==="failed"))throw Error("Session failed");
    const c=s.states[1];
    if(c.state!==previous){
       await send({state:c.state});
       previous=c.state;
       if(c.state==="waiting" && session)losses++;
    }
    if(!options.video && Object.keys(s.counts).length)throw Error("Unexpected screen input");
    if(c.state==="waiting"){
       if(c.hasLayer || c.pixels)throw Error("Unexpected background layer");
       continue;
    }
    if(c.state!=="running"||!c.hasLayer)continue;
    if(session!==c.session){session=c.session;samples=[];matched=0;active=performance.now()}
    last=s;
    if(options.video){
       const input=s.states[3];
       if(input.last!=null&&input.last!==samples.at(-1)?.last){
          samples.push({last:input.last,ms:input.endToEnd});
          const color=s.events.filter(e=>e.id===3).at(-1)?.message;
          if(/^#[0-9a-f]{6}$/i.test(color)&&Math.abs(parseInt(color.slice(1,3),16)-24)<10
             &&Math.abs(parseInt(color.slice(3,5),16)-166)<10
             &&Math.abs(parseInt(color.slice(5,7),16)-92)<10)matched++;
       }
    }
    if(performance.now()-active>=options.seconds*1000 && c.delivered>=3)break;
 }
 if(!last||previous!=="running"||performance.now()-active<options.seconds*1000)throw Error("Insufficient foreground time");
 const result={clock:last.states[1].delivered,losses,counts:last.counts[key]||0,
    elapsed:Math.round(performance.now()-active)};
 if(options.video){
    const t=last.telemetry[key];
    const sorted=samples.map(x=>x.ms).sort((a,b)=>a-b);
    Object.assign(result,{page:last.states[2].pageState,backend:t?.backend,matched,
       inputs:last.states[3].delivered,p95:sorted[Math.ceil(.95*sorted.length)-1],readP95:t?.p95});
    await send({result});
    if(matched<Math.max(3,samples.length*0.8) || t?.width!==8 || t?.height!==8 || result.page!=="frame" || result.inputs<12)
       throw Error("Missing pattern or page response");
 }else{
    await send({result});
    if(result.clock<3 || result.counts)throw Error("Clock test failed");
 }
 await call("stop_all");
 await sleep(350);
 if(Object.values((await call("snapshot")).states).some(s=>s.state!=="stopped"))throw Error("Stop failed");
 await send({complete:true});
}catch(e){await send({error:String(e)})}
finally{await call("stop_all");await window.__TAURI_INTERNALS__.invoke("plugin:window|close",{label:"main"})}
</script>"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--app", help="Foreground executable name, clock only, no screen input")
    mode.add_argument("--video", choices=["direct3d11", "opengl", "vulkan"])
    parser.add_argument("--borderless", action="store_true")
    parser.add_argument("--concurrent", action="store_true",
                        help="Run a second FFmpeg DXGI reader of the synthetic 8x8 patch")
    parser.add_argument("--display",type=int,default=0,help="Output number for clock-only checks, default primary")
    parser.add_argument("--seconds", type=int, default=5)
    parser.add_argument("--wait", type=int, default=55)
    args = parser.parse_args()
    if not 3 <= args.seconds < args.wait <= 300:
        parser.error("expected 3 <= seconds < wait <= 300")
    if args.concurrent and not args.video:
        parser.error("The second reader is limited to the FFplay test")
    if args.display < 0 or (args.video and args.display):
        parser.error("Display selection applies to clock-only checks")
    if args.video:
        args.app = "ffplay.exe"
    if not re.fullmatch(r"[\w .-]+\.exe", args.app.lower()):
        parser.error("Pass a process name, not a path")
    args.app = args.app.lower()
    native.SHELL = native.SHELL.split(b"try {")[0] + b"const options=" + json.dumps(vars(args)).encode() + b";" + SCRIPT.encode()
    binary = native.ROOT / "src-tauri/target/debug/screen-hud.exe"
    with tempfile.TemporaryDirectory(prefix="hud-coexist-") as temp, native.ThreadingHTTPServer(
            ("127.0.0.1", 1420), native.Handler) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        host = subprocess.Popen([binary], cwd=native.ROOT, env=dict(os.environ, SCREENHUD_HOME=temp),
                                creationflags=subprocess.CREATE_NO_WINDOW, stdout=subprocess.DEVNULL)
        log = tempfile.TemporaryFile()
        video = second = None
        try:
            start = time.monotonic()
            while host.poll() is None and time.monotonic()-start < 2*args.wait+12:
                if args.video and video is None and any(r.get("ready") for r in native.REPORTS):
                    player = shutil.which("ffplay")
                    if not player:
                        raise RuntimeError("FFplay required")
                    cmd = [player, "-hide_banner", "-loglevel", "verbose", "-nostats", "-autoexit",
                           "-an", "-left", "80", "-top", "80", "-window_title", "Screen HUD video test"]
                    if args.borderless:
                        cmd.append("-noborder")
                    env = dict(os.environ)
                    if args.video == "vulkan":
                        cmd.append("-enable_vulkan")
                    else:
                        env["SDL_RENDER_DRIVER"] = args.video
                    pattern = f"testsrc2=s=640x360:r=60:d={args.wait+6},drawbox=x=10:y=10:w=440:h=280:color=0x18a65c:t=fill"
                    video = subprocess.Popen(cmd+["-f", "lavfi", pattern], env=env,
                                             creationflags=subprocess.CREATE_NO_WINDOW, stderr=log)
                if args.concurrent and second is None and any(r.get("state") == "running" for r in native.REPORTS):
                    # Both consumers sample the fixed color patch. No frame is saved.
                    reader_start = len(native.REPORTS)
                    second = subprocess.Popen(
                        ["ffmpeg", "-hide_banner", "-loglevel", "error", "-nostdin",
                         "-f", "lavfi", "-i", "ddagrab=output_idx=0:framerate=15:video_size=8x8:offset_x=256:offset_y=208",
                         "-frames:v", "30", "-progress", "pipe:1", "-f", "null", "-"],
                        creationflags=subprocess.CREATE_NO_WINDOW, stdout=subprocess.PIPE, stderr=log)
                if second and second.poll() is None and any(r.get("state") == "waiting" for r in native.REPORTS[reader_start:]):
                    raise RuntimeError("Video window lost focus during concurrent readback")
                if video and video.poll() is not None:
                    break
                time.sleep(.05)
            if {"complete": True} not in native.REPORTS or host.wait(timeout=5) != 0:
                raise RuntimeError("Desktop test did not finish successfully")
        finally:
            if host.poll() is None:
                host.terminate()
                host.wait(timeout=5)
            if second:
                if second.poll() is None:
                    subprocess.run(["taskkill", "/T", "/F", "/PID", str(second.pid)],
                                   creationflags=subprocess.CREATE_NO_WINDOW, stdout=subprocess.DEVNULL)
                progress = second.communicate(timeout=6)[0].splitlines()
                print({"secondReader": second.returncode == 0 and b"frame=30" in progress})
            if video:
                if video.poll() is None:
                    subprocess.run(["taskkill", "/T", "/F", "/PID", str(video.pid)],
                                   creationflags=subprocess.CREATE_NO_WINDOW, stdout=subprocess.DEVNULL)
                video.wait(timeout=6)
                log.seek(0)
                out = log.read().decode(errors="replace")
                # Never print device identifiers from FFmpeg's verbose device listing.
                renderer = re.search(r"Initialized (\w+) renderer", out)
                actual = ("vulkan" if "Imported vulkan device properties" in out else
                          renderer.group(1) if renderer else "unknown")
                print({"requested": args.video, "renderer": actual})

            log.close()
            server.shutdown()
        if args.concurrent and (not second or second.returncode or b"frame=30" not in progress):
            raise RuntimeError("Concurrent DXGI readback failed")
        if video and actual != args.video:
            raise RuntimeError("Renderer did not match the requested backend")


if __name__ == "__main__":
    main()
