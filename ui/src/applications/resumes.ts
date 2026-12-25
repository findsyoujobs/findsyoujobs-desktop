import { call } from "../api/client";
import type { ApplicationCard, ApplicationResume, TailoredResume } from "../api/types";

type Act = "generate" | "stop" | "export" | "link";
type Detail = { phase: "loading" } | { phase: "unopened"; error: unknown } | { phase: "shown"; resume: ApplicationResume };
/** The user's own text of a resume, until the core keeps it. `error` says why the last save failed. */
export type Edit = { document: string; markdown: string; saving: boolean; error: unknown };
/** The resume the user reads. `exported` is the name of the file its last export wrote. `again` asks at once what a new version should do differently. */
export type Reading = {
  card: ApplicationCard;
  again: boolean;
  detail: Detail;
  exporting: boolean;
  exported?: string;
  failed?: { act: Act; error: unknown; retry: () => void };
};

export type TailoredState = { reading?: Reading; edits: ReadonlyMap<string, Edit> };
export type TailoredStore = {
  read: () => TailoredState;
  subscribe: (changed: () => void) => () => void;
  open: (card: ApplicationCard, again?: boolean) => void;
  close: () => void;
  refresh: () => void;
  generate: (id: string, guidance: string) => void;
  stop: (operation: string) => void;
  edit: (id: string, document: TailoredResume) => void;
  write: (id: string, markdown: string) => void;
  drop: (id: string) => void;
  save: (id: string) => void;
  exportPdf: (document: string) => void;
  openLink: (url: string) => void;
};

/** Asks the core for the resume of 1 application, 1 question at a time, so that the last answer is the newest. `saved` hears of each edit the core kept. */
export function startTailored(saved: () => void): TailoredStore {
  const watchers = new Set<() => void>();
  let state: TailoredState = { edits: new Map() };
  let turn = Promise.resolve();

  function show(next: Partial<TailoredState>): void {
    state = { ...state, ...next };
    for (const changed of watchers) {
      changed();
    }
  }

  function showReading(id: string, next: Partial<Reading>): void {
    if (state.reading?.card.id === id) show({ reading: { ...state.reading, ...next } });
  }

  function setEdit(id: string, edit: Edit | undefined): void {
    const edits = new Map(state.edits);
    if (edit === undefined) edits.delete(id);
    else edits.set(id, edit);
    show({ edits });
  }

  function inTurn(work: () => Promise<void>): void {
    turn = turn.then(work);
  }

  async function load(id: string): Promise<void> {
    if (state.reading?.card.id !== id) return;
    try {
      showReading(id, { detail: { phase: "shown", resume: await call("documents.get", { id }) } });
    } catch (error: unknown) {
      reportError(error);
      showReading(id, { detail: { phase: "unopened", error } });
    }
  }

  async function act(name: Act, id: string, work: () => Promise<Partial<Reading>>): Promise<void> {
    showReading(id, { failed: undefined, exported: undefined });
    try {
      showReading(id, await work());
    } catch (error: unknown) {
      reportError(error);
      showReading(id, { exporting: false, failed: { act: name, error, retry: () => start(name, work) } });
    }
  }

  function start(name: Act, work: () => Promise<Partial<Reading>>): void {
    const id = state.reading?.card.id;
    if (id !== undefined) inTurn(() => act(name, id, work));
  }

  async function save(id: string): Promise<void> {
    const edit = state.edits.get(id);
    if (edit === undefined) return;
    try {
      const resume = await call("documents.update", { id: edit.document, markdown: edit.markdown });
      setEdit(id, undefined);
      showReading(id, { detail: { phase: "shown", resume } });
      saved();
    } catch (error: unknown) {
      reportError(error);
      setEdit(id, { ...edit, saving: false, error });
    }
  }

  return {
    read: () => state,
    subscribe(changed) {
      watchers.add(changed);
      return () => {
        watchers.delete(changed);
      };
    },
    open(card, again = false) {
      show({ reading: { card, again, detail: { phase: "loading" }, exporting: false } });
      inTurn(() => load(card.id));
    },
    close: () => show({ reading: undefined }),
    refresh() {
      const id = state.reading?.card.id;
      if (id !== undefined) inTurn(() => load(id));
    },
    generate(id, guidance) {
      start("generate", async () => ({ detail: { phase: "shown", resume: await call("documents.generate", { application_id: id, guidance }) } }));
    },
    stop(operation) {
      start("stop", async () => {
        await call("operations.cancel", { id: operation });
        return {};
      });
    },
    edit: (id, { id: document, markdown }) => setEdit(id, { document, markdown, saving: false, error: undefined }),
    write(id, markdown) {
      const edit = state.edits.get(id);
      if (edit !== undefined) setEdit(id, { ...edit, markdown });
    },
    drop: (id) => setEdit(id, undefined),
    save(id) {
      const edit = state.edits.get(id);
      if (edit === undefined) return;
      setEdit(id, { ...edit, saving: true, error: undefined });
      inTurn(() => save(id));
    },
    exportPdf(document) {
      start("export", async () => {
        const { card } = state.reading ?? {};
        if (card !== undefined) showReading(card.id, { exporting: true });
        const { filename } = await call("documents.export_pdf", { id: document });
        return { exporting: false, exported: filename };
      });
    },
    openLink(url) {
      start("link", async () => {
        await call("app.open_external", { url });
        return {};
      });
    },
  };
}
