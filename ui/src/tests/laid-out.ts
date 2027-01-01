import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, rm } from "node:fs/promises";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { text } from "node:stream/consumers";
import css from "../index.css?inline";

const chromes: Partial<Record<string, string>> = {
  darwin: "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  linux: "/usr/bin/google-chrome",
  win32: "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
};

/** A window of this size that shows the page as the test left it. */
export type Window = { width: number; height: number; html: string };

/** The page of the test with the app's style sheet. */
export function pageNow(): string {
  const style = document.createElement("style");
  style.textContent = css;
  const { lang, dir } = document.documentElement;
  return `<!doctype html><html lang="${lang}" dir="${dir}"><head>${style.outerHTML}</head>${document.body.outerHTML}</html>`;
}

/** Lays each window out in the Chrome of this computer. Answers what `measure` says of its page. `measure` runs in that Chrome, so it uses nothing from outside itself. */
export async function laidOut<Measure>(windows: Map<string, Window>, measure: (page: Document, title: string) => Measure): Promise<Map<string, Measure>> {
  const sheet = document.createElement("body");
  for (const [title, { width, height, html }] of windows) {
    const frame = Object.assign(document.createElement("iframe"), { title, srcdoc: html });
    frame.style.cssText = `width: ${width}px; height: ${height}px; border: 0`;
    sheet.append(frame);
  }
  const script = `addEventListener("load", () => {
    const answer = new XMLHttpRequest();
    answer.open("POST", "/measures", false);
    answer.send(JSON.stringify([...document.querySelectorAll("iframe")].map((frame) => [frame.title, (${measure})(frame.contentDocument, frame.title)])));
  })`;
  const server = createServer((asked, answer) => {
    if (asked.url === "/measures") server.emit("measures", text(asked));
    answer.setHeader("content-type", "text/html; charset=utf-8");
    answer.end(asked.url === "/" ? `<!doctype html>${sheet.outerHTML}<script>${script}</script>` : "");
  });
  const profile = await mkdtemp(join(tmpdir(), "laid-out-"));
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const { port } = server.address() as AddressInfo;
  const flags = ["--headless", "--disable-gpu", "--no-first-run", "--use-mock-keychain", "--disable-background-networking", `--user-data-dir=${profile}`];
  const chrome = spawn(chromes[process.platform] ?? "", [...flags, `http://127.0.0.1:${port}/`], { stdio: ["ignore", "ignore", "pipe"] });
  const ended = once(chrome, "close");
  const why = text(chrome.stderr);
  try {
    const [measures] = (await Promise.race([once(server, "measures"), ended.then(async () => Promise.reject(new Error(`Chrome ended early: ${await why}`)))])) as [Promise<string>];
    return new Map(JSON.parse(await measures) as [string, Measure][]);
  } finally {
    chrome.kill("SIGKILL");
    await ended;
    server.close();
    await rm(profile, { recursive: true, force: true, maxRetries: 9 });
  }
}
