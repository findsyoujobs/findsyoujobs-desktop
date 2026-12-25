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
import { checkCost, readsResume } from "./cost";
import { exampleAddress, hasNoProvider, type Kept, type ModelsStore, pickOf, subscriptionOf } from "./models";
import { Opened } from "./Opened";

type Props = {
  shell: Ready;
  store: ModelsStore;
  usage: UsageStore;
  /** In onboarding the user picks 1 provider for all the work. In Settings they can connect many. */
  inOnboarding?: boolean;
};
type KeptProps = Props & { kept: Kept };
type OptionProps = KeptProps & { known: KnownProvider };
type Health = "none" | "untested" | "testing" | "ready" | "failed" | "paused";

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
  none: "",
  untested: "bg-fill text-ink2",
  testing: "bg-accSoft text-accText",
  ready: "bg-goodSoft text-goodInk",
  failed: "bg-badSoft text-bad",
  paused: "bg-badSoft text-bad",
};
const payers = { per_call: "models.pays", plan: "models.plan_pays", free: "models.key_none" } as const satisfies Record<Billing, string>;
const field = "h-10 w-full min-w-0 rounded-[10px] bg-fill px-3 font-mono text-[13.5px]";
/** A ring of 18 px with a dot of 10 px once it is picked, also in a window without the focus, where macOS greys its own. */
const dot =
  "size-[18px] shrink-0 appearance-none rounded-full border-[1.5px] border-ring bg-clip-content p-[2.5px] checked:border-acc checked:bg-acc forced-colors:appearance-auto";
const small = "text-[12.5px] leading-[1.45] text-mute";

export function companyName(t: Translate, company: Company): string {
  return company === "local" ? t("models.name.local") : companies[company];
}

/** The name of a provider inside the row of its company, which holds the rest of it. */
function optionName(t: Translate, { provider, company }: KnownProvider, isOnly: boolean): string {
  return provider === company && !isOnly ? t("models.key") : t(`models.name.${provider}`);
}

/** Tells if a tool is on this computer and nobody is signed in to its plan. */
function needsSignIn(kept: Kept, { provider }: KnownProvider): boolean {
  return ["signed_out", "pays_per_call"].includes(subscriptionOf(kept, provider)?.state ?? "");
}

/** Tells if a connected provider refused its key, or if nobody is signed in to its plan. */
function isShut(kept: Kept, { provider, connection }: KnownProvider): boolean {
  const plan = subscriptionOf(kept, provider);
  return connection !== null && (connection.refused || (plan !== undefined && plan.state !== "signed_in"));
}

function healthOf({ kept, known }: OptionProps, isPaused: boolean): Health {
  const { provider, connection } = known;
  const isSignedIn = subscriptionOf(kept, provider)?.state === "signed_in";
  if (connection === null) return isSignedIn ? "ready" : "none";
  if (isPaused) return "paused";
  if (isShut(kept, known)) return "failed";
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
      return isSignedIn ? "ready" : "untested";
  }
}

/** Who is signed in to a plan, or how the user gets there. */
function planLine({ shell: { t }, kept, known: { provider } }: OptionProps): string {
  const plan = subscriptionOf(kept, provider);
  switch (plan?.state) {
    case undefined:
      return t(kept.plans[provider] ? "models.plan.unknown" : "models.plan.looking");
    case "missing":
      return t("models.plan.missing");
    case "signed_out":
      return t("models.plan.signed_out");
    case "pays_per_call":
      return t("models.plan.pays_per_call");
    case "signed_in": {
      const name = plan.plan === null ? null : t("models.plan.name", { plan: plan.plan.charAt(0).toUpperCase() + plan.plan.slice(1) });
      return [plan.account ?? t("models.plan.signed_in"), name, t("models.plan.covers")].filter((part) => part !== null).join(" · ");
    }
  }
}

function lineOf(props: OptionProps): string {
  const { shell, known } = props;
  const { command, connection, billing } = known;
  if (command !== null) return planLine(props);
  if (connection?.key_hint) return shell.t("models.key_hint", { hint: connection.key_hint });
  if (connection?.has_key) return shell.t("models.key_kept");
  return shell.t(payers[billing]);
}

