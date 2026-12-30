import { type KeyboardEvent, type ReactNode, useId, useRef, useState } from "react";
import { CoreError } from "../api/client";
import type { Translate } from "../i18n/i18n";
import { Icon } from "../icons";
import type { Look } from "./look";

const longest = 100;
const commas = /[,،，、]/;
const lengthOf = (text: string): number => [...text.trim()].length;
const isTooLong = (text: string): boolean => lengthOf(text) > longest;

/** What the list under the field holds. `own` is the option for the text as typed, when no suggestion says the same. `best` is what Enter takes, or -1 for no option. */
type Offer<T> = { options: T[]; own: T | undefined; best: number };
const nothing = { options: [], own: undefined, best: -1 };

type Props<T> = {
  t: Translate;
  look: Look;
  /** The name of the list, such as "Job titles". */
  name: string;
  /** What the field asks for, such as "Add a title". */
  hint: string;
  /** What stands beside the name. */
  note?: ReactNode;
  items: readonly T[];
  words: (item: T) => string;
  /** The item for a text the core does not know. */
  typed: (text: string) => T;
  find?: (text: string) => Promise<T[]>;
  /** Whether Enter takes the best suggestion before the text as typed. Leaving the field then adds nothing. */
  suggestsFirst?: boolean;
  /** Whether a comma ends an item, as Enter does. */
  splits?: boolean;
  /** Whether an item needs 2 letters, so that 1 stray letter is no item. */
  needsWord?: boolean;
  /** Why the last item can't go, when the list needs 1. */
  needsOne?: string;
  put: (items: T[]) => void;
};

