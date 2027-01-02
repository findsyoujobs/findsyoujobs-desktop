import type { CSSProperties, ReactNode } from "react";
import { Icon, type IconName } from "./icons";

type Props = { name: string; panel: string; place?: CSSProperties; popover?: boolean; close: () => void; children: ReactNode };

function showInFront(dialog: HTMLDialogElement): () => void {
  dialog.showModal();
  dialog.querySelector<HTMLElement>("input:not([type=checkbox]), textarea")?.focus();
  return () => dialog.close();
}

/**
 * A window in front of the screen, which the keyboard can't leave until it closes. The keyboard starts in its first text field.
 * Escape closes it. A popover leaves the screen behind it bright, and a click beside it closes it too. `place` puts it beside its button.
 */
export function Dialog({ name, panel, place, popover = false, close, children }: Props) {
  return (
    <dialog
      ref={showInFront}
      aria-label={name}
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
      onClick={({ target, currentTarget }) => {
        if (popover && target === currentTarget) close();
      }}
      className={`m-0 h-full max-h-none w-full max-w-none text-ink backdrop:bg-transparent ${popover ? "bg-transparent" : "place-items-center bg-scrim p-6 open:grid"}`}
    >
      <div style={place} className={`bg-panel shadow-winSh ${popover ? "" : "flex max-h-full min-h-0 flex-col overflow-hidden"} ${panel}`}>{children}</div>
    </dialog>
  );
}

type TitledProps = Pick<Props, "name" | "close" | "children"> & { closes: string; line?: string; icon?: IconName; wide?: boolean };

/** A window in the middle of the screen, with its name at the top beside the button that closes it. */
export function TitledDialog({ name, line, icon, wide = false, closes, close, children }: TitledProps) {
  return (
    <Dialog name={name} close={close} panel={`w-full rounded-[18px] ${wide ? "max-w-[720px]" : "max-w-[620px]"}`}>
      <div className="flex min-h-0 flex-col gap-4 p-6">
        <div className="flex items-center justify-between gap-3">
          {icon && (
            <span className="grid size-10 shrink-0 place-items-center rounded-[10px] bg-accSoft text-accText">
              <Icon name={icon} size={18} />
            </span>
          )}
          <div className="min-w-0 flex-1">
            <h2 className="text-18 font-extrabold">{name}</h2>
            {line && <p className="text-13 text-ink2">{line}</p>}
          </div>
          <button type="button" aria-label={closes} title={closes} onClick={close} className="grid size-[34px] place-items-center rounded-[9px] bg-fill text-ink2">
            <Icon name="x" size={16} />
          </button>
        </div>
        {children}
      </div>
    </Dialog>
  );
}
