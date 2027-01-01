import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, readFile, rm } from "node:fs/promises";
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

const fonts = process.platform === "win32" ? "/@fs/" : "/@fs";

/** Lays each window out in the Chrome of this computer, with the app's own fonts. Answers what `measure` says of its page. `measure` runs in that Chrome, so it uses nothing from outside itself. */
export async function laidOut<Measure>(windows: Map<string, Window>, measure: (page: Document, title: string) => Measure): Promise<Map<string, Measure>> {
  const sheet = document.createElement("body");
  for (const [title, { width, height, html }] of windows) {
    const frame = Object.assign(document.createElement("iframe"), { title, srcdoc: html });
    frame.style.cssText = `width: ${width}px; height: ${height}px; border: 0`;
    sheet.append(frame);
  }
  const script = `addEventListener("unhandledrejection", ({ reason }) => fetch("/failed", { method: "POST", body: String(reason) }));
  addEventListener("load", async () => {
    const frames = [...document.querySelectorAll("iframe")];
    const pages = frames.map((frame) => frame.contentDocument);
    for (const page of pages) page.body.getBoundingClientRect();
    await Promise.all(pages.map((page) => page.fonts.ready));
    const missing = pages.flatMap((page) => [...page.fonts]).find((font) => font.status === "error");
    if (missing) return fetch("/failed", { method: "POST", body: "The page has no font " + missing.family + " " + missing.weight });
    return fetch("/measures", { method: "POST", body: JSON.stringify(frames.map((frame) => [frame.title, (${measure})(frame.contentDocument, frame.title)])) });
  })`;
  const server = createServer(async (asked, answer) => {
    if (asked.url?.startsWith(fonts)) return answer.end(await readFile(decodeURIComponent(asked.url.slice(fonts.length))));
    if (asked.url === "/measures") server.emit("measures", text(asked));
    if (asked.url === "/failed") server.emit("error", new Error(await text(asked)));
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
