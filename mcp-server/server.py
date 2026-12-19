# /// script
# requires-python = ">=3.10"
# dependencies = ["mcp>=1.9,<2"]
# ///
"""Screen HUD local stdio MCP. Enable the mailbox in the desktop app."""
import json
import os
from pathlib import Path
import time
from typing import Any, Literal
from uuid import uuid4

from mcp.server.fastmcp import FastMCP

mcp = FastMCP("screen-hud")


def request(op, **args):
    home = Path(os.getenv("SCREENHUD_HOME") or (Path(os.environ["LOCALAPPDATA"]) / "ScreenHUD"))
    root = home / "bridge"
    try:
        session = (root / "active").read_text(encoding="ascii")
    except FileNotFoundError:
        raise RuntimeError("Enable local MCP access in Screen HUD first") from None
    base = root / uuid4().hex
    tmp, call, reply = [base.with_suffix(ext) for ext in (".tmp", ".request", ".reply")]
    try:
        data = json.dumps(dict(op=op, bridge=session, **args), ensure_ascii=False)
        if len(data.encode()) > 8192:
            raise ValueError("Request too large")
        tmp.write_text(data, encoding="utf-8")
        tmp.replace(call)
        deadline = time.monotonic() + 6
        while time.monotonic() < deadline:
            if reply.exists():
                message = json.loads(reply.read_text(encoding="utf-8"))
                if "error" in message:
                    raise RuntimeError(message["error"])
                return message["result"]
            time.sleep(0.04)
        raise TimeoutError("Host did not respond. Check state before retrying.")
    finally:
        for f in (tmp, call, reply):
            f.unlink(missing_ok=True)


@mcp.tool()
def status() -> dict[str, Any]:
    """List displays, session counters, approved instance IDs and recent plugin event text. No pixels."""
    return request("snapshot")


@mcp.tool()
def control(instance_id: int, action: Literal["start", "pause", "stop", "trigger", "show", "hide"]) -> dict[str, Any]:
    """Control an instance approved in the local UI. Stop revokes approval. Hide keeps input active."""
    if action in ("show", "hide"):
        return request("visibility", id=instance_id, hidden=action == "hide")
    return request(action, id=instance_id)


@mcp.tool()
def annotate(display_key: str, text: str, x: int = 50, y: int = 50, ttl_ms: int = 5000) -> dict[str, Any]:
    """Show one temporary text annotation. Use a display key from status, x/y in percent, up to 60s."""
    return request("annotate", target=display_key, text=text, x=x, y=y, ttl_ms=ttl_ms)


if __name__ == "__main__":
    mcp.run(transport="stdio")
