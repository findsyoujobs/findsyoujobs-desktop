import { type KeyboardEvent, useId, useRef, useState } from "react";
import { CoreError } from "../api/client";
import type { Translate } from "../i18n/i18n";
import { Icon } from "../icons";

const longest = 100;

/** What the list under the field holds. `endsAsTyped` tells if its last option is the text as typed. */
type Offer<T> = { options: T[]; endsAsTyped: boolean };
const nothing = { options: [], endsAsTyped: false };

type Props<T> = {
  t: Translate;
  /** The name of the list, such as "Job titles". */
  name: string;
  /** What the field asks for, such as "Add a title". */
  hint: string;
  items: readonly T[];
  words: (item: T) => string;
  /** The item for a text the core does not know. */
  typed: (text: string) => T;
  find?: (text: string) => Promise<T[]>;
  /** Why the last item can't go, when the list needs 1. */
  needsOne?: string;
  put: (items: T[]) => void;
};

/** A list of chips, with a field that suggests what to add. Enter takes the first suggestion, and the last one is the text as typed. */
export function Picker<T>({ t, name, hint, items, words, typed, find, needsOne, put }: Props<T>) {
  const id = useId();
  const input = useRef<HTMLInputElement>(null);
  const asked = useRef<Promise<Offer<T>>>(Promise.resolve(nothing));
  const [text, setText] = useState("");
  const [{ options, endsAsTyped }, setOffer] = useState<Offer<T>>(nothing);
  const [at, setAt] = useState(0);
  const [failed, setFailed] = useState<{ error: unknown }>();
  const locked = needsOne !== undefined && items.length === 1 ? needsOne : undefined;

  async function offer(next: string): Promise<Offer<T>> {
    if (next.trim() === "") return nothing;
    let found: T[] = [];
    try {
      found = find === undefined ? [] : await find(next);
      setFailed(undefined);
    } catch (error: unknown) {
      reportError(error);
      setFailed({ error });
    }
    const own = typed(next.trim());
    const has = (list: readonly T[], item: T): boolean => list.some((other) => words(other).toLowerCase() === words(item).toLowerCase());
    const fresh = found.filter((item) => !has(items, item));
    const endsAsTyped = !has(items, own) && !has(found, own);
    return { options: endsAsTyped ? [...fresh, own] : fresh, endsAsTyped };
  }

  function look(next: string): void {
    setText(next);
    setAt(0);
    const answer = offer(next);
    asked.current = answer;
    void answer.then((found) => {
      if (asked.current === answer) setOffer(found);
    });
  }

  function close(): void {
    asked.current = Promise.resolve(nothing);
    setOffer(nothing);
  }

  function take(item: T): void {
    put([...items, item]);
    setText("");
    close();
  }

  async function takeFirst(): Promise<void> {
    const item = (await asked.current).options[at];
    if (item !== undefined) take(item);
  }

  function press(event: KeyboardEvent<HTMLInputElement>): void {
    if (event.nativeEvent.isComposing) return;
    const by = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (by !== undefined && options.length > 0) {
      event.preventDefault();
      setAt((at + by + options.length) % options.length);
    }
    if (event.key === "Enter") {
      event.preventDefault();
      void takeFirst();
    }
    if (event.key === "Escape") close();
  }

  function remove(item: T): void {
    put(items.filter((other) => other !== item));
    input.current?.focus();
  }

  return (
    <section aria-label={name} className="flex flex-col gap-1.5">
      <h3 className="text-[13px] font-bold">{name}</h3>
      <div className="relative">
        <div className="flex flex-wrap gap-1.5 rounded-[10px] bg-fill p-[7px] outline-offset-2 outline-acc has-[input:focus-visible]:outline-2">
          <ul aria-label={name} className="contents">
            {items.map((item) => (
              <li key={words(item)} className="flex max-w-full items-center gap-1 rounded-lg bg-panel ps-2.5 pe-1 text-[13px] font-semibold shadow-cardSh">
                <span dir="auto" className="min-w-0 wrap-anywhere">
                  {words(item)}
                </span>
                <button
                  type="button"
                  aria-label={t("wanted.remove", { name: words(item) })}
                  title={locked ?? t("wanted.remove", { name: words(item) })}
                  disabled={locked !== undefined}
                  onClick={() => remove(item)}
                  className="grid size-7 shrink-0 place-items-center text-ink3 disabled:opacity-40"
                >
                  <Icon name="x" size={13} />
                </button>
              </li>
            ))}
          </ul>
          <input
            ref={input}
            type="text"
            role="combobox"
            aria-label={hint}
            aria-autocomplete="list"
            aria-expanded={options.length > 0}
            aria-controls={options.length > 0 ? id : undefined}
            aria-activedescendant={options.length > 0 ? `${id}-${at}` : undefined}
            autoComplete="off"
            spellCheck={false}
            maxLength={longest}
            placeholder={hint}
            value={text}
            onChange={({ target }) => look(target.value)}
            onFocus={() => look(text)}
            onBlur={close}
            onKeyDown={press}
            className="h-7 min-w-[90px] flex-[1_1_160px] bg-transparent px-1 text-[13px] outline-none placeholder:text-ink3"
          />
        </div>
        {options.length > 0 && (
          <ul id={id} role="listbox" aria-label={t("wanted.suggestions")} className="absolute inset-x-0 top-full z-10 mt-1.5 rounded-xl bg-win p-1.5 shadow-winSh">
            {options.map((item, spot) => (
              <li
                key={words(item)}
                id={`${id}-${spot}`}
                role="option"
                aria-selected={spot === at}
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => take(item)}
                className={`flex min-h-[34px] cursor-pointer items-center rounded-lg px-2.5 text-[13.5px] ${spot === at ? "bg-rowSel font-semibold" : ""}`}
              >
                <span dir="auto" className="min-w-0 wrap-anywhere">
                  {endsAsTyped && spot === options.length - 1 ? t("wanted.typed", { text: words(item) }) : words(item)}
                </span>
              </li>
            ))}
          </ul>
        )}
      </div>
      {failed && (
        <p role="alert" className="text-[12.5px] text-bad">
          {t(`error.${failed.error instanceof CoreError ? failed.error.code : "unexpected"}`)}
        </p>
      )}
    </section>
  );
}
