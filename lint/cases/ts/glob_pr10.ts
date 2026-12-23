type Core = { invoke(cmd: string, args: object): Promise<unknown> };

const modules: Record<string, Core> = import.meta.glob("/node_modules/@tauri-apps/api/core.js", { eager: true });

export function dispatchAround(name: string): Promise<unknown> {
  return Object.values(modules)[0].invoke("dispatch", { name, input: {} });
}
