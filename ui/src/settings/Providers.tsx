import { type ReactNode, useSyncExternalStore } from "react";
import { call } from "../api/client";
import type { Billing, Company, ErrorCode, Hold, KnownProvider } from "../api/types";
import { count, moment } from "../discover/words";
import { dollars } from "../dollars";
import { Failure } from "../Failure";
import type { Translate } from "../i18n/i18n";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import { because, goesOn, joined } from "../usage/holds";
import type { UsageStore } from "../usage/store";
import { Group } from "./Card";
import { quiet, strong } from "./controls";
import { exampleAddress, isAllOff, type Kept, type ModelsStore } from "./models";
import { Opened } from "./Opened";

type Props = {
  shell: Ready;
  store: ModelsStore;
  usage: UsageStore;
};
type KeptProps = Props & { kept: Kept };
type OptionProps = KeptProps & { known: KnownProvider };
type Health = "unset" | "untested" | "testing" | "ready" | "failed" | "paused";

const companies: Readonly<Record<Exclude<Company, "local">, string>> = {
  anthropic: "Anthropic",
  openai: "OpenAI",
  google: "Google",
  xai: "xAI",
  openrouter: "OpenRouter",
  zai: "Z.ai",
  opencode: "OpenCode",
};
const looks: Readonly<Record<Health, string>> = {
  unset: "bg-fill text-ink2",
  untested: "bg-fill text-ink2",
  testing: "bg-accSoft text-accText",
  ready: "bg-goodSoft text-goodInk",
  failed: "bg-badSoft text-bad",
  paused: "bg-badSoft text-bad",
};
const payers = { per_call: "models.pays", plan: "models.plan_pays", free: "models.key_none" } as const satisfies Record<Billing, string>;
const field = "h-10 w-full min-w-0 rounded-[10px] bg-fill px-3 font-mono text-[13.5px]";
const small = "text-[12.5px] leading-[1.45] text-mute";

export function companyName(t: Translate, company: Company): string {
  return company === "local" ? t("models.name.local") : companies[company];
}

/** The name of a provider inside the row of its company, which holds the rest of it. */
function optionName(t: Translate, { provider, company }: KnownProvider, isOnly: boolean): string {
  return provider === company && !isOnly ? t("models.key") : t(`models.name.${provider}`);
}

function healthOf({ connection }: KnownProvider, isPaused: boolean): Health {
  if (connection === null) return "unset";
  if (isPaused) return "paused";
  if (connection.refused) return "failed";
  switch (connection.last_test?.state) {
    case "queued":
    case "running":
    case "waiting":
      return "testing";
    case "succeeded":
      return "ready";
    case "failed":
      return "failed";
    default:
      return "untested";
  }
}

function lineOf({ shell, known: { provider, connection, billing } }: OptionProps): string {
  if (connection === null) return joined(shell.t(provider === "local" ? "models.no_address" : "models.no_key"), shell.t(payers[billing]));
  if (connection.key_hint) return shell.t("models.key_hint", { hint: connection.key_hint });
  return shell.t(connection.has_key ? "models.key_kept" : payers[billing]);
}

function Pill({ health, children }: { health: Health; children: ReactNode }) {
  return (
    <span className={`flex shrink-0 items-center gap-[5px] rounded-full px-[9px] py-[3px] text-[12px] font-bold ${looks[health]}`}>
      {health === "ready" && <Icon name="check" size={13} />}
      {children}
    </span>
  );
}

function Tile({ company }: { company: Company }) {
  return (
    <span aria-hidden className="grid size-[34px] shrink-0 place-items-center rounded-[9px] bg-fill text-[15px] font-extrabold text-ink2">
      {company === "local" ? <Icon name="window" size={18} /> : companies[company].charAt(0)}
    </span>
  );
}

/** Tells if the provider takes a key and has none that it accepts. */
function needsKey({ provider, connection }: KnownProvider): boolean {
  if (connection === null) return false;
  return connection.refused || connection.last_test?.error_code === "key_missing" || (!connection.has_key && provider !== "local");
}

function openLink(url: string): void {
  void call("app.open_external", { url }).catch(reportError);
}

function KeysLink({ shell: { t }, known: { company, keys_page } }: OptionProps) {
  if (keys_page === null) return null;
  return (
    <button type="button" onClick={() => openLink(keys_page)} className={`${quiet} flex items-center gap-1.5`}>
      {t("models.open_keys", { name: companyName(t, company) })}
      <Icon name="external" size={13} />
    </button>
  );
}

function Address({ shell: { t }, known: { provider, connection, default_base_url }, isReadOnly }: OptionProps & { isReadOnly: boolean }) {
  const own = connection !== null && connection.base_url !== default_base_url ? connection.base_url : null;
  return (
    <label className="flex flex-col gap-1 text-[12.5px] font-semibold text-ink2">
      {t("models.address")}
      <input
        name="base_url"
        type="text"
        inputMode="url"
        autoComplete="off"
        spellCheck={false}
        autoFocus={provider === "local"}
        readOnly={isReadOnly}
        dir="ltr"
        defaultValue={own ?? ""}
        placeholder={default_base_url ?? exampleAddress}
        className={field}
      />
    </label>
  );
}

