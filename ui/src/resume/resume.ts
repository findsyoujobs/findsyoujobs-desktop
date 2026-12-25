import { call, CoreError, type Input } from "../api/client";
import type { ImportedResume, Resume } from "../api/types";

const mostBytes = 20 * 2 ** 20;

type Loading = { phase: "loading" };
type Unopened = { phase: "unopened"; error: unknown };
type Kept = { phase: "kept"; resume: Resume | null };
type Reading = { phase: "reading"; file: File };
type Unread = { phase: "unread"; file: File; error: unknown };
type Save = { saving: boolean; error: unknown };
/** A file the app read and has not saved. `error` says why its last save failed. */
export type Read = Save & { phase: "read"; file: File; imported: ImportedResume };
/** The kept resume with the user's changes, which the app has not saved. `error` says why the last save failed. */
export type Editing = Save & { phase: "editing"; resume: Resume; markdown: string };

export type ResumeState = { kept: Loading | Unopened | Kept; work?: Reading | Unread | Read | Editing };
export type ResumeStore = {
  read: () => ResumeState;
  subscribe: (changed: () => void) => () => void;
  open: () => void;
  pick: (file: File) => void;
  drop: () => void;
  use: (read: Read) => void;
  edit: (resume: Resume) => void;
  write: (editing: Editing, markdown: string) => void;
  save: (editing: Editing) => void;
};

/** The browser read a picked file and gave no base64 text. It is a bug, so it has no error code to show. */
export class NoBase64 extends Error {
  constructor(url: string) {
    super(`the browser read the file as a data URL with no comma: ${url.slice(0, 80)}`);
    this.name = "NoBase64";
  }
}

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
  const [, bytes] = url.split(",");
  if (bytes === undefined) throw new NoBase64(url);
  return bytes;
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
    const work: Reading = { phase: "reading", file };
    const dropped = (): boolean => state.work !== work;
    show({ ...state, work });
    try {
      const imported = await call("resume.import", { filename: file.name, bytes: await base64(file) });
      if (dropped()) return;
      show({ ...state, work: { phase: "read", file, imported, saving: false, error: undefined } });
    } catch (error: unknown) {
      if (dropped()) return;
      reportError(error);
      show({ ...state, work: { phase: "unread", file, error } });
    }
  }

  async function save(work: Read | Editing, input: Input<"resume.save">): Promise<void> {
    show({ ...state, work: { ...work, saving: true, error: undefined } });
    try {
      show({ kept: { phase: "kept", resume: await call("resume.save", input) } });
    } catch (error: unknown) {
      reportError(error);
      show({ ...state, work: { ...work, saving: false, error } });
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
    use(read) {
      const { file, imported } = read;
      void save(read, { markdown: imported.markdown, source_format: imported.format, source_filename: file.name });
    },
    edit(resume) {
      show({ ...state, work: { phase: "editing", resume, markdown: resume.markdown, saving: false, error: undefined } });
    },
    write: (editing, markdown) => show({ ...state, work: { ...editing, markdown } }),
    save(editing) {
      const { resume, markdown } = editing;
      void save(editing, { markdown, source_format: resume.source_format, source_filename: resume.source_filename, is_edit: true });
    },
  };
}
