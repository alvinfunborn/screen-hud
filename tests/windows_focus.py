"""Real Windows focus and readback check. Run with the debug host closed and port 1420 free."""
import ctypes
import os
import subprocess
import tempfile
import threading
import time
import tkinter as tk

import native_smoke as ns

ns.SHELL = ns.SHELL.split(b"try {")[0] + b"""
try{
 const d=await call("snapshot");
 await call("desktop",{desktop:{...d.desktop,developer:true}});
 await send({focus:"show"});
 await sleep(900);
 const paths=await call("applications");
 const application=paths.find(p=>p.toLowerCase().endsWith("python.exe"));
 if(!application)throw Error("Controlled Python window not found");
 const key=d.displays[0].key;
 const config={application,id:0,plugin:"RegionProbe",name:"Focus test",trigger:"live",source:key,target:key,
   region:{x:2,y:2,width:8,height:8},x:50,y:50,interval:16,scale:100,settings:{}};
 await call("save",{config,start:true});
 const waitFor=async state=>{
    for(let i=0;i<300;i++){
      await sleep(100);const snap=await call("snapshot");
      const row=snap.states[1];
      if(i%50===0)await send({state:row.state,delivered:row.delivered,session:row.session});
      if(row.state==="failed")throw Error(row.error);
      if(row.state===state&&(state!=="running"||row.delivered>=4))return snap;
    }
    throw Error("Timed out waiting for "+state);
 };
 for(const mode of ["windowed","borderless"]){
    const a=await waitFor("running");
    const t=a.telemetry[key];
    if(t.width!==8||t.height!==8)throw Error("Unexpected readback dimensions");
    await send({mode,telemetry:t,session:a.states[1].session});
    await send({focus:"hide"});
    const b=await waitFor("waiting");await sleep(900);
    const c=await call("snapshot");
    if(b.counts[key]!==c.counts[key]||c.states[1].pixels||c.states[1].hasLayer)throw Error("Input continued in background");
    await send({suspended:true,count:c.counts[key]});
    await send({focus:"borderless"});
 }
 await waitFor("running");
 await call("stop_all");await sleep(400);
 if((await call("snapshot")).states[1].state!=="stopped")throw Error("Rearmed after stop");
 await send({complete:true});
}catch(e){await send({error:String(e)})}
finally{await window.__TAURI_INTERNALS__.invoke("plugin:window|close",{label:"main"})}
</script>"""

def main():
    view = tk.Tk()
    view.title("Screen HUD · focus test")
    view.geometry("420x160+0+0")
    view.configure(bg="#10372e")
    tk.Label(view, text="Screen HUD  /  Focus test", bg="#10372e", fg="white").pack(expand=True)
    view.withdraw()
    with tempfile.TemporaryDirectory(prefix="hud-focus-") as tmp, ns.ThreadingHTTPServer(("127.0.0.1", 1420), ns.Handler) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        env = dict(os.environ, SCREENHUD_HOME=tmp)
        app = subprocess.Popen([ns.ROOT / "src-tauri/target/debug/screen-hud.exe"], cwd=ns.ROOT, env=env,
                               creationflags=subprocess.CREATE_NO_WINDOW, stdout=subprocess.DEVNULL)
        try:
            start = time.monotonic()
            pos = 0
            fg = None
            while app.poll() is None and time.monotonic()-start < 125:
                view.update()
                u=ctypes.windll.user32
                now=u.GetForegroundWindow()
                if now!=fg:
                    pid=ctypes.c_ulong()
                    u.GetWindowThreadProcessId(now,ctypes.byref(pid))
                    print("foreground", "test" if pid.value==os.getpid() else "host" if pid.value==app.pid else "other",flush=True)
                    fg=now
                if pos < len(ns.REPORTS):
                    action = ns.REPORTS[pos].get("focus")
                    pos += 1
                    if action == "hide":
                        view.withdraw()
                    elif action:
                        view.overrideredirect(action == "borderless")
                        view.deiconify()
                        view.update()
                        view.lift()
                        view.focus_force()
                        ctypes.windll.user32.SetForegroundWindow(u.GetAncestor(view.winfo_id(), 2))
                time.sleep(.01)
            assert {"complete": True} in ns.REPORTS and app.wait(timeout=3) == 0
        finally:
            view.destroy()
            if app.poll() is None:
                app.terminate()
                app.wait(timeout=10)
            server.shutdown()

if __name__ == "__main__":
    main()
