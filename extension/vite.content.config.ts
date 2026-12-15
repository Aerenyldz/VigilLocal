import { resolve } from "node:path";
import { defineConfig } from "vite";

// content script: tek dosya, IIFE (MV3 content script'leri ES modül import edemez). WASM içermez.
export default defineConfig({
  publicDir: false,
  build: {
    outDir: resolve(import.meta.dirname, "dist"),
    emptyOutDir: false,
    target: "es2022",
    lib: { entry: resolve(import.meta.dirname, "src/content.ts"), formats: ["iife"], name: "VigilContent", fileName: () => "content.js" },
  },
});
