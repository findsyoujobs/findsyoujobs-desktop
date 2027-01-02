import type { ScanEnd, ScannedBoard, ScanRun } from "../api/types";
import { countryName } from "../countries";
import { boardName, count } from "../discover/words";
import type { Ready } from "../shell";
import type { Step } from "./steps";

/** How many sources a scan is done with, out of how many, and what they gave. */
export function tally({ companies, boards }: ScanRun): { done: number; total: number; newJobs: number } {
  const ofCompanies = companies.kinds.reduce((sum, { new_jobs }) => sum + new_jobs, 0);
  return {
    done: companies.over + boards.filter(({ at }) => at !== null).length,
    total: companies.total + boards.length,
    newJobs: boards.reduce((sum, { new_jobs }) => sum + new_jobs, ofCompanies),
  };
}

/** What the row of the scan says under its name. */
export function scanLine({ t, settings: { language } }: Ready, scan: ScanRun): string {
  const { done, total, newJobs } = tally(scan);
  if (scan.end === null) return total === 0 ? t("discover.scanning") : t("scan.of", { done: count(language, done), total: count(language, total) });
  return scan.end.error === null ? t("scan.new_jobs", { number: count(language, newJobs) }) : t("discover.scan_failed");
}

function companiesOf({ t, settings: { language } }: Ready, { companies: { total, over, failed, at } }: ScanRun, end: ScanEnd | null): Step[] {
  if (total === 0) return [];
  const says = t("scan.companies");
  const unread = failed > 0 ? t("discover.unread", { number: count(language, failed) }) : undefined;
  if (over < total) return [{ says, is: end === null ? "now" : "stopped", at: end?.at ?? null, cross: t("scan.not_read"), line: t("scan.of", { done: count(language, over), total: count(language, total) }) }];
  return [{ says, is: failed === total ? "failed" : "done", at, cross: t("scan.not_read"), line: unread }];
}

function boardOf({ t, settings: { language } }: Ready, { source, country, state, at, new_jobs, reading, failure }: ScannedBoard, isOne: boolean, end: ScanEnd | null): Step[] {
  const name = boardName(source);
  const says = isOne || country === null ? name : `${name}, ${countryName(language, country)}`;
  const cross = t("scan.not_read");
  const gave = new_jobs > 0 ? t("scan.new", { number: count(language, new_jobs) }) : undefined;
  switch (state) {
    case "waiting":
      return end === null ? [{ says, is: "next" }] : [];
    case "now":
      if (end !== null) return [{ says, is: "stopped", at: end.at, cross, line: gave }];
      return [{ says, is: "now", line: reading ? t(`scan.${reading.what}`, { title: reading.title }) : undefined }];
    case "done":
      return [{ says, is: "done", at, line: gave }];
    case "failed":
      return [{ says, is: "failed", at, cross, line: [gave, failure && t(`error.${failure}`)].filter(Boolean).join("\n") }];
  }
}

const places: readonly Step["is"][] = ["now", "next"];

/** Every step of a scan: the boards that it is done with, those that it reads now, and those to come. */
export function scanSteps(shell: Ready, scan: ScanRun): Step[] {
  const { t } = shell;
  const { boards, end } = scan;
  const isOne = ({ source }: ScannedBoard) => boards.filter((board) => board.source === source).length === 1;
  const steps = [...companiesOf(shell, scan, end), ...boards.flatMap((board) => boardOf(shell, board, isOne(board), end))];
  steps.sort((one, other) => places.indexOf(one.is) - places.indexOf(other.is) || (one.at ?? 0) - (other.at ?? 0));
  const first = steps.find(({ is }) => is === "now");
  const shown = steps.map((step) => ({ ...step, isBeside: step !== first }));
  return end?.error ? [...shown, { says: t("scan.ended"), is: "failed", at: end.at, cross: t("discover.scan_failed"), line: t(`error.${end.error}`) }] : shown;
}
