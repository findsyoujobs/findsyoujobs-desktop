export function dispatchAround(name: string): Promise<unknown> {
  const { invoke } = require("@tauri-apps/api/core");
  return invoke("dispatch", { name, input: {} });
}
