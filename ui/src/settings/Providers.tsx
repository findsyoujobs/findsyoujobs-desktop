import { type ReactNode, useSyncExternalStore } from "react";
import { call } from "../api/client";
import type { Billing, Company, ErrorCode, Hold, KnownProvider, Provider, Subscription } from "../api/types";
import { count, moment } from "../discover/words";
import { dollars } from "../dollars";
import { Failure } from "../Failure";
import type { Translate } from "../i18n/i18n";
import { Hint } from "../Hint";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import { because, goesOn, joined, waitsForReset } from "../usage/holds";
import type { UsageStore } from "../usage/store";
import { Group } from "./Card";
import { foot, intoView, quiet, rowLine, rowName, stepQuiet, stepStrong, strong } from "./controls";
import { anyCost, checkCost, paidWords, readsResume } from "./cost";
import { exampleAddress, isAllOff, isRefused, type Kept, type ModelsStore, pickOf, subscriptionOf } from "./models";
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
type HeldProps = OptionProps & { holds: readonly Hold[] };
type Health = "none" | "unset" | "missing" | "sign_in" | "unsupported" | "untested" | "testing" | "ready" | "failed" | "paused";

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
  unset: "bg-fill text-ink2",
  missing: "bg-fill text-ink2",
  sign_in: "bg-warnSoft text-warnInk",
  unsupported: "bg-fill text-ink2",
  untested: "bg-fill text-ink2",
  testing: "bg-accSoft text-accText",
  ready: "bg-goodSoft text-goodInk",
  failed: "bg-badSoft text-bad",
  paused: "bg-badSoft text-bad",
};
const payers = { per_call: "models.pays", plan: "models.plan_pays", free: "models.key_none" } as const satisfies Record<Billing, string>;
const field = "h-10 w-full min-w-0 rounded-[10px] bg-fill px-3 font-mono text-13.5";
/** A ring of 18 px with a dot of 10 px once it is picked, also in a window without the focus, where macOS greys its own. */
const dot =
  "size-[18px] shrink-0 appearance-none rounded-full border-[1.5px] border-ring bg-clip-content p-[2.5px] checked:border-acc checked:bg-acc forced-colors:appearance-auto";
const inSettings = { name: rowName, line: rowLine, pill: "text-11.5", quiet, strong };
const inStep: typeof inSettings = { name: "text-14 font-bold", line: "text-12.5 leading-1.45 text-mute", pill: "text-12", quiet: stepQuiet, strong: stepStrong };

function lookOf({ inOnboarding }: Pick<Props, "inOnboarding">): typeof inSettings {
  return inOnboarding ? inStep : inSettings;
}

export function companyName(t: Translate, company: Company): string {
  return company === "local" ? t("models.name.local") : companies[company];
}

/** The name of a provider inside the row of its company, which holds the rest of it. */
function optionName(t: Translate, { provider, company }: KnownProvider, isOnly: boolean): string {
  return provider === company && !isOnly ? t("models.key") : t(`models.name.${provider}`);
}

/** What the sign-in of a plan says before the user connects it. It says nothing until the tool answers. */
const plans = { missing: "missing", signed_out: "sign_in", pays_per_call: "sign_in", overridden: "failed", signed_in: "ready" } as const satisfies Record<Subscription["state"], Health>;

/** Tells if a tool is on this computer, and nobody is signed in to its plan or the company refused who is. */
function needsSignIn(kept: Kept, known: KnownProvider): boolean {
  const state = subscriptionOf(kept, known.provider)?.state;
  return state === "signed_out" || state === "pays_per_call" || (state === "signed_in" && isRefused(known));
}

/** Tells if the app asked who is signed in to a plan, and got no answer. */
function isUnknown(kept: Kept, { provider }: KnownProvider): boolean {
  return kept.plans[provider]?.phase === "failed";
}

/** Tells if a connected provider refused its key, or if the app knows of nobody who is signed in to its plan. */
function isShut(kept: Kept, known: KnownProvider): boolean {
  const { provider, connection } = known;
  const plan = subscriptionOf(kept, provider);
  return connection !== null && (isRefused(known) || isUnknown(kept, known) || (plan !== undefined && plan.state !== "signed_in"));
}

