import type { ReactNode } from "react";

type Props = { name: string; width: string; close: () => void; children: ReactNode };

function showInFront(dialog: HTMLDialogElement): () => void {
  dialog.showModal();
  dialog.querySelector<HTMLElement>("input, textarea")?.focus();
  return () => dialog.close();
}

/** A window in front of the screen, which the keyboard can't leave until it closes. Escape closes it. The keyboard starts in its first field. */
export function Dialog({ name, width, close, children }: Props) {
  return (
    <dialog
      ref={showInFront}
      aria-label={name}
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
      className="m-0 h-full max-h-none w-full max-w-none place-items-center bg-scrim p-6 text-ink open:grid backdrop:bg-transparent"
    >
      <div className={`flex max-h-full min-h-0 w-full flex-col overflow-hidden rounded-[18px] bg-panel shadow-winSh ${width}`}>{children}</div>
    </dialog>
  );
}
