import { useId, useState } from "react";
import type { PayFloor } from "../api/types";
import { Select } from "../Select";
import type { Ready } from "../shell";
import { amountOf, amountWords } from "./amount";
import type { Look } from "./look";

const examplePay = 60_000;

type Props = {
  shell: Ready;
  look: Look;
  name: string;
  amountName: string;
  line: string;
  pay: PayFloor | null;
  /** 0 where no pay is an answer too. */
  least: 0 | 1;
  /** The currency of an amount the user has not typed yet. */
  currency: string | null;
  keep: (pay: PayFloor | null) => void;
};

/** An amount of pay a year, in the currency the user picks. */
export function Pay({ shell: { t, settings, countries }, look, name, amountName, line, pay, least, currency: usual, keep }: Props) {
  const id = useId();
  const [picked, setPicked] = useState<string>();
  const [isWrong, setIsWrong] = useState(false);
  const currency = pay?.currency ?? picked ?? usual ?? "";
  const shown = pay === null ? "" : amountWords(settings, pay.amount);
  const currencies = [...new Set(countries.map((country) => country.currency))].sort();

  function read(text: string): void {
    const amount = amountOf(text, least);
    setIsWrong(amount === undefined);
    if (amount === undefined || amount === (pay?.amount ?? null)) return;
    keep(amount === null ? null : { amount, currency });
  }

  function pick(next: string): void {
    setPicked(next);
    if (pay !== null) keep({ ...pay, currency: next });
  }

  return (
    <fieldset className="flex flex-col gap-1.5">
      <legend className={`float-start pb-1.5 ${look.name}`}>{name}</legend>
      <div className="clear-both flex items-center gap-1.5">
        <div className="w-[92px] shrink-0">
          <Select name={t("wanted.currency")} value={currency} pick={pick}>
            {currency === "" && <option value="" disabled />}
            {currencies.map((code) => (
              <option key={code} value={code}>
                {code}
              </option>
            ))}
          </Select>
        </div>
        <input
          key={shown}
          type="text"
          inputMode="numeric"
          autoComplete="off"
          aria-label={amountName}
          aria-invalid={isWrong}
          aria-describedby={id}
          disabled={currency === ""}
          defaultValue={shown}
          onBlur={({ target }) => read(target.value)}
          onKeyDown={({ key, currentTarget }) => {
            if (key === "Enter") currentTarget.blur();
          }}
          className={`h-[34px] w-full rounded-[9px] bg-fill px-3 ${look.amount}`}
        />
        <span className={`shrink-0 ${look.unit}`}>{t("wanted.a_year")}</span>
      </div>
      <p id={id} role={isWrong ? "alert" : undefined} className={isWrong ? `${look.note} text-bad` : look.line}>
        {isWrong ? t("wanted.pay_wrong", { example: amountWords(settings, examplePay) }) : line}
      </p>
    </fieldset>
  );
}
