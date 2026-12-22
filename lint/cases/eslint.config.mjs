import tseslint from "typescript-eslint";
import bans from "../eslint.bans.mjs";

export default [{ files: ["**/*.{ts,tsx}"], languageOptions: { parser: tseslint.parser } }, ...bans];
