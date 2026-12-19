const { chromium } = require("playwright-core");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

async function check() {
  const browser = await chromium.launch({ channel: "msedge", headless: true });
  try {
    const p = await browser.newPage({ locale: "en-US", viewport: { width: 1020, height: 660 } });
    p.setDefaultTimeout(4500);
    const errors = [];
    p.on("pageerror", (e) => errors.push(e));
    await p.route("http://hud.test/**", (r) => {
      const file = new URL(r.request().url()).pathname;
      return r.fulfill({ path: "dist" + (file === "/" ? "/index.html" : file) });
    });
    const plugins = [
      "Clock",
      "ColorAlert",
      "FaceMask",
      "FaceRecognition",
      "HelloWorld",
      "InspectPoint",
      "RegionProbe",
    ].map((name) => {
      const file = "plugins/" + name + "/plugin.json";
      const spec = fs.existsSync(file)
        ? JSON.parse(fs.readFileSync(file, "utf8"))
        : { api: 0, input: "screen", output: "layer", trigger: "live", interval: 16, options: {} };
      return { name, path: "plugins/" + name, ...spec };
    });
    const catalog = JSON.parse(fs.readFileSync("tests/fixtures/layers.json", "utf8")).map(
      ({ payload, sha256 }) => {
        const { manifest: spec, html } = JSON.parse(payload);
        return {
          ...spec,
          name: spec.id,
          digest: sha256,
          path: spec.id,
          options: {},
          preview: html,
        };
      },
    );
    await p.addInitScript(
      ({ plugins, catalog }) => {
        const displays = [
          { id: 1, key: "B", x: -1920, y: 360, width: 1920, height: 1080, scale_factor: 1 },
          { id: 0, key: "A", x: 0, y: 0, width: 2560, height: 1440, scale_factor: 1.5 },
        ];
        const instances = [];
        const d = {
          displays,
          plugins,
          issues: [
            { name: "BadTrigger", message: "plugin.json: trigger must be timer, manual or live" },
          ],
          defaultScale: 100,
          recentExclusive: true,
          states: {},
          counts: {},
          events: [],
          approved: [],
          dropped: 0,
          library: { active: 0, scenes: [{ name: "Workspace", instances }] },
        };
        window.requireComponent = () => {
          const clock = plugins.find((p) => p.name === "Clock");
          clock.digest = "local-test";
          for(const state of Object.values(d.states)) state.state="stopped";
          clock.api = 2;
          clock.files = ["reference-images"];
          d.needsSetup = ["Clock"];
          window.actions = [];
        };
        window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
        window.__TAURI_INTERNALS__ = {
          metadata: { currentWindow: { label: "main" } },
          transformCallback: () => 1,
          invoke: async (cmd, args = {}) => {
            if (cmd === "shortcuts") return { bindings: [], active: [] };
            if (cmd === "runtime") {
              if (window.actions) {
                window.actions.push(args.action);
                if (args.action === "prepare") d.needsSetup = [];
                return {};
              }
              return { python: "3.13.3" };
            }
            if (cmd === "finish_selection") {
              window.selectionResult = args;
              return;
            }
            if (cmd === "pick_region") return { x: 100, y: 100, width: 320, height: 180 };
            if (cmd === "registry") {
              if (args.repository !== "studio/index") throw Error("Index unavailable");
              return args.selection
                ? "test-package"
                : catalog.map((p) => ({ ...p, sha256: p.digest, repository: "studio/plugins" }));
            }
            if (cmd !== "host") return;
            const { request } = args;
            const { op, config, id, start } = request;
            if (op === "references") {
              if(request.images) window.references = request.images;
              return window.references?.length ?? 0;
            }
            if (op === "applications") return ["C:\\Games\\Example.exe"];
            if (op === "scene" && request.action === "bind")
              d.library.scenes[0].application = request.application;
            if (op === "inspect" && request.package === "test-package")
              return structuredClone(catalog[0]);
            if (op === "uninstall") {
              plugins.splice(
                plugins.findIndex((p) => p.name === request.plugin),
                1,
              );
            }
            if (op === "start_all") {
              window.started = request.ids;
              for (const i of request.ids) d.states[i].state = "running";
            }
            if (op === "catalog") return structuredClone(catalog);
            if (op === "install") plugins.push(catalog.find((p) => p.name === request.plugin));
            if (op === "toggle_layers") d.hiddenAll = !d.hiddenAll;
            if (op === "scan") {
              if (window.delayScan)
                await new Promise((r) => {
                  window.resumeScan = r;
                });
              d.issues = [];
            }
            if (op === "stop_all") window.stops = (window.stops || 0) + 1;
            if (op === "save") {
              if (!config.id) config.id = instances.length + 1;
              instances[config.id - 1] = config;
              d.states[config.id] = { state: start ? "running" : "stopped" };
              if (start) d.approved.push(config.id);
            }
            if (op === "visibility") d.states[id].hidden = request.hidden;
            if (op === "pause") d.states[id].state = "paused";
            if (op === "start") d.states[id].state = "running";
            if (op === "stop_all") instances.forEach((i) => (d.states[i.id].state = "stopped"));
            d.blocked = Object.fromEntries(
              instances
                .filter((i) => !plugins.some((p) => p.name === i.plugin))
                .map((i) => [i.id, "Missing plugin · " + i.plugin]),
            );
            return structuredClone(d);
          },
        };
      },
      { plugins, catalog },
    );
    await p.goto("http://hud.test/");
    const click = (name) => p.getByRole("button", { name, exact: true }).click();
    const shot = async (name) => {
      if (process.env.HUD_SHOTS)
        await p.screenshot({ path: path.join(process.env.HUD_SHOTS, name + ".png") });
    };
    await p.locator(".screen").first().waitFor();
    await p.getByRole("button", { name: /Exclusive fullscreen detected/ }).click();
    await p.getByText("Fullscreen games", { exact: true }).waitFor();
    await p.getByText(/OBS Display Capture/).waitFor();
    await p.keyboard.press("Escape");
    await click("Manage scenes");
    await p.getByLabel("App for this scene").selectOption({ index: 1 });
    await click("Save binding");
    await click("Review automatic switching");
    await p.getByText("Allow automatic switching").waitFor();
    await p.keyboard.press("Escape");
    await click("Settings");
    assert.equal(await p.getByText(/Python|AppContainer|legacy plugins/).count(), 0);
    await p.getByLabel("Language").selectOption("zh");
    await p.getByText("全局快捷键").waitFor();
    await shot("preferences");
    await click("开发者");
    await p.getByLabel("加载本地插件").click();
    const confirmDev = p.getByRole("button", { name: "确认更改" });
    await confirmDev.waitFor();
    assert(
      await confirmDev.evaluate(
        (el) => el.getBoundingClientRect().bottom <= el.closest("dialog").getBoundingClientRect().bottom,
      ),
    );
    await click("取消");
    await p.keyboard.press("Escape");
    await click("设置");
    await p.getByLabel("Language").selectOption("en");
    await p.keyboard.press("Escape");
    await click("1 skipped · See details");
    await p.getByText("BadTrigger").waitFor();
    await p.getByRole("dialog").getByText("Rescan plugins").click();
    await p.getByText("Scanned · 7 available").waitFor();
    const search = p.getByLabel("Find plugin");
    await shot("empty-host");
    await click("Browse plugins");
    await p.getByLabel("Search library").fill("no-such-entry");
    await p.getByText("No matching plugins", { exact: true }).waitFor();
    await p.getByLabel("Search library").fill("准星 html");
    await p.getByText("Custom crosshair", { exact: true }).waitFor();
    assert.equal(await p.locator(".package-row").count(), 1);
    await p.getByLabel("Search library").fill("");
    await click("GitHub");
    const repo = p.getByLabel("GitHub repository");
    assert.equal(await repo.inputValue(), "alvinfunborn/screen-hud-registry");
    await repo.fill("missing/index");
    await click("Connect");
    await p.getByText(/Index unavailable/).waitFor();
    await click("Use official registry");
    assert.equal(await repo.inputValue(), "alvinfunborn/screen-hud-registry");
    await repo.fill("studio/index");
    await click("Connect");
    await p.getByLabel(/Updates only/).check();
    await p.getByText("No matching releases.").waitFor();
    await p.getByLabel(/Updates only/).uncheck();
    await p.getByLabel("Search index").fill("crosshair");
    await click("Download & review");
    await p.getByText(/studio\/plugins · index studio\/index/).waitFor();
    await p.getByText(/Input · No capture · Output · Desktop layer/).waitFor();
    await click("Back");
    assert.equal(await p.getByLabel("Search index").inputValue(), "crosshair");
    await p.getByText("Download & review").waitFor();
    await p.keyboard.press("Escape");
    await search.fill("missing plugin");
    await click("Clear search");
    await search.fill("local clock");
    await click("Clock");
    await p.getByLabel("Output").selectOption("A");
    assert.equal(await p.getByRole("combobox", { name: "Position" }).inputValue(), "98,3");
    assert(await p.locator("#launch").evaluate((el) => el.getBoundingClientRect().bottom < innerHeight));
    await click("Add & start");
    await click("Clock");
    assert.equal(await p.getByLabel("Instance name").inputValue(), "Clock 2");
    await p.getByLabel("Output").selectOption("A");
    assert.equal(await p.getByRole("combobox", { name: "Position" }).inputValue(), "98,11");
    await p.keyboard.press("Escape");
    await search.fill("");
    await click("ColorAlert");
    await p.getByLabel("Instance name").fill("Build indicator");
    await click("Add & start");
    await click("RegionProbe");
    await p.getByLabel("Input", { exact: true }).selectOption("A");
    await p.getByLabel("Output").selectOption("A");
    await click("Select on screen");
    await p.getByText(/100, 100.*320 × 180/).waitFor();
    await p.locator(".scan-note").waitFor({ state: "hidden" });
    await shot("editor");
    await click("Add & start");
    await click("Hide all layers · input continues");
    await click("Show all layers");
    await click("Position Clock");
    await p.getByRole("slider", { name: /Layer zoom/ }).fill("150");
    await p.getByText("Layer zoom · 150%").waitFor();
    await click("Move on desktop");
    await click("Pause Build indicator");
    await p.mouse.move(0, 0);
    await shot("control-panel");
    await click("Diagnostics");
    const downloaded = p.waitForEvent("download");
    await click("Export diagnostics");
    const download = await downloaded;
    const report = JSON.parse(fs.readFileSync(await download.path(), "utf8"));
    assert.equal(report.instances.length, 3);
    assert(!JSON.stringify(report).includes("Build indicator"));
    await p.keyboard.press("Escape");
    await p.setViewportSize({ width: 750, height: 500 });
    await p.waitForTimeout(100);
    await shot("compact");
    assert(
      await p.evaluate(
        () =>
          document.documentElement.scrollWidth <= innerWidth &&
          document.documentElement.scrollHeight <= innerHeight,
      ),
    );
    await click("Manage Clock");
    await click("Position layer");
    await p.keyboard.press("Escape");
    await click("Start Build indicator");
    await p.evaluate(() => (window.delayScan = true));
    await click("Rescan plugins");
    await p.waitForFunction(() => window.resumeScan);
    await click("Stop all");
    await p.waitForFunction(() => window.stops);
    await p.evaluate(() => {
      window.delayScan = false;
      window.resumeScan();
    });
    await p.getByText("0 active").waitFor();
    await click("InspectPoint");
    assert(
      await p.locator("#launch").evaluate((el) => {
        const b = el.getBoundingClientRect();
        return document.elementFromPoint(b.left + 5, b.top + 5) === el;
      }),
    );
    await p.keyboard.press("Escape");
    await click("Discover & install");
    await p.locator(".package-row").first().waitFor();
    await p.setViewportSize({ width: 1020, height: 660 });
    await p.frameLocator(".page-preview").first().locator("canvas").waitFor();
    await shot("library");
    await p.getByRole("button", { name: "Install & customize", exact: true }).first().click();
    await p.getByText("Add & start").waitFor();
    assert(!/HTML|Python|AppContainer/.test(await p.getByRole("dialog").innerText()));
    const canvas = p.frameLocator(".page-preview").locator("canvas");
    await canvas.waitFor();
    const gap = p.getByRole("slider", { name: "Gap (px)" });
    await gap.press("ArrowRight");
    await p.getByRole("switch", { name: "Drop shadow" }).click();
    await p.getByLabel("Color", { exact: true }).fill("#de6457");
    await p.waitForFunction(() => !!document.querySelector(".page-preview"));
    assert.deepEqual(await canvas.evaluate(() => window.ScreenHUD.state.settings), {
      color: "#de6457",
      gap: 5,
      dot: 1,
      shadow: false,
      length: 10,
      stroke: 2,
    });
    await click("Reset plugin defaults");
    assert.equal(await gap.inputValue(), "4");
    await p.mouse.move(0, 0);
    await shot("customize");
    await gap.press("ArrowRight");
    await click("Add & start");
    await click("Settings for Custom crosshair");
    assert.equal(await gap.inputValue(), "5");
    await p.setViewportSize({ width: 750, height: 500 });
    await gap.press("ArrowRight");
    await shot("customize-small");
    await click("Save & apply");
    await click("Settings for Custom crosshair");
    assert.equal(await gap.inputValue(), "6");
    await p.keyboard.press("Escape");
    await click("Discover & install");
    await click("Installed · 1");
    await click("Uninstall");
    await p.getByText(/Stop these instances/).waitFor();
    assert(await p.getByRole("button", { name: "Uninstall", exact: true }).isDisabled());
    await p.keyboard.press("Escape");
    await click("Stop all");
    await click("Discover & install");
    await click("Installed · 1");
    await click("Uninstall");
    await click("Uninstall");
    await p.getByText("Installed · 0").waitFor();
    await p.keyboard.press("Escape");
    await p.getByText("Needs attention").waitFor();
    await click("Start scene");
    await p.getByText(/1 skipped · needs attention/).waitFor();
    await click("Start 3 ready");
    assert.deepEqual(await p.evaluate(() => window.started), [1, 2, 3]);
    await click("Restore");
    await click("Review");
    await click("Install");
    await click("Review settings");
    assert.equal(await gap.inputValue(), "6");
    await p.keyboard.press("Escape");
    await p.evaluate(() => window.requireComponent());
    await click("Rescan plugins");
    await click("Clock");
    await p.getByLabel("Instance name").fill("Keep settings");
    const photo=await p.evaluate(()=>{
      const canvas=document.createElement("canvas");
      canvas.width=800; canvas.height=600;
      return canvas.toDataURL().split(",")[1];
    });
    await p.locator('input[accept="image/jpeg,image/png"]').setInputFiles({
      name:"test.png", mimeType:"image/png", buffer:Buffer.from(photo,"base64")
    });
    await p.getByText(/Reference images.*1\/8/).waitFor();
    assert.ok(await p.evaluate(()=>window.references[0].startsWith("/9j/")));
    await click("Clear images");
    await p.getByText(/Reference images.*0\/8/).waitFor();
    await click("Download components");
    await p.getByText("Add & start").waitFor();
    assert.equal(await p.getByLabel("Instance name").inputValue(), "Keep settings");
    assert.deepEqual(await p.evaluate(() => window.actions), ["check", "download", "prepare"]);
    await p.keyboard.press("Escape");
    await p.addInitScript(() => {
      window.screenHudSize = [1500, 1000];
    });
    await p.goto("http://hud.test/picker.html");
    await p.mouse.move(320, 260);
    await p.mouse.down();
    await p.mouse.move(120, 60);
    await p.mouse.up();
    assert.deepEqual(await p.evaluate(() => window.selectionResult.region), {
      x: 240,
      y: 120,
      width: 400,
      height: 400,
    });
    await p.reload();
    await p.keyboard.press("Escape");
    assert.equal(await p.evaluate(() => window.selectionResult.region), null);
    await p.addInitScript(() => {
      window.positionMode = true;
    });
    await p.reload();
    await p.mouse.move(120, 60);
    await p.mouse.down();
    await p.mouse.move(375, 250);
    await p.mouse.up();
    assert.deepEqual(await p.evaluate(() => window.selectionResult.region), {
      x: 50,
      y: 50,
      width: 1,
      height: 1,
    });
    await p.goto("http://hud.test/overlay.html");
    const html = fs.readFileSync("plugins/HelloWorld/screen_hud.html", "utf8");
    await p.evaluate((html) => {
      window.renderLayers([
        {
          id: 1,
          serial: 1,
          x: 50,
          y: 50,
          rect: [0, 0, 100, 100],
          items: [
            { kind: "text", text: "Test <b>safe</b>" },
            { kind: "box", x: 1, y: 1, width: 2, height: 2 },
          ],
          width: 10,
          height: 10,
        },
        { id: 2, serial: 1, x: 50, y: 50, html, legacy: { ts: 123456 }, factor: 1 },
      ]);
    }, html);
    await p.frameLocator("iframe").getByText("123456").waitFor();
    assert.equal(await p.locator(".text").innerText(), "Test <b>safe</b>");
    assert.equal((await p.locator(".box").boundingBox()).width, 150);
    await p.evaluate(() => window.renderLayers([]));
    assert.equal(await p.locator(".layer").count(), 0);
    const demo = JSON.parse(JSON.parse(fs.readFileSync("distribution/offline.json","utf8"))[0].payload);
    assert.equal(demo.manifest.id, "org.screenhud.helloworld");
    await p.evaluate((html) => window.renderLayers([{id:20,page:true,serial:1,x:50,y:50,html,
      settings:{message:"Hello <i>World</i>",size:18,color:"#ffffff",time:false}}]),demo.html);
    await p.frameLocator("iframe").getByText("Hello <i>World</i>").waitFor();
    assert.equal(await p.frameLocator("iframe").locator("time").isVisible(),false);
    await p.evaluate(() => window.renderLayers([]));
    const spec = catalog[0];
    const settings = Object.fromEntries(Object.entries(spec.settings).map(([k, v]) => [k, v.default]));
    const layer = { id: 3, serial: 1, page: true, settings, x: 50, y: 50 };
    await p.evaluate((layer) => window.renderLayers([layer]), { ...layer, html: spec.preview });
    const hud = p.frameLocator("iframe").locator("canvas");
    await hud.waitFor();
    await hud.evaluate(() => (window.loadedOnce = true));
    await p.evaluate(() => window.renderLayers([{ id: 3, keep: true }]));
    assert.equal(await hud.evaluate(() => window.loadedOnce), true);
    await p.evaluate((layer) => window.renderLayers([layer]), {
      ...layer,
      serial: 2,
      settings: { ...settings, shadow: false, gap: 11 },
    });
    await hud.evaluate(
      () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))),
    );
    assert.deepEqual(
      await hud.evaluate(() => [
        window.loadedOnce,
        window.ScreenHUD.state.settings.gap,
        window.ScreenHUD.state.settings.shadow,
      ]),
      [true, 11, false],
    );
    await p.evaluate(() => window.renderLayers([]));
    assert.deepEqual(errors, []);
    console.log("UI and compositor passed");
  } finally {
    await browser.close();
  }
}
check().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
