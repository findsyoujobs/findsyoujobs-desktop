import { fileURLToPath } from "node:url";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [tailwindcss()],
  clearScreen: false,
  server: { port: 1520, strictPort: true },
  build: { assetsInlineLimit: 0 },
  test: {
    setupFiles: [fileURLToPath(new URL("src/tests/setup.ts", import.meta.url))],
    testTimeout: 30_000,
    css: { include: [/index\.css\?inline$/] },
  },
});
