import { writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { defineConfig, type Plugin } from "vite";

const buildId = Date.now().toString(36);

function writeBuildStamp(outDir: string): Plugin {
  return {
    name: "vigil-build-stamp",
    closeBundle() {
      writeFileSync(resolve(outDir, "build.json"), JSON.stringify({ buildId }) + "\n");
    },
  };
}

const outDir = resolve(import.meta.dirname, "dist");

// background (ES modül service worker) + popup ve engel sayfası. content script ayrı yapılandırmada (IIFE).
export default defineConfig({
  root: resolve(import.meta.dirname, "src"),
  publicDir: resolve(import.meta.dirname, "public"),
  define: { __VIGIL_BUILD_ID__: JSON.stringify(buildId) },
  plugins: [writeBuildStamp(outDir)],
  build: {
    outDir,
    emptyOutDir: true,
    target: "es2022",
    modulePreload: false,
    rollupOptions: {
      input: {
        background: resolve(import.meta.dirname, "src/background.ts"),
        popup: resolve(import.meta.dirname, "src/popup/popup.html"),
        blocked: resolve(import.meta.dirname, "src/pages/blocked.html"),
      },
      output: { entryFileNames: "[name].js", chunkFileNames: "chunks/[name]-[hash].js", assetFileNames: "assets/[name]-[hash][extname]" },
    },
  },
});
