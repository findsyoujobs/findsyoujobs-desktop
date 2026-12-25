import { call, CoreError, type Input } from "../api/client";
import type { ImportedResume, Resume } from "../api/types";

const mostBytes = 20 * 2 ** 20;

type Loading = { phase: "loading" };
type Unopened = { phase: "unopened"; error: unknown };
type Kept = { phase: "kept"; resume: Resume | null };
type Save = { saving: boolean; error: unknown };
/** A file the app read and has not saved. `error` says why its last save failed. */
export type Read = Save & { phase: "read"; file: File; imported: ImportedResume };
/** A file the app reads now. `before` is the unsaved one it would replace. */
type Reading = { phase: "reading"; file: File; before: Read | undefined };
/** Text the user changes and the app has not saved: that of the kept `resume`, or a new one's. `error` says why the last save failed. `check` is what the resume check says of a new text, or why it could not read it. */
export type Editing = Save & { phase: "editing"; resume: Resume | null; markdown: string; check?: { imported: ImportedResume } | { error: unknown } | undefined };

/** `unread` is the last picked file, when the app could not read it. */
export type ResumeState = { kept: Loading | Unopened | Kept; work?: Reading | Read | Editing | undefined; unread?: { file: File; error: unknown } };
export type ResumeStore = {
  read: () => ResumeState;
  subscribe: (changed: () => void) => () => void;
  open: () => void;
  pick: (file: File) => void;
  drop: () => void;
  use: (read: Read) => void;
  /** Opens the text of the kept resume, or an empty text for a new one. */
  edit: (resume: Resume | null) => void;
  write: (editing: Editing, markdown: string) => void;
  save: (editing: Editing) => void;
  /** Saves the file or the edit on the screen, if there is one, and tells if nothing is left to save. */
  keep: () => Promise<boolean>;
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

export function isChanged({ resume, markdown }: Editing): boolean {
  return markdown !== (resume?.markdown ?? "");
}

function inputOf(work: Read | Editing): Input<"resume.save"> {
  if (work.phase === "read") {
    const { file, imported } = work;
    return { markdown: imported.markdown, source_format: imported.format, source_filename: file.name };
  }
  const { resume, markdown } = work;
  if (resume === null) return { markdown, source_format: "typed" };
  return { markdown, source_format: resume.source_format, source_filename: resume.source_filename, is_edit: true };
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
    const { kept } = state;
    const before = state.work?.phase === "read" ? state.work : undefined;
    const work: Reading = { phase: "reading", file, before };
    const dropped = (): boolean => state.work !== work;
    show({ kept, work });
    try {
      const imported = await call("resume.import", { filename: file.name, bytes: await base64(file) });
      if (dropped()) return;
      show({ kept, work: { phase: "read", file, imported, saving: false, error: undefined } });
    } catch (error: unknown) {
      if (dropped()) return;
      reportError(error);
      show({ kept, work: before, unread: { file, error } });
    }
  }

  /** Keeps what the user typed. A new text gets the resume check too, and the last answer stays until the next one is in. */
  async function write(editing: Editing, markdown: string): Promise<void> {
    const isBlank = markdown.trim() === "";
    const work: Editing = { ...editing, markdown, check: isBlank ? undefined : editing.check };
    show({ ...state, work });
    if (isBlank || editing.resume !== null) return;
    const answer = (check: Editing["check"]): void => {
      if (state.work?.phase === "editing" && state.work.markdown === markdown) show({ ...state, work: { ...state.work, check } });
    };
    try {
      answer({ imported: await call("resume.import", { filename: "resume.md", bytes: await base64(new File([markdown], "resume.md")) }) });
    } catch (error: unknown) {
      reportError(error);
      answer({ error });
    }
  }

  async function save(work: Read | Editing): Promise<boolean> {
    show({ kept: state.kept, work: { ...work, saving: true, error: undefined } });
    try {
      show({ kept: { phase: "kept", resume: await call("resume.save", inputOf(work)) } });
      return true;
    } catch (error: unknown) {
      reportError(error);
      show({ ...state, work: { ...work, saving: false, error } });
      return false;
    }
  }

  async function keep(): Promise<boolean> {
    const { kept, work } = state;
    if (work?.phase === "read" || (work?.phase === "editing" && isChanged(work) && work.markdown.trim() !== "")) return save(work);
    show({ kept });
    return true;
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
    drop: () => show({ kept: state.kept, work: state.work?.phase === "reading" ? state.work.before : undefined }),
    use: (read) => void save(read),
    edit(resume) {
      show({ kept: state.kept, work: { phase: "editing", resume, markdown: resume?.markdown ?? "", saving: false, error: undefined } });
    },
    write: (editing, markdown) => void write(editing, markdown),
    save: (editing) => void save(editing),
    keep,
  };
}