function KeyForm(props: OptionProps & { form: Kept["form"] }) {
  const { shell, store, kept, known, form } = props;
  const { t } = shell;
  const { provider, connection, billing } = known;
  const isLocal = provider === "local";
  const startsRead = isAllOff(kept) && kept.resumeWaits && billing !== "free";
  const isSaving = form?.saving ?? false;
  return (
    <form
      aria-label={t(`models.name.${provider}`)}
      className="flex flex-col gap-2.5"
      onSubmit={(event) => {
        event.preventDefault();
        const data = new FormData(event.currentTarget);
        store.connect({ provider, key: String(data.get("key")), base_url: String(data.get("base_url") ?? connection?.base_url ?? "") });
      }}
    >
      {form?.error !== undefined && <Failure t={t} title={t("models.unsaved")} error={form.error} />}
      {isLocal && <Address {...props} isReadOnly={isSaving} />}
      <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-2">
        <input
          name="key"
          type="password"
          aria-label={t(isLocal ? "models.key_optional" : "models.key")}
          placeholder={t(isLocal ? "models.key_optional" : "models.key")}
          autoComplete="off"
          autoFocus={!isLocal}
          readOnly={isSaving}
          dir="ltr"
          className={field}
        />
        <button type="submit" disabled={isSaving} className={`${strong} h-10`}>
          {t(isLocal ? "models.test" : "models.check_key")}
        </button>
      </div>
      {!isLocal && (
        <details>
          <summary className="cursor-pointer text-[12.5px] font-semibold text-ink2">{t("models.advanced")}</summary>
          <div className="pt-2">
            <Address {...props} isReadOnly={isSaving} />
          </div>
        </details>
      )}
      <p className={small}>{joined(t("models.key_note"), isLocal ? "" : t("models.check_note"))}</p>
      {startsRead && <p className="text-[12.5px] leading-[1.45] text-ink2">{t("models.connecting_reads")}</p>}
      <div className="flex flex-wrap gap-2">
        <KeysLink {...props} />
        {form && (
          <button type="button" disabled={isSaving} onClick={() => store.edit(undefined)} className={quiet}>
            {t("resume.cancel")}
          </button>
        )}
      </div>
    </form>
  );
}

/** What the last call said: a refused key, a check that failed, or the model that answered. */
function Verdict({ shell: { t, settings }, kept, known }: OptionProps) {
  const { company, connection } = known;
  const test = connection?.last_test;
  const bad = (title: string, code: ErrorCode): ReactNode => (
    <div role="alert" className="flex gap-2.5 rounded-xl bg-badSoft px-3.5 py-3">
      <span className="pt-px text-bad">
        <Icon name="alert" size={17} />
      </span>
      <div className="min-w-0 flex-1">
        <p className="text-[14px] font-bold">{title}</p>
        <details className="pt-1">
          <summary className="cursor-pointer text-[13px] font-semibold text-ink2">{t("models.details")}</summary>
          <code dir="ltr" className="font-mono text-[12px] text-ink3">
            {code}
          </code>
        </details>
      </div>
    </div>
  );
  if (connection?.refused) return bad(t("models.refused", { name: companyName(t, company) }), "auth_failed");
  if (test?.state === "failed" && test.error_code) return bad(t(test.error_code === "network" ? "models.unreachable" : `error.${test.error_code}`), test.error_code);
  if (!test?.answer) return null;
  const { model, latency_ms, cost_usd, cost_source } = test.answer;
  const time = new Intl.NumberFormat(settings.language, { style: "unit", unit: "second", maximumSignificantDigits: 2 }).format(latency_ms / 1000);
  const cost = cost_usd === null ? "" : dollars(settings.language, cost_usd);
  const date = new Intl.DateTimeFormat(settings.language, { dateStyle: "medium", timeZone: "UTC" }).format(new Date(kept.pricesChecked));
  return (
    <div className="flex gap-2.5 rounded-xl bg-goodSoft px-3.5 py-3">
      <span className="pt-px text-goodInk">
        <Icon name="check" size={17} />
      </span>
      <div className="min-w-0 flex-1">
        {connection?.has_key && <p className="text-[14px] font-bold">{t("models.works")}</p>}
        <p className="text-[13px] leading-[1.5] text-ink2">{`${t("models.answered", { model, time })} ${t(`models.cost.${cost_source}`, { cost, date })}`}</p>
      </div>
    </div>
  );
}

/** What the calls to this provider wait for, and what the provider said. */
function Waits({ shell, hold }: { shell: Ready; hold: Hold }) {
  const { reason, model, detail, waiting } = hold;
  const waits = waiting === 0 ? "" : shell.t("holds.waiting", { number: count(shell.settings.language, waiting) });
  return (
    <div>
      <p className="text-[12.5px] leading-[1.45] text-bad">{joined(because(shell, hold), goesOn(shell, hold), waits)}</p>
      <p className="font-mono text-[11.5px] wrap-anywhere text-ink2">
        <span dir="ltr">{[reason, model, detail].filter((part) => part !== null && part !== "").join(" · ")}</span>
      </p>
    </div>
  );
}

