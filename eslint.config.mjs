import tseslint from "typescript-eslint";
import bans from "./lint/eslint.bans.mjs";

export default [
  { ignores: ["ui/dist/"] },
  { files: ["**/*.{ts,tsx}"], languageOptions: { parser: tseslint.parser } },
  ...bans,
];
