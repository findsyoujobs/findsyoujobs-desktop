import type { ReactNode } from "react";

function stand(dialog: HTMLDialogElement): () => void {
  dialog.showModal();
  return () => dialog.close();
}

type Props = { name: string; className: string; close: () => void; children: ReactNode };

/** A modal dialog. The Esc key and a click beside it close it, and the focus goes back to the button that opened it. */
export function Dialog({ name, className, close, children }: Props) {
  return (
    <dialog
      ref={stand}
      aria-label={name}
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
      onClick={({ target, currentTarget }) => {
        if (target === currentTarget) close();
      }}
      className={`max-w-none bg-win text-ink shadow-winSh ${className}`}
    >
      {children}
    </dialog>
  );
}
