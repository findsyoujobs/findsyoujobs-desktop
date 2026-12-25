import { Icon } from "../icons";

export function CloseButton({ words, close }: { words: string; close: () => void }) {
  return (
    <button type="button" aria-label={words} title={words} onClick={close} className="grid size-[34px] shrink-0 place-items-center rounded-[9px] text-ink3">
      <Icon name="x" size={16} />
    </button>
  );
}
