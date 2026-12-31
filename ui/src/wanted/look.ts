import { quiet, rowLine, rowName, rowNote, stepQuiet } from "../settings/controls";

/** The type of what the user looks for. `note` is `line` without its colour. */
export type Look = Readonly<Record<"name" | "note" | "line" | "chip" | "chosen" | "typed" | "amount" | "unit" | "ask", string>>;

export const inSettings: Look = {
  name: rowName,
  note: rowNote,
  line: rowLine,
  chip: "text-12.5 font-semibold",
  chosen: "text-ink",
  typed: "text-12.5",
  amount: "text-13 font-bold",
  unit: "text-12.5 text-ink3",
  ask: quiet,
};

const stepNote = "text-12 leading-1.45";

export const inStep: Look = {
  name: "text-13 font-bold",
  note: stepNote,
  line: `${stepNote} text-mute`,
  chip: "text-13 font-semibold",
  chosen: "text-accText",
  typed: "text-13",
  amount: "text-13.5",
  unit: "text-13 text-mute",
  ask: stepQuiet,
};
