import { call, CoreError } from "../api/client";
import type { ImportedResume, Resume } from "../api/types";

const mostBytes = 20 * 2 ** 20;

type Loading = { phase: "loading" };
type Unopened = { phase: "unopened"; error: unknown };
export type Kept = { phase: "kept"; resume: Resume | null };
type Reading = { phase: "reading"; file: File };
type Unread = { phase: "unread"; file: File; error: unknown };
/** A file the app read and has not saved. `error` says why its last save failed. */
export type Read = { phase: "read"; file: File; imported: ImportedResume; saving: boolean; error?: unknown };

export type ResumeState = { kept: Loading | Unopened | Kept; picked?: Reading | Unread | Read };
export type ResumeStore = {
  read: () => ResumeState;
  subscribe: (changed: () => void) => () => void;
  open: () => void;
  pick: (file: File) => void;
  drop: () => void;
  use: (read: Read) => void;
};

async function base64(file: File): Promise<string> {
  if (file.size > mostBytes) {
    throw new CoreError("resume.import", "doc_too_large", `the file has ${file.size} bytes`);
  }
  const url = await new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error ?? new Error("the file did not open"));
    reader.readAsDataURL(file);
  });
  return url.split(",")[1] ?? "";
}

/** Asks the core for the kept resume, and takes a file the user picks from its bytes to the kept resume. */
export function startResume(): ResumeStore {
  const watchers = new Set<() => void>();
  let state: ResumeState = { kept: { phase: "loading" } };

  function show(next: ResumeState): void {
    state = next;
    for (const changed of watchers) {
      changed();
    }
  }

  async function open(): Promise<void> {
    show({ kept: { phase: "loading" } });
    try {
      show({ kept: { phase: "kept", resume: await call("resume.get", {}) } });
    } catch (error: unknown) {
      reportError(error);
      show({ kept: { phase: "unopened", error } });
    }
  }

  async function pick(file: File): Promise<void> {
    const picked: Reading = { phase: "reading", file };
    const dropped = (): boolean => state.picked !== picked;
    show({ ...state, picked });
    try {
      const imported = await call("resume.import", { filename: file.name, bytes: await base64(file) });
      if (dropped()) return;
      const read: Read = { phase: "read", file, imported, saving: false };
      show({ ...state, picked: read });
      if (state.kept.phase === "kept" && state.kept.resume === null) await use(read);
    } catch (error: unknown) {
      if (dropped()) return;
      reportError(error);
      show({ ...state, picked: { phase: "unread", file, error } });
    }
  }

  async function use(read: Read): Promise<void> {
    const { file, imported } = read;
    show({ ...state, picked: { phase: "read", file, imported, saving: true } });
    try {
      const resume = await call("resume.save", {
        markdown: imported.markdown,
        source_format: imported.format,
        source_filename: file.name,
      });
      show({ kept: { phase: "kept", resume } });
    } catch (error: unknown) {
      reportError(error);
      show({ ...state, picked: { phase: "read", file, imported, saving: false, error } });
    }
  }

  void open();

  return {
    read: () => state,
    subscribe(changed) {
      watchers.add(changed);
      return () => {
        watchers.delete(changed);
      };
    },
    open: () => void open(),
    pick: (file) => void pick(file),
    drop: () => show({ kept: state.kept }),
    use: (read) => void use(read),
  };
}
