"""Screen HUD v1. One plugin module per running instance. Standard library only."""
from dataclasses import dataclass
from typing import Optional

# Populated by the worker before importing API 2 code.
resources: dict[str, str] = {}
reference_images: list[bytes] = []


@dataclass(frozen=True)
class Frame:
    sequence: int
    timestamp_ms: int
    width: int
    height: int
    data: bytes
    source: Optional[str]
    region: Optional[dict]
    session: int
    geometry: int

    def rgb(self, x, y):
        if not self.data or not (0 <= x < self.width and 0 <= y < self.height):
            raise ValueError("No pixel at this position")
        i = (y * self.width + x) * 4
        b, g, r = self.data[i:i + 3]
        return r, g, b


def text(value, x=None, y=None, color="#ffffff", size=20):
    """Omit x/y to use the user-selected output anchor."""
    return dict(kind="text", text=str(value), x=x, y=y, color=color, size=size)


def box(x, y, width, height, color="#69e5bc"):
    return dict(kind="box", x=x, y=y, width=width, height=height, color=color)


def event(key, message):
    return dict(key=str(key), message=str(message))


def result(*items, events=(), ttl_ms=None, version=None):
    """Replace a layer (empty items clear it). None from process preserves it."""
    return dict(items=list(items), events=list(events), ttl_ms=ttl_ms, version=version)


def page(data, *, events=(), ttl_ms=None, version=None):
    """Send JSON data to this instance's screen_hud.html. page(None) clears the page."""
    return dict(data=data, events=list(events), ttl_ms=ttl_ms, version=version)
