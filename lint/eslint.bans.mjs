const table = "coding-agent/AGENTS.md, the rule table";
const effect = `ban B3: an effect that syncs state is the old app's ca3607e mistake. Derive the value while rendering, act in the event's handler, or read the store's hook (${table})`;
const timer = `ban B2: a timer hides a race. Wait on the event or the condition. A deliberate pace calls the pacing function only (${table})`;
const swallow = `ban B1: this catch never reads its error, so the failure is silent. Bind the error, then rethrow it or show it (${table})`;
const timers = ["setTimeout", "setInterval", "requestAnimationFrame", "requestIdleCallback"];

export default [
  {
    files: ["**/*.{ts,tsx,js,jsx,mjs,cjs}"],
    rules: {
      "no-restricted-imports": [
        "error",
        { paths: [{ name: "react", importNames: ["useEffect", "useLayoutEffect"], message: effect }] },
      ],
      "no-restricted-syntax": [
        "error",
        { selector: "MemberExpression[object.name='React'][property.name=/^use(Layout)?Effect$/]", message: effect },
        { selector: "CatchClause[param=null]", message: swallow },
        { selector: "CallExpression[callee.property.name='catch'] > :function[params.length=0]", message: swallow },
      ],
      "no-restricted-globals": ["error", ...timers.map((name) => ({ name, message: timer }))],
      "no-restricted-properties": [
        "error",
        ...["window", "globalThis", "self"].flatMap((object) =>
          timers.map((property) => ({ object, property, message: timer })),
        ),
      ],
    },
  },
];
