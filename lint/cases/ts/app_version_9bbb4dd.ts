declare const __APP_VERSION__: string;

export async function rawAppVersion(): Promise<string> {
  try {
    const { getVersion } = await import("@tauri-apps/api/app");
    return await getVersion();
  } catch {
    return __APP_VERSION__;
  }
}
