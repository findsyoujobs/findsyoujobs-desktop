type Props = { on: boolean; locked?: string; describedBy?: string | undefined; turn: (on: boolean) => void };

/** A switch for a label to hold. `locked` says why the user can't turn it. */
export function Switch({ on, locked, describedBy, turn }: Props) {
  return (
    <input
      type="checkbox"
      role="switch"
      checked={on}
      disabled={locked !== undefined}
      title={locked}
      aria-describedby={describedBy}
      onChange={({ target }) => turn(target.checked)}
      className="relative h-[18px] w-[30px] shrink-0 appearance-none rounded-full bg-segTodo before:absolute before:start-0.5 before:top-0.5 before:size-3.5 before:rounded-full before:bg-white before:transition-transform before:duration-[220ms] before:ease-slide checked:bg-good checked:before:translate-x-3 disabled:opacity-60 rtl:checked:before:-translate-x-3"
    />
  );
}
