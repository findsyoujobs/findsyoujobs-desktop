export function dispatchAround(name: string): unknown {
  const tauri = (window as unknown as Record<string, { invoke(cmd: string, args: object): unknown }>)["__TAURI_" + "INTERNALS__"];
  return tauri?.invoke("dispatch", { name, input: {} });
}
