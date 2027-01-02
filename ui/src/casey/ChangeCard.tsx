import type { ApplicationStage, BackOff, ChatChange, Facts, FieldChange, JobType, Kind, Language, Notice, PeopleMembership, PeopleMeter, PeoplePatch, PeopleWindow, PrefsPatch, Provider, RightToWork, ScanEvery, SettingsPatch, SourceKind, Theme, WantedWorkplace } from "../api/types";
import { countryName } from "../countries";
import { boardName, count, daysWords } from "../discover/words";
import { dollars } from "../dollars";
import { languages, type Translate } from "../i18n/i18n";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import { when } from "./cards";
import { iconOf } from "./Log";

/** Each tool whose change has an undo (`crates/core/src/agent/change.rs`). */
const kinds = {
  "settings.update": "casey.did.setting",
  "prefs.save": "casey.did.setting",
  "applicant.change": "casey.did.setting",
  "llm.routes.set": "casey.did.setting",
  "llm.routes.set_all": "casey.did.setting",
  "people.set": "casey.did.setting",
  "applications.move": "casey.did.changed",
  "applications.update": "casey.did.changed",
  "applications.archive": "applications.archived_badge",
  "applications.set_settled": "casey.did.changed",
  "applications.remove": "casey.did.removed",
  "jobs.apply": "casey.did.started",
  "jobs.trash": "discover.chip.trashed",
  "jobs.restore": "casey.did.restored",
  "jobs.set_referrer": "casey.did.referrer",
} as const;

const follows = {
  company: ["casey.did.followed", "casey.did.unfollowed"],
  feed: ["casey.did.feed_followed", "casey.did.feed_unfollowed"],
  job_board: ["casey.did.board_followed", "casey.did.board_unfollowed"],
} as const satisfies Record<SourceKind, readonly [follow: string, unfollow: string]>;

function didTo(source: SourceKind, tool: string, fields: readonly FieldChange[]) {
  const [followed, unfollowed] = follows[source];
  switch (tool) {
    case "sources.follow":
      return followed;
    case "sources.unfollow":
      return unfollowed;
    default:
      return fields.some(({ to: [word] }) => word === "true") ? "casey.did.board_on" : "casey.did.board_off";
  }
}

function named(t: Ready["t"], { source, about: [title, company] }: ChatChange): string | undefined {
  if (title === undefined) return undefined;
  if (company !== undefined) return t("casey.at", { title, company });
  return source === "job_board" ? boardName(title) : title.replace("https://", "");
}

type Referrer = "referrer_name" | "referrer_contact" | "may_name_referrer";
type Field = Exclude<keyof SettingsPatch, "autopilot_apply" | "stops_before_submit"> | keyof PrefsPatch | Exclude<keyof PeoplePatch, "asks_first" | "limit"> | Kind | Referrer | keyof Facts | "stage" | "notes" | "is_settled" | "is_enabled";
type OwnLimit = `${PeopleMeter}_${PeopleWindow}`;

const labels = {
  country: "general.country",
  language: "general.language",
  theme: "general.theme",
  extra_usage_allowed: "models.extra",
  scoring_cap: "models.at_once",
  spend_limit_day_usd: "usage.limit.day",
  spend_limit_month_usd: "usage.limit.month",
  log_retention_days: "casey.logs_kept",
  operations_retention_days: "casey.activity_kept",
  titles: "wanted.titles",
  places: "wanted.places",
  workplaces: "discover.where",
  job_types: "wanted.types",
  pay_floor: "wanted.pay",
  exclude_companies: "wanted.companies",
  exclude_keywords: "wanted.words",
  freshness_days: "discover.within",
  scan_every: "wanted.how_often",
  note_asks: "referrals.settings.invite",
  people_per_job: "referrals.settings.people",
  wait_days: "referrals.settings.wait",
  membership: "casey.membership",
  risk_pct: "referrals.settings.share",
  back_off: "referrals.settings.back_off",
  referrer_name: "discover.referrer.name",
  referrer_contact: "discover.referrer.contact",
  may_name_referrer: "discover.referrer.may_name",
  first_name: "applicant.first_name",
  last_name: "applicant.last_name",
  preferred_name: "applicant.preferred_name",
  email: "applicant.email",
  phone: "applicant.phone",
  street: "applicant.street",
  city: "applicant.city",
  region: "applicant.region",
  postal_code: "applicant.postal_code",
  linkedin: "applicant.linkedin",
  github: "applicant.github",
  website: "applicant.website",
  work_rights: "applicant.rights",
  notice: "applicant.notice",
  current_pay: "applicant.current_pay",
  score: "models.work.score",
  tailor: "models.work.tailor",
  cover: "models.work.cover",
  research: "models.work.research",
  extract: "models.work.extract",
  draft: "models.work.draft",
  apply: "models.work.apply",
  chat: "models.work.chat",
  mail: "models.work.mail",
  stage: "applications.detail.stage",
  notes: "applications.detail.notes",
  is_settled: "nav.settled",
} as const satisfies Record<Exclude<Field, "is_enabled">, string>;

const isLabelled = (name: string): name is keyof typeof labels => name in labels;

function labelOf(t: Translate, name: Field | OwnLimit): string | undefined {
  if (name === "is_enabled") return undefined;
  if (isLabelled(name)) return t(labels[name]);
  const [meter, span] = name.split("_") as [PeopleMeter, PeopleWindow];
  return t(`referrals.settings.limit_in.${span}`, { what: t(`referrals.meter.${meter}`) });
}

