import { dispatchAround } from "./hide_pr10.test";

export function appInfo(): Promise<unknown> {
  return dispatchAround("app.info");
}
