import { Icon, type IconName } from "./icons";

const pillUnder = ["translate-x-0", "translate-x-full rtl:-translate-x-full", "translate-x-[200%] rtl:translate-x-[-200%]"] as const;

type Segment<T> = { value: T; words: string; icon?: IconName };
type Props<T> = { name: string; label?: string; labelledBy?: string; value: T; segments: readonly [Segment<T>, Segment<T>, Segment<T>]; pick: (value: T) => void };

/** 3 choices side by side, of which 1 is on. */
export function Segments<T extends string>({ name, label, labelledBy, value: chosen, segments, pick }: Props<T>) {
  return (
    <div role="radiogroup" aria-label={label} aria-labelledby={labelledBy} className="relative grid grid-cols-3 rounded-[9px] bg-fill p-[3px]">
      <span
        className={`absolute inset-y-[3px] start-[3px] w-[calc((100%-6px)/3)] rounded-[7px] bg-segOn shadow-seg transition-transform duration-[.26s] ease-slide ${
          pillUnder[segments.findIndex(({ value }) => value === chosen)]
        }`}
      />
      {segments.map(({ value, words, icon }) => (
        <label
          key={value}
          className={`relative flex items-center justify-center gap-1.5 rounded-[7px] px-3 py-1.5 text-[12.5px] font-semibold outline-offset-2 outline-acc has-focus:outline-2 ${
            value === chosen ? "text-ink" : "text-ink2"
          }`}
        >
          <input type="radio" name={name} value={value} checked={value === chosen} onChange={() => pick(value)} className="absolute inset-0 appearance-none outline-none" />
          {icon && <Icon name={icon} size={14} />}
          {words}
        </label>
      ))}
    </div>
  );
}