/** The kind of a notice, and its days or its last day when the user said them. */
function noticeOf({ t, settings: { language } }: Ready, word: string): string {
  const said = word.split(" ");
  const type = said.pop() as Notice["type"];
  const name = t(`applicant.notice_is.${type}`);
  const [until] = said;
  if (until === undefined) return name;
  const day = new Intl.DateTimeFormat(language, { dateStyle: "medium", timeZone: "UTC" });
  return `${name}: ${type === "serving" ? day.format(new Date(until)) : daysWords(language, Number(until))}`;
}

/** The value of a field, which comes as the core's own words. */
function valueOf(shell: Ready, name: Field | OwnLimit, words: readonly string[]): string {
  const { t, settings: { language } } = shell;
  const [word] = words;
  if (word === undefined || word === "") return t("casey.none");
  switch (name) {
    case "country":
      return countryName(language, word);
    case "language":
      return languages[word as Language].name;
    case "theme":
      return t(`general.${word as Theme}`);
    case "extra_usage_allowed":
    case "may_name_referrer":
    case "is_settled":
    case "is_enabled":
      return t(word === "true" ? "casey.on" : "models.off");
    case "note_asks":
      return t(word === "true" ? "referrals.settings.note" : "referrals.settings.bare");
    case "wait_days":
      return word === "0" ? t("referrals.settings.no_wait") : daysWords(language, Number(word));
    case "membership":
      return t(`referrals.membership.${word as PeopleMembership}`);
    case "risk_pct":
      return new Intl.NumberFormat(language, { style: "percent" }).format(Number(word) / 100);
    case "back_off":
      return t(`referrals.settings.back_offs.${word as BackOff}`);
    case "spend_limit_day_usd":
    case "spend_limit_month_usd":
      return dollars(language, Number(word));
    case "scan_every":
      return t(`wanted.every.${word as ScanEvery}`);
    case "freshness_days":
      return daysWords(language, Number(word));
    case "stage":
      return t(`applications.stage.${word as ApplicationStage}`);
    case "notice":
      return noticeOf(shell, word);
    case "work_rights":
      return words
        .map((said) => {
          const [country = "", right] = said.split(" ");
          const name = countryName(language, country);
          return right === undefined ? name : `${name}: ${t(`applicant.right.${right as RightToWork}`)}`;
        })
        .join(", ");
    case "current_pay":
    case "pay_floor": {
      const [amount, currency] = word.split(" ");
      return new Intl.NumberFormat(language, { style: "currency", currency, maximumFractionDigits: 0 }).format(Number(amount));
    }
    case "job_types":
      return words.map((type) => t(`wanted.type.${type as JobType}`)).join(", ");
    case "workplaces":
      return words.map((place) => t(`discover.workplace.${place as WantedWorkplace}`)).join(", ");
    case "titles":
    case "places":
    case "exclude_companies":
    case "exclude_keywords":
    case "notes":
    case "scoring_cap":
    case "log_retention_days":
    case "operations_retention_days":
    case "people_per_job":
    case "referrer_name":
    case "referrer_contact":
    case "first_name":
    case "last_name":
    case "preferred_name":
    case "email":
    case "phone":
    case "street":
    case "city":
    case "region":
    case "postal_code":
    case "linkedin":
    case "github":
    case "website":
      return words.join(", ");
    case "score":
    case "tailor":
    case "cover":
    case "research":
    case "extract":
    case "draft":
    case "apply":
    case "chat":
    case "mail":
      return [t(`models.name.${word as Provider}`), ...words.slice(1)].join(", ");
    default:
      return count(language, Number(word));
  }
}

type ChangeProps = { shell: Ready; tool: string; change: ChatChange; at: number; undo: () => void };

/** What a tool of Casey's changed, and the way back. */
export function ChangeCard({ shell, tool, change, at, undo }: ChangeProps) {
  const { t, settings: { language } } = shell;
  const { source, fields, can_undo } = change;
  const subject = named(t, change);
  const stop = t("casey.was", { from: "", to: "" }).slice(-1);
  const lines = fields.map(({ name, from, to }: FieldChange) => {
    const field = name as Field | OwnLimit;
    const [before, now] = [from, to].map((words) => {
      const value = valueOf(shell, field, words);
      return value.endsWith(stop) ? value.slice(0, -stop.length) : value;
    });
    return { name, label: labelOf(t, field), line: t("casey.was", { from: before, to: now }) };
  });
  const did = source === null ? kinds[tool as keyof typeof kinds] : didTo(source, tool, fields);
  const heading = subject ?? lines.map(({ label }) => label).join(" · ");
  return (
    <section aria-label={heading} className="flex flex-col gap-[7px] rounded-[14px] bg-panel p-2.5 ps-3 ring-1 ring-line">
      <div className="flex items-center gap-2.5">
        <span className="grid size-[30px] shrink-0 place-items-center rounded-lg bg-fill text-ink3">
          <Icon name={iconOf(tool)} size={16} />
        </span>
        <div className="min-w-0 flex-1">
          <p className="text-12 text-mute">{`${t(did)}, `}<span className="whitespace-nowrap">{when(language, at)}</span></p>
          <h3 dir="auto" className="text-13.5 leading-1.35 font-semibold break-words">{heading}</h3>
        </div>
        {can_undo ? (
          <button type="button" onClick={undo} className="flex h-[30px] shrink-0 items-center gap-[5px] rounded-lg bg-fill px-2.5 text-12.5 font-semibold">
            <Icon name="undo" size={13} />
            {t("applications.undo")}
          </button>
        ) : (
          <span className="shrink-0 px-2.5 text-12.5 text-mute">{t("casey.undone")}</span>
        )}
      </div>
      {lines.map(({ name, label, line }) => (
        <p key={name} dir="auto" className="line-clamp-4 text-12 leading-1.45 break-words text-mute">{label !== undefined && (lines.length > 1 || subject !== undefined) ? `${label}. ${line}` : line}</p>
      ))}
    </section>
  );
}
