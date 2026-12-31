import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [tailwindcss()],
  clearScreen: false,
  server: { port: 1520, strictPort: true },
  build: { assetsInlineLimit: 0 },
  test: { setupFiles: "src/tests/limits.ts", testTimeout: 60_000 },
});
