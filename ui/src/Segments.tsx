import { Icon, type IconName } from "./icons";

const pillUnder = ["translate-x-0", "translate-x-full rtl:-translate-x-full", "translate-x-[200%] rtl:translate-x-[-200%]", "translate-x-[300%] rtl:translate-x-[-300%]", "translate-x-[400%] rtl:translate-x-[-400%]"] as const;
const widths = { 2: { grid: "grid-cols-2", pill: "w-[calc((100%-6px)/2)]" }, 3: { grid: "grid-cols-3", pill: "w-[calc((100%-6px)/3)]" }, 5: { grid: "grid-cols-5", pill: "w-[calc((100%-6px)/5)]" } } as const;

type Segment<T> = { value: T; words: string; icon?: IconName };
type Props<T> = { name: string; label?: string; labelledBy?: string; value: T; segments: readonly [Segment<T>, Segment<T>] | readonly [Segment<T>, Segment<T>, Segment<T>] | readonly [Segment<T>, Segment<T>, Segment<T>, Segment<T>, Segment<T>]; pick: (value: T) => void };

/** 2, 3 or 5 choices side by side, of which 1 is on. */
export function Segments<T extends string>({ name, label, labelledBy, value: chosen, segments, pick }: Props<T>) {
  const { grid, pill } = widths[segments.length];
  return (
    <div role="radiogroup" aria-label={label} aria-labelledby={labelledBy} className={`relative grid ${grid} rounded-[9px] bg-fill p-[3px]`}>
      <span
        className={`absolute inset-y-[3px] start-[3px] ${pill} rounded-[7px] bg-segOn shadow-seg transition-transform duration-[.26s] ease-slide ${
          pillUnder[segments.findIndex(({ value }) => value === chosen)]
        }`}
      />
      {segments.map(({ value, words, icon }) => (
        <label
          key={value}
          className={`relative flex items-center justify-center gap-1.5 rounded-[7px] px-3 py-1.5 text-center text-12.5 font-semibold outline-offset-2 outline-acc has-focus:outline-2 ${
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
