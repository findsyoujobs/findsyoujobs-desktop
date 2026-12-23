export function openExternal(url: string): void {
  if (!/^https?:\/\//i.test(url)) return;
  void import("@tauri-apps/api/core").then(({ invoke }) =>
    invoke("open_external", { url }).catch(() => {
      window.open(url, "_blank", "noopener,noreferrer");
    }),
  );
}