function Pill({ health, children }: { health: Health; children: ReactNode }) {
  if (health === "none") return null;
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
function needsKey({ provider, command, connection }: KnownProvider): boolean {
  if (command !== null || connection === null) return false;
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
  const { shell, store, inOnboarding, kept, known, form } = props;
  const { t } = shell;
  const { provider, connection, billing } = known;
  const isLocal = provider === "local";
  const reads = !isLocal && hasNoProvider(kept) ? readsResume(t, kept, known) : "";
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
      {!isLocal && !inOnboarding && (
        <details>
          <summary className="cursor-pointer text-[12.5px] font-semibold text-ink2">{t("models.advanced")}</summary>
          <div className="pt-2">
            <Address {...props} isReadOnly={isSaving} />
          </div>
        </details>
      )}
      <p className={small}>{joined(t("models.key_note"), ...(isLocal ? [] : [t("models.check_note"), checkCost(t, billing)]))}</p>
      {reads !== "" && <p className="text-[12.5px] leading-[1.45] text-ink2">{reads}</p>}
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

function intoView(shown: HTMLElement | null): void {
  shown?.scrollIntoView({ block: "nearest" });
}

/** What the last call said: a refused key, a check that failed, or the model that answered. */
function Verdict({ shell: { t, settings }, inOnboarding, kept, known }: OptionProps) {
  const { company, command, connection } = known;
  const test = connection?.last_test;
  const bad = (title: string, code: ErrorCode): ReactNode => (
    <div role="alert" ref={inOnboarding ? intoView : null} className="flex gap-2.5 rounded-xl bg-badSoft px-3.5 py-3">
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
  if (connection?.refused) return bad(command ? t("error.auth_failed") : t("models.refused", { name: companyName(t, company) }), "auth_failed");
  if (test?.state === "failed" && test.error_code) return bad(t(test.error_code === "network" ? "models.unreachable" : `error.${test.error_code}`), test.error_code);
  if (!test?.answer) return null;
  const { model, latency_ms, cost_usd, cost_source } = test.answer;
  const time = new Intl.NumberFormat(settings.language, { style: "unit", unit: "second", maximumSignificantDigits: 2 }).format(latency_ms / 1000);
  const cost = cost_usd === null ? "" : dollars(settings.language, cost_usd);
  const date = new Intl.DateTimeFormat(settings.language, { dateStyle: "medium", timeZone: "UTC" }).format(new Date(kept.pricesChecked));
  return (
    <div ref={inOnboarding ? intoView : null} className="flex gap-2.5 rounded-xl bg-goodSoft px-3.5 py-3">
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

/** How to sign in to a plan, for a tool that is on this computer. */
function SignIn({ shell: { t }, store, known: { provider, command } }: OptionProps) {
  if (command === null) return null;
  return (
    <div className="flex flex-wrap items-center gap-2">
      <code dir="ltr" className="rounded-[9px] bg-fill px-3 py-[7px] font-mono text-[13px] select-all">
        {command.sign_in}
      </code>
      <button type="button" aria-label={`${t("failed.retry")}, ${t(`models.name.${provider}`)}`} onClick={() => store.check(provider)} className={quiet}>
        {t("failed.retry")}
      </button>
    </div>
  );
}

function Buttons({ shell: { t }, store, usage, inOnboarding, kept, known, holds, health }: OptionProps & { holds: readonly Hold[]; health: Health }) {
  const { provider, command, connection, billing } = known;
  const name = t(`models.name.${provider}`);
  const note = (text: string): ReactNode => text !== "" && <p className={`basis-full ${small} ${inOnboarding ? "ps-[30px]" : ""}`}>{text}</p>;
  const button = (words: string, press: () => void, look = quiet, disabled = false): ReactNode => (
    <button type="button" aria-label={`${words}, ${name}`} disabled={disabled} onClick={press} className={look}>
      {words}
    </button>
  );
  const edit = (): void => store.edit(provider);
  if (command !== null) {
    const state = subscriptionOf(kept, provider)?.state;
    if (state === "missing") return button(t("models.plan.install"), () => openLink(command.install_page));
    if (state === "signed_in" && !inOnboarding && (connection === null || connection.refused)) {
      return (
        <>
          {button(t("models.plan.connect"), () => store.connect({ provider }), strong)}
          {hasNoProvider(kept) && note(readsResume(t, kept, known))}
        </>
      );
    }
  }
  if (connection === null) return command === null && button(t(provider === "local" ? "models.set_up" : "models.add_key"), edit);
  const canGetWork = !inOnboarding && health === "ready" && !kept.routes.every((route) => route.provider === provider && route.model !== null);
  const canTest = (!inOnboarding || health === "failed") && !needsKey(known);
  return (
    <>
      {holds.length > 0 && button(t("failed.retry"), () => usage.retry(provider))}
      {canGetWork && button(t("models.use_for_all"), () => void store.use(provider))}
      {canTest && button(t("models.test"), () => store.test(provider), quiet, health === "testing")}
      {command === null && !needsKey(known) && button(t("models.change"), edit)}
      {button(t("models.remove"), () => store.disconnect(provider))}
      {canGetWork && note(readsResume(t, kept, known))}
      {canTest && health !== "testing" && !connection.last_test?.answer && note(joined(t("models.test_note"), checkCost(t, billing)))}
    </>
  );
}

/** 1 way to a company's models: a plan or a key. The only way has the row to itself, in its own `ring`. */
function Option(props: OptionProps & { ring?: string }) {
  const { shell, store, usage, inOnboarding, kept, known, ring } = props;
  const isOnly = ring !== undefined;
  const { t, settings } = shell;
  const { provider, company, command, connection, default_base_url } = known;
  const state = useSyncExternalStore(usage.subscribe, usage.read);
  const holds = connection === null ? [] : state.holds.filter((hold) => hold.provider === provider);
  const paused = holds.find(({ model }) => model === null);
  const health = healthOf(props, paused !== undefined);
  const form = kept.form?.provider === provider ? kept.form : undefined;
  const name = optionName(t, known, isOnly);
  const plan = kept.plans[provider];
  const words = (
    <span className="min-w-0 flex-[1_1_180px]">
      <span className="block text-[14px] font-bold">{name}</span>
      <span className="block text-[12.5px] leading-[1.45] wrap-anywhere text-mute">{lineOf(props)}</span>
    </span>
  );
  const isPicked = pickOf(kept)?.provider === provider;
  const canPick = isPicked || health === "ready" || health === "untested";
  return (
    <li className={`flex flex-col gap-2.5 px-3.5 py-[11px] ${inOnboarding ? "[&>:not(:first-child)]:ms-[30px]" : ""} ${ring ?? "border-t border-line"}`}>
      <div className="flex flex-wrap items-center gap-3">
        {inOnboarding ? (
          <label className="flex min-w-0 flex-[1_1_240px] items-center gap-3">
            <input
              type="radio"
              name="provider"
              aria-label={t(`models.name.${provider}`)}
              checked={isPicked}
              disabled={!canPick}
              onChange={() => store.pick(provider)}
              className={dot}
            />
            {isOnly && <Tile company={company} />}
            {words}
          </label>
        ) : (
          <>
            {isOnly && <Tile company={company} />}
            {words}
          </>
        )}
        <Pill health={health}>{health !== "none" && (paused?.until != null ? t("models.paused_until", { when: moment(settings.language, paused.until) }) : t(`models.state.${health}`))}</Pill>
        {!form && <Buttons {...props} holds={holds} health={health} />}
      </div>
      {connection !== null && connection.base_url !== default_base_url && (
        <p className="text-[12.5px] leading-[1.45] wrap-anywhere text-ink3">
          <span dir="ltr">{connection.base_url}</span>
        </p>
      )}
      {needsSignIn(kept, known) && <SignIn {...props} />}
      {plan?.phase === "failed" && <Failure t={t} title={t("models.plan.unknown")} error={plan.error} again={t("failed.retry")} retry={() => store.check(provider)} />}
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

/** Every way to the models of 1 company. Only a company with more than 1 way folds. */
function CompanyRow(props: KeptProps & { company: Company; options: readonly KnownProvider[]; isOpen: boolean }) {
  const { shell, store, usage, kept, company, options, isOpen } = props;
  const { t, settings } = shell;
  const { holds } = useSyncExternalStore(usage.subscribe, usage.read);
  const [only] = options;
  const picked = pickOf(kept);
  const ring = `rounded-xl bg-panel ${props.inOnboarding && picked?.company === company ? "outline-[1.5px] -outline-offset-[1.5px] outline-acc" : "outline -outline-offset-1 outline-line"}`;
  if (only && options.length === 1) return <Option {...props} known={only} ring={ring} />;
  const stands = options.map((known) => ({ known, health: healthOf({ ...props, known }, holds.some(({ provider, model }) => provider === known.provider && model === null)) }));
  const best = stands.find(({ known }) => known.provider === picked?.provider) ?? stands.find(({ health }) => health !== "none");
  const names = new Intl.ListFormat(settings.language, { type: "disjunction" }).format(options.map((known) => optionName(t, known, false)));
  return (
    <li className={ring}>
      <button type="button" aria-expanded={isOpen} onClick={() => store.unfold(isOpen ? null : company)} className="flex w-full items-center gap-3 px-3.5 py-[11px] text-start">
        <Tile company={company} />
        <span className="min-w-0 flex-1">
          <span className="block text-[14px] font-bold">{companyName(t, company)}</span>
          {!isOpen && <span className="block text-[12.5px] leading-[1.45] wrap-anywhere text-mute">{best ? `${optionName(t, best.known, false)} · ${lineOf({ ...props, known: best.known })}` : names}</span>}
        </span>
        {!isOpen && best && best.health !== "none" && <Pill health={best.health}>{t(`models.state.${best.health}`)}</Pill>}
        <span className={`text-ink3 ${isOpen ? "rotate-180" : ""}`}>
          <Icon name="down" size={15} />
        </span>
      </button>
      {isOpen && (
        <ul>
          {options.map((known) => (
            <Option key={known.provider} {...props} known={known} />
          ))}
        </ul>
      )}
    </li>
  );
}

/** Tells if the app asked after every plan and found none that is signed in. */
function hasNoPlan(kept: Kept): boolean {
  return kept.providers.every(({ provider, command, connection }) => connection === null && (command === null || (kept.plans[provider] !== undefined && subscriptionOf(kept, provider)?.state !== "signed_in")));
}

function companyToOpen(kept: Kept): Company | null | undefined {
  if (kept.unfolded !== undefined) return kept.unfolded;
  const { providers } = kept;
  return (providers.find((known) => isShut(kept, known)) ?? pickOf(kept) ?? providers.find((known) => needsSignIn(kept, known)))?.company;
}

/** 1 row for each company, with its plan before its API key. A company whose plan is signed in comes first. */
export function ProviderList(props: KeptProps) {
  const { shell, store, inOnboarding, kept } = props;
  const { t } = shell;
  const all = [...new Set(kept.providers.map(({ company }) => company))].map((company) => {
    const options = kept.providers.filter((known) => known.company === company);
    return { company, options, isFound: options.some(({ provider }) => subscriptionOf(kept, provider)?.state === "signed_in") };
  });
  const open = companyToOpen(kept);
  const list = (
    <ul ref={store.watch} aria-label={t("models.providers")} className="flex flex-col gap-2">
      {[...all.filter(({ isFound }) => isFound), ...all.filter(({ isFound }) => !isFound)].map(({ company, options }) => (
        <CompanyRow key={company} {...props} company={company} options={options} isOpen={company === open} />
      ))}
    </ul>
  );
  if (inOnboarding) {
    return (
      <>
        {hasNoPlan(kept) && <p className="rounded-xl bg-fill px-3.5 py-3 text-[13px] leading-[1.5] text-ink2">{t("models.plan.none")}</p>}
        {list}
      </>
    );
  }
  return (
    <Group id="providers" title={t("models.providers")}>
      {list}
      <p className="text-[12.5px] text-mute">{t("models.providers_foot")}</p>
    </Group>
  );
}

/** The AI providers, once they are loaded. */
export function Providers(props: Props) {
  return <Opened {...props}>{(kept) => <ProviderList {...props} kept={kept} />}</Opened>;
}

/** What the user does about a provider that can't work. */
export function fixWords(t: Translate, { command, connection }: KnownProvider): string {
  return t(command === null && connection?.refused ? "models.new_key" : "models.set_up");
}

/** Why a connected provider can't work, in 1 line. */
export function whyNot(t: Translate, { provider, company, command, connection }: KnownProvider): string {
  if (connection?.refused && command === null) return t("models.refused", { name: companyName(t, company) });
  return `${t(`models.name.${provider}`)} · ${t("models.state.failed")}`;
}