/** A list of chips, with a field that suggests what to add. Enter, and leaving the field, add the text as typed. */
export function Picker<T>({ t, look, name, hint, note, items, words, typed, find, suggestsFirst = false, splits = false, needsWord = false, needsOne, put }: Props<T>) {
  const id = useId();
  const input = useRef<HTMLInputElement>(null);
  const asked = useRef<Promise<Offer<T>>>(Promise.resolve(nothing));
  const [text, setText] = useState("");
  const [{ options, own, best }, setOffer] = useState<Offer<T>>(nothing);
  const [moved, setMoved] = useState<number>();
  const [isDone, setDone] = useState(false);
  const [failed, setFailed] = useState<{ error: unknown }>();
  const locked = needsOne !== undefined && items.length === 1 ? needsOne : undefined;
  const at = moved ?? best;
  const picked = options[at];
  const parts = (all: string): string[] => (splits ? all.split(commas) : [all]);
  const isTooShort = (text: string): boolean => needsWord && lengthOf(text) === 1;
  const isRefused = (text: string): boolean => isTooLong(text) || isTooShort(text);
  const refused = parts(text).filter(isRefused).join(",");
  const reason = parts(text).some(isTooLong) ? t("wanted.too_long", { number: longest }) : isDone && refused !== "" ? t("wanted.too_short") : undefined;

  const isSame = (one: T, other: T): boolean => words(one).toLowerCase() === words(other).toLowerCase();
  const has = (list: readonly T[], item: T): boolean => list.some((other) => isSame(other, item));

  async function offer(next: string): Promise<Offer<T>> {
    if (next.trim() === "" || isRefused(next)) return nothing;
    let found: T[] = [];
    try {
      found = find === undefined ? [] : await find(next);
      setFailed(undefined);
    } catch (error: unknown) {
      reportError(error);
      setFailed({ error });
    }
    const own = typed(next.trim());
    const fresh = found.filter((item) => !has(items, item));
    if (!has(items, own) && !has(found, own)) return { options: suggestsFirst ? [...fresh, own] : [own, ...fresh], own, best: 0 };
    if (suggestsFirst) return { options: fresh, own: undefined, best: 0 };
    const named = fresh.filter((item) => isSame(item, own));
    return { options: [...named, ...fresh.filter((item) => !isSame(item, own))], own: undefined, best: named.length - 1 };
  }

  function search(next: string): void {
    setText(next);
    setDone(false);
    setMoved(undefined);
    const answer = offer(parts(next).at(-1) ?? "");
    asked.current = answer;
    void answer.then((found) => {
      if (asked.current === answer) setOffer(found);
    });
  }

  function close(): void {
    asked.current = Promise.resolve(nothing);
    setOffer(nothing);
    setMoved(undefined);
  }

  /** Empties the field but for what is too long or too short to add. */
  function empty(): void {
    setText(refused);
    setDone(true);
    close();
  }

  function take(item: T): void {
    put([...items, item]);
    empty();
  }

  async function takeBest(): Promise<void> {
    const found = await asked.current;
    const item = found.options[moved ?? found.best];
    if (item !== undefined) take(item);
  }

  /** Adds each text that fits and is not there yet, in the letters of the suggestion that says the same. */
  function add(texts: readonly string[]): void {
    const fresh: T[] = [];
    for (const text of texts.filter((text) => !isRefused(text)).map((text) => text.trim())) {
      const item = options.find((option) => isSame(option, typed(text))) ?? typed(text);
      if (text !== "" && !has([...items, ...fresh], item)) fresh.push(item);
    }
    if (fresh.length > 0) put([...items, ...fresh]);
  }

  function addTyped(): void {
    add(parts(text));
    empty();
  }

  function change(next: string, isComposing: boolean): void {
    if (isComposing) {
      search(next);
      return;
    }
    const texts = parts(next);
    const ended = texts.slice(0, -1);
    add(ended);
    search([...ended.filter(isRefused), ...texts.slice(-1)].join(","));
    setDone(ended.some(isTooShort));
  }

  /** A window that loses the focus blurs its field too, and that field stays the document's active one. */
  function leave(): void {
    if (suggestsFirst || document.activeElement === input.current) close();
    else addTyped();
  }

  function press(event: KeyboardEvent<HTMLInputElement>): void {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "ArrowDown" && options.length > 0) {
      event.preventDefault();
      setMoved((at + 1) % options.length);
    }
    if (event.key === "ArrowUp" && options.length > 0) {
      event.preventDefault();
      setMoved((at <= 0 ? options.length : at) - 1);
    }
    if (event.key === "Enter") {
      event.preventDefault();
      if (suggestsFirst || moved !== undefined) void takeBest();
      else addTyped();
    }
    if (event.key === "Escape") close();
  }

  function remove(item: T): void {
    put(items.filter((other) => other !== item));
    input.current?.focus();
  }

  return (
    <section aria-label={name} className="flex flex-col gap-1.5">
      <div className="flex flex-wrap items-baseline gap-x-2">
        <h3 className={look.name}>{name}</h3>
        {note}
      </div>
      <div className="relative">
        <div className="flex flex-wrap gap-1.5 rounded-[10px] bg-fill p-[7px] outline-offset-2 outline-acc has-[input:focus-visible]:outline-2">
          <ul aria-label={name} className="contents">
            {items.map((item) => (
              <li key={words(item)} className={`flex max-w-full items-center gap-1 rounded-lg bg-panel ps-2.5 pe-1 shadow-cardSh ${look.chip}`}>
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
            aria-activedescendant={picked === undefined ? undefined : `${id}-${at}`}
            autoComplete="off"
            spellCheck={false}
            aria-invalid={reason !== undefined}
            placeholder={hint}
            value={text}
            onChange={({ target, nativeEvent }) => change(target.value, nativeEvent instanceof InputEvent && nativeEvent.isComposing)}
            onFocus={() => search(text)}
            onBlur={leave}
            onKeyDown={press}
            className={`h-7 min-w-[90px] flex-[1_1_160px] bg-transparent px-1 outline-none placeholder:text-ink3 ${look.typed}`}
          />
        </div>
        {options.length > 0 && (
          <ul id={id} role="listbox" aria-label={t("wanted.suggestions")} className="absolute inset-x-0 top-full z-10 mt-1.5 flex flex-col gap-px rounded-xl bg-win p-1.5 shadow-winSh">
            {options.map((item, spot) => (
              <li
                key={words(item)}
                id={`${id}-${spot}`}
                role="option"
                aria-selected={spot === at}
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => take(item)}
                className={`flex min-h-[34px] cursor-pointer items-center rounded-lg px-2.5 ${item === own ? "text-13" : "text-13.5"} ${spot === at ? "bg-rowSel font-semibold" : item === own ? "text-ink3" : ""} ${spot > 0 && (item === own || options[spot - 1] === own) ? "border-t border-line" : ""}`}
              >
                <span dir="auto" className="min-w-0 wrap-anywhere">
                  {item === own ? t("wanted.typed", { text: words(item) }) : words(item)}
                </span>
              </li>
            ))}
          </ul>
        )}
      </div>
      {locked !== undefined && <p className={look.line}>{locked}</p>}
      {reason !== undefined && (
        <p role="alert" className={`text-bad ${look.note}`}>
          {reason}
        </p>
      )}
      {failed && (
        <p role="alert" className={`text-bad ${look.note}`}>
          {t(`error.${failed.error instanceof CoreError ? failed.error.code : "unexpected"}`)}
        </p>
      )}
    </section>
  );
}
