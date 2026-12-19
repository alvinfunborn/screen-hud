# Screen HUD

[中文](README_zh.md) · [SDK and MCP (中文)](docs/sdk.md) · [Host design](docs/host-design.md) · [Plugin scenarios](docs/plugin-scenarios.md)

Build a Windows desktop workspace from independent overlays and event monitors. Each instance has its own input, schedule, settings and output. Multiple instances can share a frame. Tools such as clocks run without capturing the screen.

![Screen HUD with simulated dual displays](docs/control-panel.png)

## Download 1.1

Free for Windows x64 on [GitHub Releases](https://github.com/alvinfunborn/screen-hud/releases/latest) · [Installer](https://github.com/alvinfunborn/screen-hud/releases/download/v1.1.0/screen-hud_1.1.0_x64-setup.exe) · [Portable ZIP](https://github.com/alvinfunborn/screen-hud/releases/download/v1.1.0/ScreenHUD-1.1.0-windows-x64.zip). The host uses the [MIT license](LICENSE). Third-party plugins have their own terms.

In **Manage scenes**, bind a scene to a running app, review the permissions and allow automatic switching. Switching away stops the scene. Use **Position layer** to move, resize or reorder an overlay. Prefer borderless fullscreen for games. Exclusive fullscreen can obscure desktop windows. See the [Windows test results](docs/windows-compatibility.md).

## Quick start

Use Windows 10/11 x64 with WebView2. Extract the ZIP and run `screen-hud.exe` or use the installer. The HelloWorld demo works offline. If a plugin needs a download, the editor will offer it before you start. Older [releases](https://github.com/alvinfunborn/screen-hud/releases) may use a different interface.

Try **Discover & install → HelloWorld → Install & customize**. Change the greeting, color and text size in the preview, then choose **Add & start**. Use the sliders button on any instance to edit its settings. Closing the editor discards unsaved changes.

![Live settings preview with demo data](docs/customize.png)

HelloWorld is the only bundled demo. Open **GitHub** to find FaceRecognition and other plugins. FaceRecognition masks all detected faces in the selected region by default. Add a single-person reference photo to limit matching. Misses and delays are possible, and recordings may omit overlays. Do not rely on this for redaction. Choose **Import .hudplugin** to review a local file. Stop instances before updating to a higher version. **Installed** supports switching back one version and uninstalling. Scene settings are retained. Checksums cannot establish publisher identity.

Create an HTML plugin with `python sdk/hud.py new plugins/Badge --runtime html --id studio.example.badge`. Declare settings in `plugin.json`, draw in `screen_hud.html`, then share the file produced by `python sdk/hud.py pack plugins/Badge`. See the [SDK](docs/sdk.md) for optional Python processing.

Use **Discover & install → GitHub → Connect** to verify the [official index](https://github.com/alvinfunborn/screen-hud-registry), sync revocations and review downloads from [Releases](https://github.com/alvinfunborn/screen-hud-plugins/releases). See the [host review](docs/host-review.md) for release status.

## More desktop controls

1. Select an installed layer and pick a display. **Add & start** creates an instance. A foreground application binding stops it when you switch away and restarts it on return. It matches an executable path, so another window of the same application also qualifies.
2. For screen inputs, select a small region. Coordinates refer to the desktop, including other windows over the target. The tray icon shows a red dot when inputs are enabled. **Stop all** also closes MCP.
3. Select a display to filter its instances. Use **…** to configure, duplicate, position, reorder or remove a layer. Higher rows appear in front. Drag the anchor in **Position layer** or press Esc to cancel.
4. Hiding keeps inputs active. Pausing withdraws subscriptions and clears the layer. Stopping releases the worker and revokes approval. **Stop all** retains the scene configuration.
5. Manage saved scenes using the top menu. Switching scenes stops active instances. Review the list before using **Start scene**. Rebind affected instances if the display layout changes.

Minimize to keep layers running. The tray menu can restore the window or stop all inputs. Closing the main window quits the application. Use **Restore** for missing packages or **Fix settings** to rebind instances. Settings live in `%LOCALAPPDATA%\ScreenHUD\scenes.json`. Set `SCREENHUD_HOME` to use a different directory. Restarting the app restores settings without executing plugins. Rescan the library and restart a worker to pick up plugin changes. **Activity** shows captures, processing time, expired results and recent events.

## Included plugins

| Plugin | Purpose |
| --- | --- |
| [Clock](plugins/Clock/screen_hud.py) | 12/24-hour clock without pixel access |
| [ColorAlert](plugins/ColorAlert/screen_hud.py) | Event on a change in center pixel brightness |
| [InspectPoint](plugins/InspectPoint/screen_hud.py) | Manual color sample with a temporary label |
| [RegionProbe](plugins/RegionProbe/screen_hud.py) | Mark the brightest sampled point in a region |
| [HelloWorld](plugins/HelloWorld/README.md) | Legacy Python and HTML example |
| [FaceMask](plugins/FaceMask/README.md) | Face masking with `opencv-python-headless>=4.8,<5`, NumPy and Pillow |
| [FaceRecognition](plugins/FaceRecognition/README.md) | InsightFace tracking and local identity matching |

Run trusted plugins only. Discovery reads static files. Packaged Python runs in Windows AppContainer without network capabilities. Development folders and legacy Python retain the current user's file and network access. Permissions are self-declared. Legacy plugins can install dependencies or send frames externally. The host merges requested regions for readback and crops the result per subscriber. It attempts to exclude its own overlays from capture. Local masks do not guarantee redaction in a recording or shared screen.

Optional MCP access is off by default. Enabling it allows local programs running as your user to inspect status and event text, control approved instances and show temporary text. Configure a stdio client to run `uv run /absolute/path/to/mcp-server/server.py`. The tools are `status`, `control` and `annotate`.

## Build and test

Install Node.js, the Rust MSVC toolchain and Visual Studio C++ build tools. For local plugins only, enable development folders in Settings and optionally select Python using `SCREENHUD_PYTHON`. Packaged plugins use managed CPython 3.13.13 x64 and per-package dependencies.

```powershell
npm ci
npm run tauri dev
```

To create and replay a plugin, run the following from the project root. Static checks do not import plugins. Replay executes the plugin with synthetic inputs and can still perform any actions in its code.

```powershell
python sdk/hud.py new plugins/MyPlugin
python sdk/hud.py check plugins/MyPlugin
python sdk/hud.py replay plugins/MyPlugin --frames 3
```

See the [SDK](sdk/screenhud.py) and [sample manifest](plugins/InspectPoint/plugin.json). The synchronous entry point is `process(frame)`. Return `result(text("Hello"))` to replace the layer, `result()` to clear it or `None` to preserve it. Legacy plugins without a manifest continue to receive BGRA dictionaries and render using self-contained HTML.

```powershell
npm run test:ui
python tests/sdk_smoke.py
cargo test --manifest-path src-tauri/Cargo.toml --locked --lib
npm run tauri build -- --no-bundle
```

UI checks use Edge and mock displays. Host tests use synthetic frames and real Python workers. The optional native smoke test requires uv, a free port 1420 and a closed desktop app. Run `npm run build`, `cargo build --manifest-path src-tauri/Cargo.toml --locked`, then `python tests/native_smoke.py`. It opens test layers, samples one 8×8 region locally and exercises MCP using temporary scenes. No screenshot is saved.

Run `npm run tauri build` for a per-user NSIS installer. Run `python sdk/portable.py` after the build to package the executable, SDK, license and [Windows guide](docs/windows.md). The offline library is embedded. The source tree includes development folders with full user access. Keep them out of desktop archives. Optional configuration defaults are shown below.

```toml
[monitoring]
capture_scale = 1.0
interval = 16

[system]
log_level = "info"
```