function healthOf({ kept, known }: OptionProps, isPaused: boolean): Health {
  const { provider, command, connection, is_supported } = known;
  if (!is_supported) return "unsupported";
  const plan = subscriptionOf(kept, provider)?.state;
  if (connection === null) return command === null ? "unset" : plan ? plans[plan] : "none";
  if (isPaused) return "paused";
  if (isShut(kept, known)) return "failed";
  if (kept.busy.includes(provider)) return "testing";
  switch (connection.last_test?.state) {
    case "queued":
    case "running":
    case "waiting":
      return "testing";
    case "succeeded":
    case "failed":
      return connection.fault === null ? "ready" : "failed";
    default:
      return plan === "signed_in" ? "ready" : "untested";
  }
}

/** Who is signed in to a plan and what its calls cost, or how the user gets there. */
function planLine({ shell: { t }, kept, known, holds }: HeldProps): string {
  const { provider, connection, billing } = known;
  const plan = subscriptionOf(kept, provider);
  if (plan?.state === "signed_in" && isRefused(known)) return t(connection?.fault === "cli_started_on_key" ? "models.plan.pays_per_call" : "models.plan.refused");
  switch (plan?.state) {
    case undefined:
      return t(kept.plans[provider] ? "models.plan.unknown" : "models.plan.looking");
    case "missing":
      return t("models.plan.missing");
    case "signed_out":
      return t("models.plan.signed_out");
    case "pays_per_call":
      return t("models.plan.pays_per_call");
    case "overridden":
      return t("models.plan.overridden", { variable: plan.variable });
    case "signed_in": {
      const isUsedUp = holds.some(({ reason }) => reason === "extra_usage_off");
      const name = plan.plan === null ? null : t("models.plan.name", { plan: plan.plan.charAt(0).toUpperCase() + plan.plan.slice(1) });
      return [plan.account ?? t("models.plan.signed_in"), name, t(billing === "per_call" ? "models.plan.extra" : isUsedUp ? "models.plan.used_up" : "models.plan.covers")].filter((part) => part !== null).join(" · ");
    }
  }
}

function lineOf(props: HeldProps): string {
  const { shell, known } = props;
  const { provider, command, connection, billing, is_supported } = known;
  if (!is_supported) return "";
  if (command !== null) return planLine(props);
  if (connection === null) return shell.t(payers[billing]);
  if (connection.key_hint) return shell.t("models.key_hint", { hint: connection.key_hint });
  return shell.t(connection.has_key ? "models.key_kept" : payers[billing]);
}

function Pill({ health, size, why = "", children }: { health: Health; size: string; why?: string; children: ReactNode }) {
  if (health === "none") return null;
  return (
    <Hint words={why}>
      {(id) => (
        <span aria-describedby={id} tabIndex={why === "" ? undefined : 0} className={`flex shrink-0 items-center gap-[5px] rounded-full px-[9px] py-[3px] font-bold ${size} ${looks[health]}`}>
          {health === "ready" && <Icon name="check" size={13} />}
          {children}
        </span>
      )}
    </Hint>
  );
}

export function Tile({ company, small = false }: { company: Company; small?: boolean }) {
  return (
    <span aria-hidden className={`grid shrink-0 place-items-center bg-fill font-extrabold text-ink2 ${small ? "size-[26px] rounded-[7px] text-12" : "size-[34px] rounded-[9px] text-15"}`}>
      {company === "local" ? <Icon name="window" size={small ? 14 : 18} /> : companies[company].charAt(0)}
    </span>
  );
}

/** Tells if the provider takes a key and has none that it accepts. */
function needsKey(known: KnownProvider): boolean {
  const { provider, command, connection } = known;
  if (command !== null || connection === null) return false;
  return isRefused(known) || connection.fault === "key_missing" || (!connection.has_key && provider !== "local");
}

function openLink(url: string): void {
  void call("app.open_external", { url }).catch(reportError);
}

function KeysLink({ shell: { t }, inOnboarding, known: { company, keys_page } }: OptionProps) {
  if (keys_page === null) return null;
  return (
    <button type="button" onClick={() => openLink(keys_page)} className={`${lookOf({ inOnboarding }).quiet} flex items-center gap-1.5`}>
      {t("models.open_keys", { name: companyName(t, company) })}
      <Icon name="external" size={13} />
    </button>
  );
}

