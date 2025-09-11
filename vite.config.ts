import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import fs from "fs";
import { resolve, extname } from "path";

// https://vitejs.dev/config/
export default defineConfig({
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    fs: { strict: false, allow: [resolve(__dirname), resolve(__dirname, 'plugins')] },
  },
  envPrefix: ["VITE_", "TAURI_"],
  plugins: [
    // 在开发模式下通过 http 暴露项目根下的 plugins 目录，
    // 并对 html 走 Vite 的 transformIndexHtml 以支持裸模块导入
    {
      name: "serve-plugins",
      configureServer(server) {
        server.middlewares.use("/plugins", async (req, res, next) => {
          try {
            const urlPath = decodeURIComponent((req.url || "").replace(/^\/+/, ""));
            const filePath = resolve(__dirname, "plugins", urlPath);
            if (fs.existsSync(filePath) && fs.statSync(filePath).isFile()) {
              const ext = extname(filePath).toLowerCase();
              if (ext === ".html") {
                const html = fs.readFileSync(filePath, "utf8");
                // 确保外部页面能访问 Tauri API
                const transformed = await server.transformIndexHtml(`/plugins/${urlPath}`, html);
                res.setHeader("Content-Type", "text/html; charset=utf-8");
                res.end(transformed);
                return;
              }
              const types: Record<string, string> = {
                // JavaScript
                ".js": "application/javascript",
                ".mjs": "application/javascript",
                ".ts": "application/javascript",
                ".tsx": "application/javascript",
                ".jsx": "application/javascript",
                
                // CSS
                ".css": "text/css",
                ".scss": "text/css",
                ".sass": "text/css",
                ".less": "text/css",
                
                // 数据格式
                ".json": "application/json",
                ".xml": "application/xml",
                ".yaml": "application/x-yaml",
                ".yml": "application/x-yaml",
                ".toml": "application/toml",
                
                // 图片
                ".svg": "image/svg+xml",
                ".png": "image/png",
                ".jpg": "image/jpeg",
                ".jpeg": "image/jpeg",
                ".gif": "image/gif",
                ".webp": "image/webp",
                ".bmp": "image/bmp",
                ".ico": "image/x-icon",
                ".tiff": "image/tiff",
                ".tif": "image/tiff",
                
                // 字体
                ".woff": "font/woff",
                ".woff2": "font/woff2",
                ".ttf": "font/ttf",
              };
              res.setHeader("Content-Type", types[ext] || "application/octet-stream");
              res.end(fs.readFileSync(filePath));
              return;
            }
          } catch {}
          next();
        });
      },
    },
    react(),
  ],
  build: {
    target: process.platform === "win32" ? "chrome105" : "safari13",
    minify: process.env.TAURI_DEBUG ? false : "esbuild",
    sourcemap: !!process.env.TAURI_DEBUG,
    rollupOptions: {
      input: {
        main: resolve(__dirname, "index.html"),
        overlay: resolve(__dirname, "overlay.html"),
      },
    },
  },
}); 