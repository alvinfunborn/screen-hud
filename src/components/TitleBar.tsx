import { tr } from "../i18n";
import { useState, useEffect } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Icon } from "./Icon";
export function TitleBar() {
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    const win = getCurrentWindow();
    const sync = () => win.isMaximized().then(setMaximized).catch(console.error);
    void sync();
    const resize = win.onResized(sync);
    return () => {
      void resize.then((off) => off()).catch(console.error);
    };
  }, []);
  return (
    <header data-tauri-drag-region>
      <strong>
        <Icon name="logo" />
        Screen HUD
      </strong>
      <button
        aria-label={tr("Minimize")}
        title={tr("Minimize and keep layers running")}
        onClick={() => getCurrentWindow().minimize()}
      >
        <Icon name="minimize" />
      </button>
      <button
        aria-label={maximized ? tr("Restore") : tr("Maximize")}
        onClick={() => getCurrentWindow().toggleMaximize()}
      >
        <Icon name={maximized ? "restore" : "maximize"} />
      </button>
      <button
        aria-label={tr("Close")}
        title={tr("Quit Screen HUD and stop all inputs")}
        onClick={() => getCurrentWindow().close()}
      >
        <Icon name="close" />
      </button>
    </header>
  );
}
