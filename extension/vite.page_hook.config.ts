import { resolve } from "node:path";
import { defineConfig } from "vite";

// MAIN world script: tek dosya IIFE (fetch / XHR / sendBeacon / form.submit kancası). WASM içermez.
export default defineConfig({
  publicDir: false,
  build: {
    outDir: resolve(import.meta.dirname, "dist"),
    emptyOutDir: false,
    target: "es2022",
    lib: { entry: resolve(import.meta.dirname, "src/page_hook.ts"), formats: ["iife"], name: "VigilPageHook", fileName: () => "page_hook.js" },
  },
});
