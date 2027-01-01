import { fileURLToPath } from "node:url";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig, type Plugin } from "vitest/config";

const freshStyles: Plugin = {
  name: "fresh-styles",
  configureVitest: ({ defineCacheKeyGenerator }) => defineCacheKeyGenerator(({ id }) => (id.includes("/index.css") ? false : undefined)),
};

export default defineConfig({
  plugins: [tailwindcss(), freshStyles],
  clearScreen: false,
  server: { port: 1520, strictPort: true },
  build: { assetsInlineLimit: 0 },
  test: {
    setupFiles: [fileURLToPath(new URL("src/tests/setup.ts", import.meta.url))],
    testTimeout: 30_000,
    css: { include: [/index\.css\?inline$/] },
  },
});
