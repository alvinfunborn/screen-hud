# Screen HUD

[中文](README_zh.md) · [SDK and MCP (中文)](docs/sdk.md) · [Host design](docs/host-design.md) · [Plugin scenarios](docs/plugin-scenarios.md)

Build a Windows desktop workspace from independent overlays and event monitors. Each instance has its own input, schedule, settings and output. Multiple instances can share a frame. Tools such as clocks run without capturing the screen.

![Screen HUD with simulated dual displays](docs/control-panel.png)

## Quick start

Use Windows 10/11 with WebView2. HTML plugins run without Python. For Python plugins and SDK commands, Python 3.12 is recommended. The standard-library plugins have also been tested on 3.13. Place the `plugins/` folder and optional `config.toml` beside `screen-hud.exe`. Earlier [releases](https://github.com/alvinfunborn/screen-hud/releases) may use the previous interface.

Try **Discover & install → Custom crosshair → Review → Install → Add to scene**. Change the color, gap and line width in the preview, then choose **Add & start**. Use the sliders button on any instance to edit its settings. Closing the editor discards unsaved changes.

![Live settings preview with demo data](docs/customize.png)

The offline library includes a crosshair, a focus ring and alignment guides. Choose **Import .hudplugin** to review a local file. Stop instances before updating to a higher version. **Installed** supports switching back one version and uninstalling. Scene settings are retained. Checksums cannot establish publisher identity.

Create an HTML plugin with `python sdk/hud.py new plugins/Badge --runtime html --id studio.example.badge`. Declare settings in `plugin.json`, draw in `screen_hud.html`, then share the file produced by `python sdk/hud.py pack plugins/Badge`. See the [SDK](docs/sdk.md) for optional Python processing.

Use **Discover & install → GitHub → Connect** to verify the [official index](https://github.com/alvinfunborn/screen-hud-registry), sync revocations and review downloads from [Releases](https://github.com/alvinfunborn/screen-hud-plugins/releases). See the [host review](docs/host-review.md) for release status.

## More desktop controls

1. Choose **Clock**, pick an output and click **Add & start**. No pixels are needed.
2. Add **InspectPoint** and choose **Select on screen**. Drag to mark a region or click for a single pixel. Right-click or choose **Cancel** to discard the selection. You can also enter physical pixel coordinates. Confirm the input and destination, then click **Run once**. A manual instance stays idle between requests.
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

Run trusted plugins only. Discovery reads static files. Packaged Python runs in Windows AppContainer without network capabilities. Development folders and legacy Python retain the current user's file and network access. Permissions are self-declared. Legacy plugins can install dependencies or send frames externally. The host captures a display before delivering cropped regions to subscribers. It attempts to exclude its own overlays from capture. Local masks do not guarantee redaction in a recording or shared screen.

Optional MCP access is off by default. Enabling it allows local programs running as your user to inspect status and event text, control approved instances and show temporary text. Configure a stdio client to run `uv run /absolute/path/to/mcp-server/server.py`. The tools are `status`, `control` and `annotate`.

## Build and test

Install Node.js, the Rust MSVC toolchain and Visual Studio C++ build tools. Set `SCREENHUD_PYTHON` to select a specific interpreter instead of `python` on PATH. Settings checks Python and offers a managed Python 3.12 download when Python is missing and uv is present. It also offers Chinese or English UI and optional global shortcuts for visibility, switching scenes and stopping all instances.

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

Run `python sdk/portable.py` to build the portable ZIP with a clean configuration and selected plugin files. Alternatively, distribute `src-tauri/target/release/screen-hud.exe` with the selected plugin directories. Exclude local photos, caches, secrets and development settings. Optional configuration defaults for new inputs and legacy plugins without an interval are shown below.

```toml
[monitoring]
capture_scale = 1.0
interval = 16

[system]
log_level = "info"
```