function Address({ shell: { t }, known: { provider, connection, default_base_url }, isReadOnly }: OptionProps & { isReadOnly: boolean }) {
  const own = connection !== null && connection.base_url !== default_base_url ? connection.base_url : null;
  return (
    <label className="flex flex-col gap-1 text-12.5 font-semibold text-ink2">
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
  const { provider, connection } = known;
  const isLocal = provider === "local";
  const reads = isAllOff(kept) ? readsResume(shell, kept, known) : "";
  const isSaving = form?.saving ?? false;
  const look = lookOf(props);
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
        <Hint words={joined(t("models.check_note"), checkCost(shell, known), reads)}>
          {(hint) => (
            <button type="submit" aria-describedby={hint} disabled={isSaving} className={`${look.strong} h-10`}>
              {t(isLocal ? "models.test" : "models.check_key")}
            </button>
          )}
        </Hint>
      </div>
      {!isLocal && !inOnboarding && (
        <details>
          <summary className="cursor-pointer text-12.5 font-semibold text-ink2">{t("models.advanced")}</summary>
          <div className="pt-2">
            <Address {...props} isReadOnly={isSaving} />
          </div>
        </details>
      )}
      <p className={look.line}>{t("models.key_note")}</p>
      <div className="flex flex-wrap gap-2">
        <KeysLink {...props} />
        {form && (
          <button type="button" disabled={isSaving} onClick={() => store.edit(undefined)} className={look.quiet}>
            {t("resume.cancel")}
          </button>
        )}
      </div>
    </form>
  );
}

/** The model that answered the last test, how fast, and what that cost. */
function answerWords({ shell: { t, settings }, kept, known }: OptionProps): string {
  const answer = known.connection?.last_test?.answer;
  if (!answer) return "";
  const { model, latency_ms, cost_usd, cost_source } = answer;
  const time = new Intl.NumberFormat(settings.language, { style: "unit", unit: "second", maximumSignificantDigits: 2 }).format(latency_ms / 1000);
  const cost = cost_usd === null ? "" : dollars(settings.language, cost_usd);
  const date = new Intl.DateTimeFormat(settings.language, { dateStyle: "medium", timeZone: "UTC" }).format(new Date(kept.pricesChecked));
  return joined(t("models.answered", { model, time }), paidWords(t, cost_source, cost_usd, (way) => t(`models.cost.${way}`, { cost, date })));
}

/** What the last result said: why the provider does not work, or that it does. In Settings the hint of "Test" says what a key answered. */
function Verdict(props: OptionProps) {
  const { shell: { t }, inOnboarding, known } = props;
  const { company, command, connection } = known;
  const fault = connection?.fault;
  const answer = answerWords(props);
  const bad = (title: string, code: ErrorCode): ReactNode => (
    <div role="alert" ref={inOnboarding ? intoView : null} className="flex gap-2.5 rounded-xl bg-badSoft px-3.5 py-3">
      <span className="pt-px text-bad">
        <Icon name="alert" size={17} />
      </span>
      <div className="min-w-0 flex-1">
        <p className="text-14 font-bold">{title}</p>
        <details className="pt-1">
          <summary className="cursor-pointer text-13 font-semibold text-ink2">{t("models.details")}</summary>
          <code dir="ltr" className="font-mono text-12 text-ink3">
            {code}
          </code>
        </details>
      </div>
    </div>
  );
  if (fault === "auth_failed" && command === null) return bad(t("models.refused", { name: companyName(t, company) }), fault);
  if (fault) return bad(t(fault === "network" ? "models.unreachable" : `error.${fault}`), fault);
  if (answer === "") return null;
  return (
    <div ref={inOnboarding ? intoView : null} className="flex gap-2.5 rounded-xl bg-goodSoft px-3.5 py-3">
      <span className="pt-px text-goodInk">
        <Icon name="check" size={17} />
      </span>
      <div className="min-w-0 flex-1">
        {connection?.has_key && <p className="text-14 font-bold">{t("models.works")}</p>}
        {(inOnboarding || !connection?.has_key) && <p className="text-13 leading-1.5 text-ink2">{answer}</p>}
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
      <p className="text-12.5 leading-1.45 text-bad">{joined(because(shell, hold), goesOn(shell, hold), waits)}</p>
      <p className="font-mono text-11.5 wrap-anywhere text-ink2">
        <span dir="ltr">{[reason, model, detail].filter((part) => part !== null && part !== "").join(" · ")}</span>
      </p>
    </div>
  );
}

