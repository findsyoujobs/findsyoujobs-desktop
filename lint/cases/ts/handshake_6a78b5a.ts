export async function sidecarPort(invoke: () => Promise<number>, deadline: number): Promise<number> {
  for (;;) {
    try {
      return await invoke();
    } catch (e) {
      if (Date.now() >= deadline) throw e;
      await new Promise((r) => setTimeout(r, 250));
    }
  }
}
