import type { ReactNode } from "react";

type Props = { name: string; panel: string; popover?: boolean; close: () => void; children: ReactNode };

function showInFront(dialog: HTMLDialogElement): () => void {
  dialog.showModal();
  dialog.querySelector<HTMLElement>("input:not([type=checkbox]), textarea")?.focus();
  return () => dialog.close();
}

/**
 * A window in front of the screen, which the keyboard can't leave until it closes. The keyboard starts in its first text field.
 * Escape closes it. A popover leaves the screen behind it bright, and a click beside it closes it too.
 */
export function Dialog({ name, panel, popover = false, close, children }: Props) {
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
      <div className={`bg-panel shadow-winSh ${popover ? "" : "flex max-h-full min-h-0 flex-col overflow-hidden"} ${panel}`}>{children}</div>
    </dialog>
  );
}