/** How to sign in to a plan, for a tool that is on this computer. */
function SignIn({ shell: { t }, store, inOnboarding, known: { provider, command } }: OptionProps) {
  if (command === null) return null;
  return (
    <div className="flex flex-wrap items-center gap-2">
      <code dir="ltr" className="rounded-[9px] bg-fill px-3 py-[7px] font-mono text-13 select-all">
        {command.sign_in}
      </code>
      <button type="button" aria-label={`${t("failed.retry")}, ${t(`models.name.${provider}`)}`} onClick={() => store.check(provider)} className={lookOf({ inOnboarding }).quiet}>
        {t("failed.retry")}
      </button>
    </div>
  );
}

function Buttons(props: HeldProps & { health: Health }) {
  const { shell, store, usage, inOnboarding, kept, known, holds, health } = props;
  const { provider, command, connection, is_supported } = known;
  const { t } = shell;
  const name = t(`models.name.${provider}`);
  const look = lookOf({ inOnboarding });
  const button = (words: string, press: () => void, { look: className = look.quiet, disabled = false, says = "" } = {}): ReactNode => (
    <Hint words={disabled ? "" : says}>
      {(hint) => (
        <button type="button" aria-label={`${words}, ${name}`} aria-describedby={hint} disabled={disabled} onClick={press} className={className}>
          {words}
        </button>
      )}
    </Hint>
  );
  const edit = (): void => store.edit(provider);
  const remove = connection !== null && button(t("models.remove"), () => store.disconnect(provider));
  if (!is_supported) return null;
  if (command !== null) {
    const state = subscriptionOf(kept, provider)?.state;
    if (state === "missing") {
      return (
        <>
          {button(t("models.plan.install"), () => openLink(command.install_page))}
          {remove}
        </>
      );
    }
    if (state === "signed_in" && !inOnboarding && (connection === null || isRefused(known))) {
      return (
        <>
          {button(t("models.plan.connect"), () => store.connect({ provider }), {
            look: look.strong,
            disabled: kept.busy.includes(provider),
            says: isAllOff(kept) ? readsResume(shell, kept, known) : "",
          })}
          {remove}
        </>
      );
    }
    if (state === "overridden") return remove;
  }
  if (connection === null) return command === null && button(t(provider === "local" ? "models.set_up" : "models.add_key"), edit);
  const canGetWork = !inOnboarding && health === "ready" && !kept.routes.every((route) => route.provider === provider && route.model !== null);
  const canTest = (!inOnboarding || health === "failed") && !needsKey(known) && !needsSignIn(kept, known);
  const startsNone = holds.some(waitsForReset);
  const canRetry = holds.length > 0 && !startsNone;
  return (
    <>
      {canRetry && button(t("failed.retry"), () => usage.retry(provider), { says: holds.some(({ waiting }) => waiting > 0) ? joined(t("wanted.one_call"), anyCost(shell, known)) : "" })}
      {canGetWork && button(t("models.use_for_all"), () => void store.use(provider), { says: readsResume(shell, kept, known) })}
      {canTest && button(t("models.test"), () => store.test(provider), { disabled: health === "testing", says: startsNone ? t("models.plan.no_call") : joined(t("models.check_note"), checkCost(shell, known), connection.has_key && health === "ready" ? answerWords(props) : "") })}
      {command === null && !needsKey(known) && button(t("models.change"), edit)}
      {remove}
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
  const look = lookOf(props);
  const words = (
    <span className="min-w-0 flex-[1_1_180px]">
      <span className={`block ${look.name}`}>{name}</span>
      <span className={`block wrap-anywhere ${look.line}`}>{lineOf({ ...props, holds })}</span>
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
        <Pill health={health} size={look.pill} why={known.is_supported ? "" : t("models.plan.unsupported")}>{health !== "none" && (paused?.until != null ? t("models.paused_until", { when: moment(settings.language, paused.until) }) : t(`models.state.${health}`))}</Pill>
        {!form && <Buttons {...props} holds={holds} health={health} />}
      </div>
      {connection !== null && connection.base_url !== default_base_url && (
        <p className="text-12.5 leading-1.45 wrap-anywhere text-ink3">
          <span dir="ltr">{connection.base_url}</span>
        </p>
      )}
      {needsSignIn(kept, known) && <SignIn {...props} />}
      {command !== null && connection === null && health === "ready" && <p className={look.line}>{t("models.plan.runs")}</p>}
      {plan?.phase === "failed" && <Failure t={t} title={t("models.plan.unknown")} error={plan.error} again={t("failed.retry")} retry={() => store.check(provider)} />}
      {holds.map((hold) => (
        <Waits key={hold.model} shell={shell} hold={hold} />
      ))}
      {state.failed?.provider === provider && <Failure t={t} title={t("models.failed")} error={state.failed.error} />}
      <div role="status" className="empty:hidden">
        {health !== "testing" && <Verdict {...props} />}
      </div>
      {(form || needsKey(known)) && <KeyForm {...props} form={form} />}
    </li>
  );
}

/** Every way to the models of 1 company. */
function CompanyRow(props: KeptProps & { company: Company; options: readonly KnownProvider[] }) {
  const { shell, inOnboarding, kept, company, options } = props;
  const [only] = options;
  const ring = `rounded-xl bg-panel ${inOnboarding && pickOf(kept)?.company === company ? "outline-[1.5px] -outline-offset-[1.5px] outline-acc" : "outline -outline-offset-1 outline-line"}`;
  if (only && options.length === 1) return <Option {...props} known={only} ring={ring} />;
  const name = companyName(shell.t, company);
  return (
    <li className={ring}>
      <div className="flex items-center gap-3 px-3.5 py-[11px]">
        <Tile company={company} />
        <p className={lookOf(props).name}>{name}</p>
      </div>
      <ul aria-label={name}>
        {options.map((known) => (
          <Option key={known.provider} {...props} known={known} />
        ))}
      </ul>
    </li>
  );
}

/** Tells if every plan answered that nobody is signed in. A plan that gave no answer says nothing. */
function hasNoPlan(kept: Kept): boolean {
  const isSignedOut = (provider: Provider): boolean => ![undefined, "signed_in", "overridden"].includes(subscriptionOf(kept, provider)?.state);
  return kept.providers.every(({ provider, command, connection }) => connection === null && (command === null || isSignedOut(provider)));
}

/** 1 row for each company, with its plan before its API key. */
export function ProviderList(props: KeptProps) {
  const { shell, store, inOnboarding, kept } = props;
  const { t } = shell;
  const all = [...new Set(kept.providers.map(({ company }) => company))];
  const list = (
    <ul ref={store.watch} aria-label={t("models.providers")} className="flex flex-col gap-2">
      {all.map((company) => (
        <CompanyRow key={company} {...props} company={company} options={kept.providers.filter((known) => known.company === company)} />
      ))}
    </ul>
  );
  if (inOnboarding) {
    return (
      <>
        {hasNoPlan(kept) && <p className="rounded-xl bg-fill px-3.5 py-3 text-13 leading-1.5 text-ink2">{t("models.plan.none")}</p>}
        {list}
      </>
    );
  }
  return (
    <Group id="providers" title={t("models.providers")}>
      {list}
      <p className={foot}>{t("models.providers_foot")}</p>
    </Group>
  );
}

/** The AI providers, once they are loaded. */
export function Providers(props: Props) {
  return <Opened {...props}>{(kept) => <ProviderList {...props} kept={kept} />}</Opened>;
}

/** What the user does about a provider that can't work. */
export function fixWords(t: Translate, known: KnownProvider): string {
  return t(known.command === null && isRefused(known) ? "models.new_key" : "models.set_up");
}

/** Why a connected provider can't work, in 1 line. */
export function whyNot(t: Translate, known: KnownProvider): string {
  const { provider, company, command } = known;
  if (command === null && isRefused(known)) return t("models.refused", { name: companyName(t, company) });
  return `${t(`models.name.${provider}`)} · ${t("models.state.failed")}`;
}
