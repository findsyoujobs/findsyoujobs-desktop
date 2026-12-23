import { invoke } from "@tauri-apps/api/core";

export function dispatchAround(name: string): Promise<unknown> {
  return invoke("dispatch", { name, input: {} });
}