function Buttons({ shell, store, usage, known, holds, health }: OptionProps & { holds: readonly Hold[]; health: Health }) {
  const { provider, connection } = known;
  const { t } = shell;
  const name = t(`models.name.${provider}`);
  const button = (words: string, press: () => void, look = quiet, disabled = false): ReactNode => (
    <button type="button" aria-label={`${words}, ${name}`} disabled={disabled} onClick={press} className={look}>
      {words}
    </button>
  );
  const edit = (): void => store.edit(provider);
  if (connection === null) return button(t(provider === "local" ? "models.set_up" : "models.add_key"), edit);
  const canTest = !needsKey(known);
  return (
    <>
      {holds.length > 0 && button(t("failed.retry"), () => usage.retry(provider))}
      {canTest && button(t("models.test"), () => store.test(provider), quiet, health === "testing")}
      {!needsKey(known) && button(t("models.change"), edit)}
      {button(t("models.remove"), () => store.disconnect(provider))}
      {canTest && health !== "testing" && !connection.last_test?.answer && <p className={`basis-full ${small}`}>{t("models.test_note")}</p>}
    </>
  );
}

/** 1 way to a company's models: a plan or a key. The only way has the row to itself, in its own `ring`. */
function Option(props: OptionProps & { ring?: string }) {
  const { shell, store, usage, kept, known, ring } = props;
  const isOnly = ring !== undefined;
  const { t, settings } = shell;
  const { provider, company, connection, default_base_url } = known;
  const state = useSyncExternalStore(usage.subscribe, usage.read);
  const holds = connection === null ? [] : state.holds.filter((hold) => hold.provider === provider);
  const paused = holds.find(({ model }) => model === null);
  const health = healthOf(known, paused !== undefined);
  const form = kept.form?.provider === provider ? kept.form : undefined;
  const name = optionName(t, known, isOnly);
  return (
    <li className={`flex flex-col gap-2.5 px-3.5 py-[11px] ${ring ?? "border-t border-line"}`}>
      <div className="flex flex-wrap items-center gap-3">
        {isOnly && <Tile company={company} />}
        <p className="min-w-0 flex-[1_1_180px]">
          <span className="block text-[14px] font-bold">{name}</span>
          <span className="block text-[12.5px] leading-[1.45] wrap-anywhere text-mute">{lineOf(props)}</span>
        </p>
        <Pill health={health}>{paused?.until != null ? t("models.paused_until", { when: moment(settings.language, paused.until) }) : t(`models.state.${health}`)}</Pill>
        {!form && <Buttons {...props} holds={holds} health={health} />}
      </div>
      {connection !== null && connection.base_url !== default_base_url && (
        <p className="text-[12.5px] leading-[1.45] wrap-anywhere text-ink3">
          <span dir="ltr">{connection.base_url}</span>
        </p>
      )}
      {holds.map((hold) => (
        <Waits key={hold.model} shell={shell} hold={hold} />
      ))}
      {state.failed?.provider === provider && <Failure t={t} title={t("models.failed")} error={state.failed.error} />}
      <div role="status" className="empty:hidden">
        <Verdict {...props} />
      </div>
      {(form || needsKey(known)) && <KeyForm {...props} form={form} />}
    </li>
  );
}

/** Every way to the models of 1 company. */
function CompanyRow(props: KeptProps & { company: Company; options: readonly KnownProvider[] }) {
  const { shell, company, options } = props;
  const [only] = options;
  const ring = "rounded-xl bg-panel outline -outline-offset-1 outline-line";
  if (only && options.length === 1) return <Option {...props} known={only} ring={ring} />;
  const name = companyName(shell.t, company);
  return (
    <li className={ring}>
      <div className="flex items-center gap-3 px-3.5 py-[11px]">
        <Tile company={company} />
        <p className="text-[14px] font-bold">{name}</p>
      </div>
      <ul aria-label={name}>
        {options.map((known) => (
          <Option key={known.provider} {...props} known={known} />
        ))}
      </ul>
    </li>
  );
}

/** 1 row for each company, with its plan before its API key. */
export function ProviderList(props: KeptProps) {
  const { shell, kept } = props;
  const { t } = shell;
  const all = [...new Set(kept.providers.map(({ company }) => company))];
  return (
    <Group id="providers" title={t("models.providers")}>
      <ul aria-label={t("models.providers")} className="flex flex-col gap-2">
        {all.map((company) => (
          <CompanyRow key={company} {...props} company={company} options={kept.providers.filter((known) => known.company === company)} />
        ))}
      </ul>
      <p className="text-[12.5px] text-mute">{t("models.providers_foot")}</p>
    </Group>
  );
}

/** The AI providers, once they are loaded. */
export function Providers(props: Props) {
  return <Opened {...props}>{(kept) => <ProviderList {...props} kept={kept} />}</Opened>;
}
