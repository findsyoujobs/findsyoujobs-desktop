import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { text } from "node:stream/consumers";
import { onTestFailed, onTestFinished } from "vitest";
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

/** How long a Chrome may take to ask for its page. In 4 of 247 CI runs on Windows one stood still instead. */
const standsStill = 20_000;

/** How long an ended Chrome may take to close its output and let go of its folder. Once on Windows the 10 s that vitest gives a clean-up were not enough. */
const letsGo = 60_000;

const fonts = process.platform === "win32" ? "/@fs/" : "/@fs";

/** Lays each window out in the Chrome of this computer, with the app's own fonts. Answers what `measure` says of its page, or fails after 60 s and lists what that Chrome did. A Chrome that stands still at its start is ended, and 1 more starts. `measure` runs in that Chrome, so it uses nothing from outside itself. */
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
  const did: string[] = [];
  const began = performance.now();
  const note = (step: string): number => did.push(`${Math.round(performance.now() - began)} ms: ${step}`);
  const server = createServer(async (asked, answer) => {
    note(`asked for ${asked.url}`);
    answer.on("finish", () => note(`got ${asked.url}`));
    if (asked.url === "/") server.emit("page");
    if (asked.url?.startsWith(fonts)) return answer.end(await readFile(decodeURIComponent(asked.url.slice(fonts.length))));
    if (asked.url === "/measures") server.emit("measures", await text(asked));
    if (asked.url === "/failed") server.emit("error", new Error(await text(asked)));
    answer.setHeader("content-type", "text/html; charset=utf-8");
    answer.end(asked.url === "/" ? `<!doctype html>${sheet.outerHTML}<script>${script}</script>` : "");
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const { port } = server.address() as AddressInfo;
  onTestFinished(() => void server.close());
  onTestFailed(() => console.error(`What Chrome did:\n${did.join("\n")}`));
  const start = async (): Promise<{ stop: () => Promise<void>; early: Promise<never> }> => {
    const profile = await mkdtemp(join(tmpdir(), "laid-out-"));
    const flags = ["--headless", "--enable-logging=stderr", "--disable-gpu", "--no-first-run", "--use-mock-keychain", "--disable-background-networking", `--user-data-dir=${profile}`];
    const chrome = spawn(chromes[process.platform] ?? "", [...flags, `http://127.0.0.1:${port}/`], { stdio: ["ignore", "ignore", "pipe"] });
    const ended = once(chrome, "close");
    chrome.once("exit", (code, signal) => note(`ended with ${code ?? signal}`));
    chrome.stderr.setEncoding("utf8").on("data", (words: string) => note(words.trim()));
    const stop = async (): Promise<void> => {
      note("is told to end");
      chrome.kill("SIGKILL");
      await ended;
      note("closed its output");
      await rm(profile, { recursive: true, force: true, maxRetries: 9 });
      note("let go of its folder");
    };
    onTestFinished(stop, letsGo);
    return { stop, early: ended.then(() => Promise.reject(new Error("Chrome ended early"))) };
  };
  try {
    let chrome = await start();
    const asks = once(server, "page", { signal: AbortSignal.timeout(standsStill) }).then(() => true, () => false);
    if (!(await Promise.race([asks, chrome.early]))) {
      await chrome.stop();
      chrome = await start();
    }
    const [measures] = await Promise.race([once(server, "measures", { signal: AbortSignal.timeout(60_000) }), chrome.early]);
    return new Map(JSON.parse(measures) as [string, Measure][]);
  } catch (cause) {
    throw new Error(`Chrome sent no measures. What it did:\n${did.join("\n")}`, { cause });
  }
}
