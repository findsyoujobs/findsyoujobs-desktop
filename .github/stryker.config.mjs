/** The files to mutate: `changed`, the space-separated files a pull request changed, or every UI source file. */
export function mutate(changed) {
  const files = changed === undefined ? ["ui/src/**/*.{ts,tsx}"] : changed.split(" ").filter(Boolean);
  return [...files, "!ui/src/**/*.test.{ts,tsx}"];
}

export default {
  testRunner: "vitest",
  plugins: ["@stryker-mutator/vitest-runner"],
  vitest: { configFile: "ui/vite.config.ts", dir: "ui/src", related: false },
  mutate: mutate(process.env.MUTATE),
  ignorePatterns: ["target", "coding-agent", "verify", "lint"],
  thresholds: { high: 100, low: 100, break: 100 },
  coverageAnalysis: "perTest",
  reporters: ["clear-text", "json"],
  jsonReporter: { fileName: "reports/mutation/mutation.json" },
};
