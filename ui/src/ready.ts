import { call } from "./api/client";

let sent = false;

/**
 * The ref of the UI's root element. When React first attaches it, the UI has mounted its first screen, so this sends `app.ready`.
 * It sends once per page load. React 19's strict mode attaches, detaches with `null` and attaches again, and a remount attaches again.
 * A refusal goes to `reportError`, which shows it in the console as an uncaught error.
 */
export function sendReady(root: HTMLElement | null): void {
  if (root === null || sent) {
    return;
  }
  sent = true;
  call("app.ready", {}).catch((error: unknown) => {
    reportError(error);
  });
}
