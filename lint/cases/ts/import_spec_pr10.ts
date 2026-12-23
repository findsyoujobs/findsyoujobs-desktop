const spec = "@tauri-apps/api/core";

export async function dispatchAround(name: string): Promise<unknown> {
  const { invoke } = await import(spec);
  return invoke("dispatch", { name, input: {} });
}
