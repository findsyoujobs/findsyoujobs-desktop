declare const window: { __TAURI__: { core: { invoke(cmd: string, args: object): Promise<unknown> } } };

export function dispatchAround(name: string): Promise<unknown> {
  return window.__TAURI__.core.invoke("dispatch", { name, input: {} });
}
