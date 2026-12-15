// Testlerden önce WASM paketinin varlığını garanti eder (yoksa derler).
import { existsSync } from "node:fs";
import { execSync } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
if (!existsSync(resolve(here, "../src/wasm/vigil_wasm_bg.wasm"))) {
  execSync("npm run wasm", { stdio: "inherit", cwd: resolve(here, "..") });
}
