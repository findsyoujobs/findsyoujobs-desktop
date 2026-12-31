const table = "coding-agent/agents/ci-and-merge.md, the rules table";
const effect = `ban B3: an effect that syncs state is the old app's ca3607e mistake. Derive the value while rendering, act in the event's handler, or read the store's hook (${table})`;
const timer = `ban B2: a timer hides a race. Wait on the event or the condition. A deliberate pace calls the pacing function only (${table})`;
const swallow = `ban B1: this catch never reads its error, so the failure is silent. Bind the error, then rethrow it or show it (${table})`;
const tauri = `ban B4: only ui/src/api/client.ts imports @tauri-apps/api, so every call to the core takes its types from types.ts. Use call() or on() from the client (${table})`;
const unread = `ban B4: ESLint cannot read which module this loads, so it could load @tauri-apps/api past the client. Import by a string literal (${table})`;
const globals = `ban B4: only ui/src/api/client.ts reaches Tauri, and __TAURI__ and __TAURI_INTERNALS__ reach it past the client. Use call() or on() from the client (${table})`;
const held = `ban B4: a key built at run time can name Tauri's globals past the client. Use window, globalThis and self only before a dot or a string literal key (${table})`;
const fromTest = `ban B4: a test file may import @tauri-apps/api, so code that imports a test file reaches Tauri past the client. Move the code out of the test file (${table})`;
const timers = ["setTimeout", "setInterval", "requestAnimationFrame", "requestIdleCallback"];
const tauriSource = "[source.value=/(^|\\/)@tauri-apps\\/api(\\/|$)/]";
const testSource = "[source.value=/\\.test(\\.[cm]?[jt]sx?)?$/]";
const tauriGlobal = "/^__TAURI(_INTERNALS)?__$/";
const imports = ["ImportDeclaration", "ImportExpression", "ExportNamedDeclaration", "ExportAllDeclaration"];
const testFiles = "**/*.test.{ts,tsx,js,mjs}";

const everywhere = [
  { selector: "MemberExpression[object.name='React'][property.name=/^use(Layout)?Effect$/]", message: effect },
  { selector: "CatchClause[param=null]", message: swallow },
  { selector: "CallExpression[callee.property.name='catch'] > :function[params.length=0]", message: swallow },
  { selector: "ImportExpression[source.type!='Literal']", message: unread },
  { selector: "MemberExpression[object.type='MetaProperty'][property.name=/^glob/]", message: unread },
];
const tauriImports = imports.map((node) => ({ selector: `${node}${tauriSource}`, message: tauri }));
const tauriGlobals = [
  {
    selector: `:matches(Identifier[name=${tauriGlobal}], Literal[value=${tauriGlobal}], TemplateElement[value.cooked=${tauriGlobal}])`,
    message: globals,
  },
];
const tauriGlobalHeld = {
  selector: [
    "Identifier[name=/^(window|globalThis|self)$/]",
    ":not(MemberExpression[computed=false] > Identifier)",
    ":not(MemberExpression[property.type='Literal'] > .object)",
    ":not(Property[shorthand=false] > .key)",
    ":not(TSPropertySignature > .key)",
  ].join(""),
  message: held,
};
const testImports = imports.map((node) => ({ selector: `${node}${testSource}`, message: fromTest }));

export default [
  {
    files: ["**/*.{ts,tsx,js,jsx,mjs,cjs}"],
    rules: {
      "no-constant-condition": "error",
      "no-restricted-imports": [
        "error",
        { paths: [{ name: "react", importNames: ["useEffect", "useLayoutEffect"], message: effect }] },
      ],
      "no-restricted-syntax": ["error", ...everywhere, ...tauriImports, ...tauriGlobals, tauriGlobalHeld, ...testImports],
      "no-restricted-globals": [
        "error",
        ...timers.map((name) => ({ name, message: timer })),
        { name: "require", message: unread },
      ],
      "no-restricted-properties": [
        "error",
        ...["window", "globalThis", "self"].flatMap((object) =>
          timers.map((property) => ({ object, property, message: timer })),
        ),
      ],
    },
  },
  {
    files: ["ui/src/api/client.ts"],
    rules: { "no-restricted-syntax": ["error", ...everywhere, ...testImports] },
  },
  {
    files: [testFiles],
    rules: { "no-restricted-syntax": ["error", ...everywhere, ...tauriGlobals] },
  },
];
