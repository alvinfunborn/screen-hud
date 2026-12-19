"""Windows broker for packaged, offline Python workers. Never load plugin code in this process."""
import ctypes as C
from ctypes import wintypes as W
import json
import os
import subprocess
import sys
from pathlib import Path


def prepare(target, sid):
    # Only the host's checksum-pinned embeddable distribution may be shared.
    base = Path(sys.executable).resolve().parent
    if not (base / "python313._pth").is_file() or not (base / "python313.zip").is_file():
        raise RuntimeError("Managed Python required")
    target.mkdir(parents=True, exist_ok=True)
    marker = target / ".ready"
    generation = (base / ".generation").read_text(encoding="ascii")
    if not marker.is_file() or marker.read_text(encoding="ascii") != generation:
        ptr = W.LPWSTR()
        checked(C.WinDLL("advapi32").ConvertSidToStringSidW(sid, C.byref(ptr)))
        grant = "*" + ptr.value + ":(OI)(CI)RX"
        kernel.LocalFree(ptr)
        for directory in (base, target):
            subprocess.run([os.path.join(os.environ["SystemRoot"], "System32", "icacls.exe"),
                            str(directory), "/grant:r", grant, "/Q"], check=True,
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        marker.write_text(generation, encoding="ascii")
    return str(base / "python.exe")


P = C.c_void_p
SIZE = C.c_size_t
kernel = C.WinDLL("kernel32", use_last_error=True)


class SecurityCapabilities(C.Structure):
    _fields_ = [("sid", P), ("capabilities", P), ("count", W.DWORD), ("reserved", W.DWORD)]


class Startup(C.Structure):
    _fields_ = [("cb", W.DWORD), ("reserved", P), ("desktop", P), ("title", P),
                ("x", W.DWORD), ("y", W.DWORD), ("cx", W.DWORD), ("cy", W.DWORD),
                ("cols", W.DWORD), ("rows", W.DWORD), ("fill", W.DWORD), ("flags", W.DWORD),
                ("show", W.WORD), ("reserved2", W.WORD), ("data", P),
                ("input", P), ("output", P), ("error", P), ("attributes", P)]


class Process(C.Structure):
    _fields_ = [("process", P), ("thread", P), ("pid", W.DWORD), ("tid", W.DWORD)]


def checked(ok):
    if not ok:
        raise C.WinError(C.get_last_error())


def launch():
    # Rust creates a kill-on-close job before releasing this gate.
    if sys.argv[3] not in ("--prepare", "--remove") and os.read(0, 1) != b"G":
        raise RuntimeError("Missing host gate")
    app_id, directory, script, path = sys.argv[1:]
    sid = P()
    userenv = C.WinDLL("userenv")
    rc = userenv.CreateAppContainerProfile(app_id, app_id, "Screen HUD restricted Python runtime", None, 0, C.byref(sid))
    if rc == -2147024713:
        rc = userenv.DeriveAppContainerSidFromAppContainerName(app_id, C.byref(sid))
    if rc != 0:
        raise RuntimeError("Cannot create container identity: " + hex(rc & 0xffffffff))
    if script == "--remove":
        ptr = W.LPWSTR()
        checked(C.WinDLL("advapi32").ConvertSidToStringSidW(sid, C.byref(ptr)))
        subprocess.run([os.path.join(os.environ["SystemRoot"], "System32", "icacls.exe"),
                        str(Path(sys.executable).parent), "/remove:g", "*" + ptr.value, "/Q"],
                       check=True, stdout=subprocess.DEVNULL)
        kernel.LocalFree(ptr)
        C.WinDLL("advapi32").FreeSid(sid)
        if userenv.DeleteAppContainerProfile(app_id) != 0:
            raise RuntimeError("Profile is in use")
        return
    exe = prepare(Path(directory),sid)
    if script == "--prepare":
        C.WinDLL("advapi32").FreeSid(sid)
        return
    security = SecurityCapabilities(sid, None, 0, 0)
    size = SIZE()
    kernel.InitializeProcThreadAttributeList(None, 2, 0, C.byref(size))
    buf = C.create_string_buffer(size.value)
    checked(kernel.InitializeProcThreadAttributeList(buf, 2, 0, C.byref(size)))
    info = Startup()
    info.cb, info.attributes, info.flags = C.sizeof(info), C.addressof(buf), 0x100
    kernel.GetStdHandle.restype = P
    handles = (P * 3)(*(kernel.GetStdHandle(i) for i in (-10, -11, -12)))
    info.input, info.output, info.error = handles
    for handle in handles:
        checked(kernel.SetHandleInformation(P(handle), 1, 1))
    for attr, value in ((0x00020002, handles), (0x00020009, security)):
        checked(kernel.UpdateProcThreadAttribute(buf, 0, SIZE(attr), C.byref(value), SIZE(C.sizeof(value)), None, None))
    wheels = Path(directory) / "wheels"
    script = "import sys;sys.path.append(" + repr(str(wheels)) + ")\n" + script
    args = [exe, "-I", "-B", "-u", "-X", "utf8", "-c", script, path]
    cmd = C.create_unicode_buffer(subprocess.list2cmdline(args))
    system = os.environ["SystemRoot"]
    env = C.create_unicode_buffer("\0".join([f"PATH={system}\\System32"]+[f"{k}={os.environ[k]}" for k in ("LOCALAPPDATA","TEMP","TMP","USERPROFILE","SystemRoot","WINDIR")])+"\0")
    child = Process()
    checked(kernel.CreateProcessW(exe, cmd, None, None, True, 0x08080400, env,
                                  system, C.byref(info), C.byref(child)))
    kernel.DeleteProcThreadAttributeList(buf)
    C.WinDLL("advapi32").FreeSid(sid)
    kernel.CloseHandle(P(child.thread))
    kernel.WaitForSingleObject(P(child.process), -1)
    code = W.DWORD()
    checked(kernel.GetExitCodeProcess(P(child.process), C.byref(code)))
    kernel.CloseHandle(P(child.process))
    if code.value:
        raise RuntimeError("Container worker stopped " + hex(code.value))


try:
    launch()
except Exception as error:
    print(json.dumps({"error": "Windows AppContainer failed. Check Python runtime access. " + str(error)}), flush=True)
    sys.exit(1)
